use std::fs::File;
use std::io;
use std::net::Shutdown;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::layout::Rect;

use crate::app::{App, AppEvent, Streamed};
use crate::control::start_server::SizeFrom;
use crate::control::{self, Ids, What};
use crate::error::{Error, Result};
use crate::graphics::Support;
use crate::host::notify::{self, Channel};
use crate::host::open::Opener;
use crate::host::pointer;
use crate::host::theme::HostTheme;
use crate::log::{self, Level};
use crate::os::process::{leave_launch_folder, on_stop_signal, setsid};
use crate::os::socket::{UnixListener, UnixStream};
use crate::panics;
use crate::paths;
use crate::persist::{self, Saver};
use crate::protocol::{self, ClientMessage, Folder, Machines, ServerMessage};
use crate::queue;
use crate::state;
use crate::term::shell;
use crate::todo;
use crate::version;

mod backend;
mod bots;
mod drawing;
mod images;
mod pace;
mod paint;
mod startup;
mod surfaces;
mod windows;

use drawing::{Screen, Unsent};
use images::Graphics;
use pace::Pace;
use startup::Startup;

const TICK: Duration = Duration::from_millis(500);
const SLOW_STEP: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(16);
const FACE: Duration = Duration::from_millis(33);
const SAVE_EVERY: Duration = Duration::from_millis(500);
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
const EVENTS_QUEUED: usize = 1024;
const SNAPSHOTS_QUEUED: usize = 4;
const OTHER_BUILD: &str = "the running cornercase server comes from another build. \
    Run `cornercase kill-server` (it closes all its terminals) and start cornercase again";

enum ServerEvent {
    App(AppEvent),
    Accepted(UnixStream),
    Message(u64, ClientMessage),
    Shown(u64, Instant),
    Incompatible(u64),
    Gone(u64),
    Shutdown,
}

enum Step {
    Refresh,
    Answer,
    Flush,
    Draw,
    Deliver,
    Surfaces,
    Save,
    Event(ServerEvent),
}

impl Step {
    fn name(&self) -> &'static str {
        match self {
            Self::Refresh => "refresh",
            Self::Answer => "answer",
            Self::Flush => "flush",
            Self::Draw => "draw",
            Self::Deliver => "deliver",
            Self::Surfaces => "surfaces",
            Self::Save => "save",
            Self::Event(ServerEvent::App(AppEvent::Output(..))) => "output",
            Self::Event(ServerEvent::App(_)) => "job answer",
            Self::Event(ServerEvent::Accepted(_)) => "connection",
            Self::Event(ServerEvent::Message(_, ClientMessage::Event(_))) => "input",
            Self::Event(ServerEvent::Message(_, ClientMessage::Request(_))) => "request",
            Self::Event(ServerEvent::Message(..)) => "message",
            Self::Event(ServerEvent::Shown(..)) => "shown",
            Self::Event(ServerEvent::Incompatible(_) | ServerEvent::Gone(_)) => "client gone",
            Self::Event(ServerEvent::Shutdown) => "signal",
        }
    }

    fn traced(&self) -> Option<Trace> {
        match self {
            Self::Refresh => Some(Trace::Refresh),
            Self::Answer
            | Self::Flush
            | Self::Draw
            | Self::Deliver
            | Self::Surfaces
            | Self::Save
            | Self::Event(ServerEvent::Shown(..)) => None,
            Self::Event(ServerEvent::App(ev)) if matches!(ev, AppEvent::Output(..)) || ev.remote_frame() => None,
            Self::Event(ServerEvent::App(ev)) if ev.echoes_a_flood() => Some(Trace::Flood),
            Self::Event(ServerEvent::Message(_, ClientMessage::Request(text)))
                if control::Command::unreported_request(text) =>
            {
                Some(Trace::Flood)
            }
            Self::Event(ServerEvent::Message(_, ClientMessage::Event(_))) => Some(Trace::Flood),
            Self::Event(ServerEvent::Accepted(_) | ServerEvent::Incompatible(_) | ServerEvent::Gone(_)) => {
                Some(Trace::Flood)
            }
            Self::Event(_) => Some(Trace::Step),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trace {
    Refresh,
    Flood,
    Step,
}

#[derive(Clone)]
struct Outbox {
    tx: Sender<ServerMessage>,
    queued: Arc<AtomicUsize>,
}

impl Outbox {
    fn send(&self, msg: ServerMessage) {
        self.queued.fetch_add(1, Ordering::Relaxed);
        if self.tx.send(msg).is_err() {
            self.queued.fetch_sub(1, Ordering::Relaxed);
        }
    }

    fn queued(&self) -> usize {
        self.queued.load(Ordering::Relaxed)
    }
}

struct Client {
    id: u64,
    size: Option<(u16, u16)>,
    zone: String,
    openers: Vec<Opener>,
    machines: Option<Machines>,
    used: u64,
    notify: Channel,
    browser: bool,
    sent: notify::Sent,
    pointer: Option<pointer::Terminal>,
    shape: Option<pointer::Shape>,
    graphics: Graphics,
    margins: bool,
    screen: Option<Screen>,
    pace: Pace,
    behind: bool,
    unsent: Unsent,
    out: Outbox,
    writer: JoinHandle<()>,
    dropped: u64,
    held: Option<String>,
}

impl Client {
    fn new(id: u64, out: Outbox, writer: JoinHandle<()>) -> Self {
        Self {
            id,
            size: None,
            zone: "UTC".into(),
            openers: Vec::new(),
            machines: None,
            used: 0,
            notify: Channel::Bell,
            browser: false,
            sent: notify::Sent::default(),
            pointer: None,
            shape: None,
            graphics: Graphics::default(),
            margins: false,
            screen: None,
            pace: Pace::new(false, None),
            behind: false,
            unsent: Unsent::default(),
            out,
            writer,
            dropped: 0,
            held: None,
        }
    }

    fn send(&mut self, msg: ServerMessage) {
        self.deliver(Instant::now());
        self.out.send(msg);
    }

    fn leave(&mut self, msg: ServerMessage) {
        self.write(&self.sent.closes());
        self.send(msg);
    }

    fn stream(&mut self, text: String) {
        self.catch_up();
        if self.dropped > 0 || self.out.queued() >= EVENTS_QUEUED {
            self.dropped += 1;
        } else {
            self.send(ServerMessage::Response(text));
        }
    }

    fn catch_up(&mut self) {
        if self.out.queued() < SNAPSHOTS_QUEUED
            && let Some(text) = self.held.take()
        {
            self.send(ServerMessage::Response(text));
        }
        if self.dropped == 0 || self.out.queued() >= EVENTS_QUEUED {
            return;
        }
        log::warning!("server", "events dropped", client = self.id, count = self.dropped);
        let time = crate::time::Stamp(SystemTime::now()).to_string();
        let notice = control::Event { time, what: What::Dropped { count: self.dropped }, ids: Ids::default() };
        if let Some(text) = notice.streamed() {
            self.send(ServerMessage::Response(text));
        }
        self.dropped = 0;
    }
}

struct Server {
    app: App,
    clients: Vec<Client>,
    area: Option<Rect>,
    next_client: u64,
    uses: u64,
    startup: Startup,
    size_from: SizeFrom,
    build: String,
    session: PathBuf,
    saver: Saver<state::State>,
    todo_saver: Saver<todo::Saved>,
    queue_saver: Saver<queue::Saved>,
    stats_saver: crate::agents::stats::Saver,
    restart: Option<PathBuf>,
    tx: Sender<ServerEvent>,
    drawn: Option<Instant>,
    printed_at: Option<Instant>,
    changed: bool,
    printed: bool,
    observed: Option<Instant>,
}

fn log_started(path: &Path, session: &Path, level: Level) {
    log::info!(
        "server",
        "started",
        version = version::CURRENT,
        build = version::build_id(),
        pid = std::process::id(),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        socket = path.display(),
        session = session.display(),
        level = format!("{level:?}").to_lowercase(),
    );
}

pub(crate) fn run() -> Result<()> {
    panics::log_to_stderr();
    let _ = setsid();
    let path = paths::socket();
    let (listener, _lock) = bind(&path)?;
    let level = log::level_from_env();
    if let Err(e) = log::start(&paths::log(), level) {
        eprintln!("cornercase server: cannot write its log to {}: {e}", paths::log().display());
    }
    startup::raise_open_files();
    if let Some(state) = path.parent().filter(|dir| dir.is_absolute())
        && let Err(e) = leave_launch_folder(state)
    {
        log::warning!("server", "could not leave the folder it started in", folder = state.display(), error = e);
    }
    let (tx, rx) = mpsc::channel();
    spawn_acceptor(listener, tx.clone());
    spawn_signal_thread(tx.clone())?;
    let (app_tx, app_rx) = mpsc::channel();
    spawn_forwarder(app_rx, tx.clone());
    crate::host::name::warm();

    let mut app = App::new(shell::default(), HostTheme::default(), &startup::config_file(), app_tx);
    let session = paths::session();
    log_started(&path, &session, level);
    let todo_saver = startup::prepare_app(&mut app, &path, &session);
    let mut server = Server::new(app, session, todo_saver, tx);
    server.serve(&rx);
    let _ = std::fs::remove_file(&path);
    server.shutdown();
    log::info!("server", "stopped", restart = server.restart.is_some());
    Ok(())
}

fn bind(path: &Path) -> Result<(UnixListener, File)> {
    let listen_error =
        |cause| Error::Listen { path: path.to_path_buf(), cause, custom: Folder::current() == Folder::Given };
    protocol::check_socket_dir(path, Folder::current())?;
    let lock = lock(path)?;
    if protocol::holds_a_file(path) {
        let cause = io::Error::other("a file that is not a socket is there; it is not removed");
        return Err(listen_error(cause));
    }
    let _ = std::fs::remove_file(path);
    Ok((UnixListener::bind(path).map_err(listen_error)?, lock))
}

fn lock(path: &Path) -> Result<File> {
    protocol::try_lock(path)
        .map_err(|cause| Error::Listen { path: path.to_path_buf(), cause, custom: Folder::current() == Folder::Given })?
        .ok_or_else(|| Error::ServerRunning(path.to_path_buf()))
}

fn spawn_acceptor(listener: UnixListener, tx: Sender<ServerEvent>) {
    thread::spawn(move || accept_all(&listener, &tx));
}

fn accept_all(listener: &UnixListener, tx: &Sender<ServerEvent>) {
    let mut said = None;
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if tx.send(ServerEvent::Accepted(stream)).is_err() {
                    return;
                }
            }
            Err(error) => said = startup::refused(&error, said),
        }
    }
}

fn spawn_signal_thread(tx: Sender<ServerEvent>) -> Result<()> {
    on_stop_signal(move || {
        let _ = tx.send(ServerEvent::Shutdown);
    })
    .map_err(Error::Signals)
}

fn spawn_forwarder(app_rx: Receiver<AppEvent>, tx: Sender<ServerEvent>) {
    thread::spawn(move || {
        for ev in app_rx {
            if tx.send(ServerEvent::App(ev)).is_err() {
                return;
            }
        }
    });
}

fn spawn_client_writer(
    mut stream: UnixStream,
    rx: Receiver<ServerMessage>,
    queued: Arc<AtomicUsize>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        for msg in rx {
            let sent = protocol::send(&mut stream, &msg);
            queued.fetch_sub(1, Ordering::Relaxed);
            if sent.is_err() {
                break;
            }
        }
        let _ = stream.shutdown(Shutdown::Both);
    })
}

fn spawn_client_reader(id: u64, mut stream: UnixStream, tx: Sender<ServerEvent>) {
    thread::spawn(move || {
        if let Some(last) = forward_messages(id, &mut stream, &tx) {
            let _ = tx.send(last);
        }
    });
}

fn forward_messages(id: u64, stream: &mut UnixStream, tx: &Sender<ServerEvent>) -> Option<ServerEvent> {
    loop {
        match protocol::recv::<ClientMessage>(stream) {
            Ok(Some(msg)) => {
                let event = match msg {
                    ClientMessage::Shown => ServerEvent::Shown(id, Instant::now()),
                    msg => ServerEvent::Message(id, msg),
                };
                if tx.send(event).is_err() {
                    return None;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Some(ServerEvent::Incompatible(id)),
            Ok(None) | Err(_) => return Some(ServerEvent::Gone(id)),
        }
    }
}

impl Server {
    fn new(app: App, session: PathBuf, todo_saver: Saver<todo::Saved>, tx: Sender<ServerEvent>) -> Self {
        let queue_path = paths::queue(&session);
        let queue_baseline = queue::read_saved(&queue_path).unwrap_or_else(|| app.queue_saved());
        let queue_saver = Saver::new(queue_path, Some(queue_baseline));
        let stats_saver = crate::agents::stats::Saver::new(paths::stats(&session), app.stats().revision());
        Self {
            app,
            clients: Vec::new(),
            area: None,
            next_client: 1,
            uses: 0,
            startup: Startup::Waiting,
            size_from: SizeFrom::Window,
            build: version::build_id(),
            saver: Saver::new(session.clone(), None),
            session,
            todo_saver,
            queue_saver,
            stats_saver,
            restart: None,
            tx,
            drawn: None,
            printed_at: None,
            changed: true,
            printed: false,
            observed: None,
        }
    }

    fn serve(&mut self, rx: &Receiver<ServerEvent>) {
        self.serve_with(rx, Self::step);
    }

    fn serve_with(&mut self, rx: &Receiver<ServerEvent>, run: impl Fn(&mut Self, Step) -> ControlFlow<()>) {
        loop {
            if self.run_steps(&run).is_break() {
                return;
            }
            let ControlFlow::Continue(first) = self.next_event(rx) else { return };
            if self.run_events(first, rx, &run).is_break() {
                return;
            }
        }
    }

    fn run_events(
        &mut self,
        first: Option<ServerEvent>,
        rx: &Receiver<ServerEvent>,
        run: &impl Fn(&mut Self, Step) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let started = Instant::now();
        for ev in first.into_iter().chain(std::iter::from_fn(|| rx.try_recv().ok())) {
            if self.contain(Step::Event(ev), run) == Some(ControlFlow::Break(())) {
                return ControlFlow::Break(());
            }
            if started.elapsed() >= FRAME {
                break;
            }
        }
        ControlFlow::Continue(())
    }

    fn run_steps(&mut self, run: &impl Fn(&mut Self, Step) -> ControlFlow<()>) -> ControlFlow<()> {
        for step in [Step::Refresh, Step::Answer, Step::Flush] {
            if self.contain(step, run) == Some(ControlFlow::Break(())) {
                return ControlFlow::Break(());
            }
        }
        if self.due(Instant::now()) {
            self.contain(Step::Draw, run);
        }
        self.contain(Step::Deliver, run);
        self.contain(Step::Surfaces, run);
        self.contain(Step::Save, run);
        ControlFlow::Continue(())
    }

    fn next_event(&mut self, rx: &Receiver<ServerEvent>) -> ControlFlow<(), Option<ServerEvent>> {
        let now = Instant::now();
        let tick = [self.app.tick(now), self.next_frame(now)].into_iter().flatten().fold(TICK, Duration::min);
        match rx.recv_timeout(tick) {
            Ok(ev) => ControlFlow::Continue(Some(ev)),
            Err(RecvTimeoutError::Timeout) => {
                self.changed = true;
                ControlFlow::Continue(None)
            }
            Err(RecvTimeoutError::Disconnected) => ControlFlow::Break(()),
        }
    }

    fn step(&mut self, step: Step) -> ControlFlow<()> {
        let traced = step.traced();
        let flow = self.run_step(step);
        match traced {
            Some(Trace::Refresh) => self.app.trace_refresh(),
            Some(Trace::Flood) => self.app.trace_flood(),
            Some(Trace::Step) => self.app.trace(),
            None => {}
        }
        if self.restart.is_none()
            && let Some(exe) = self.app.take_restart()
        {
            log::info!("server", "restart once no agent is at work");
            self.restart = Some(exe);
        }
        if self.restart.is_some() { ControlFlow::Break(()) } else { flow }
    }

    fn run_step(&mut self, step: Step) -> ControlFlow<()> {
        match step {
            Step::Refresh => self.app.refresh(Instant::now()),
            Step::Answer => self.answer(),
            Step::Flush => self.flush(),
            Step::Draw => self.draw(),
            Step::Deliver => self.deliver(),
            Step::Surfaces => self.surfaces(Instant::now()),
            Step::Save => self.save(Instant::now()),
            Step::Event(ev) => return self.handle(ev),
        }
        ControlFlow::Continue(())
    }

    fn contain(&mut self, step: Step, run: impl Fn(&mut Self, Step) -> ControlFlow<()>) -> Option<ControlFlow<()>> {
        let drawing = matches!(step, Step::Draw);
        let interacting = drawing || matches!(step, Step::Event(ServerEvent::Message(_, ClientMessage::Event(_))));
        let name = step.name();
        let started = Instant::now();
        let done = panics::contain(|| run(self, step));
        let took = started.elapsed();
        if took >= SLOW_STEP {
            log::warning!("server", "slow step", step = name, ms = took.as_millis());
        } else if drawing && took >= FRAME {
            log::debug!("server", "slow frame", ms = took.as_millis());
        }
        if done.is_none() {
            log::error!("server", "step panicked", step = name, interacting = interacting);
            self.recover(interacting, drawing);
        }
        done
    }

    fn recover(&mut self, interacting: bool, drawing: bool) {
        if interacting {
            self.app.reset_interaction();
        }
        if drawing && let Some(area) = self.area {
            self.changed = true;
            for client in &mut self.clients {
                client.reset_screen(area);
            }
        }
        self.app.answer_lost_requests();
        self.app.report_bug();
    }

    fn answer(&mut self) {
        for (id, text) in self.app.take_answers() {
            if let Some(client) = self.client_mut(id) {
                client.send(ServerMessage::Response(text));
            }
        }
        let mut ended = Vec::new();
        for (id, streamed) in self.app.take_events() {
            match (self.client_mut(id), streamed) {
                (Some(client), Streamed::Event(text)) => client.stream(text),
                (Some(client), Streamed::Snapshot(text)) => client.held = Some(text),
                (Some(_), Streamed::End) => ended.push(id),
                (None, _) => {}
            }
        }
        self.clients.iter_mut().for_each(Client::catch_up);
        for id in ended {
            if let Some(client) = self.client_mut(id) {
                client.send(ServerMessage::Detached);
            }
            self.remove(id);
        }
    }

    fn save(&mut self, now: Instant) {
        if self.observed.is_some_and(|at| now.saturating_duration_since(at) < SAVE_EVERY) {
            return;
        }
        self.observed = Some(now);
        if self.started() {
            match self.saver.observe(self.app.state(), now) {
                Ok(true) => log::debug!("server", "session saved", path = self.session.display()),
                Ok(false) => {}
                Err(e) => log::error!("server", "failed to save the session", error = e),
            }
        }
        let stats = self.stats_saver.observe(self.app.stats(), SystemTime::now(), now);
        logged_save(stats, "stats", ("saved", "failed to save"));
        let queue = self.queue_saver.observe(self.app.queue_saved(), now);
        logged_save(queue, "server", ("queue saved", "failed to save the queue"));
        let todos = self.todo_saver.observe(self.app.todos_saved(), now);
        logged_save(todos, "server", ("todo list saved", "failed to save the todo list"));
    }

    fn flush(&mut self) {
        self.flush_pointer();
        let Self { app, clients, .. } = self;
        for bytes in app.take_host_writes() {
            for client in clients.iter_mut().filter(|c| c.screen.is_some()) {
                client.write(&bytes);
            }
        }
        self.flush_notifications();
        self.flush_sounds();
        self.flush_opens();
        self.flush_links();
        self.flush_tunnel_orders();
    }

    fn flush_pointer(&mut self) {
        let Self { app, clients, area, .. } = self;
        let Some(area) = *area else { return };
        if !clients.iter().any(|c| c.pointer.is_some()) {
            return;
        }
        let shape = app.pointer(area);
        for client in clients.iter_mut().filter(|c| c.screen.is_some()) {
            if let Some(terminal) = client.pointer
                && client.shape != Some(shape)
            {
                client.shape = Some(shape);
                client.write(&terminal.encode(shape));
            }
        }
    }

    fn handle(&mut self, ev: ServerEvent) -> ControlFlow<()> {
        if log::enabled(Level::Debug) {
            describe(&ev);
        }
        match &ev {
            ServerEvent::App(AppEvent::Output(id, ..)) => self.printed = self.printed || self.app.shows(*id),
            ServerEvent::App(ev) if ev.remote_frame() => self.printed = true,
            ServerEvent::Shown(..) => {}
            _ => {
                self.changed = true;
                self.app.touch_surfaces();
            }
        }
        self.dispatch(ev)?;
        if self.restart.is_some() {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn dispatch(&mut self, ev: ServerEvent) -> ControlFlow<()> {
        match ev {
            ServerEvent::Shutdown => {
                log::info!("server", "stopping on a signal");
                return ControlFlow::Break(());
            }
            ServerEvent::App(ev) => self.handle_app(ev),
            ServerEvent::Accepted(stream) => self.accept(stream),
            ServerEvent::Message(id, message) => return self.message(id, message),
            ServerEvent::Shown(id, at) => self.shown(id, at),
            ServerEvent::Incompatible(id) => self.reject(id, OTHER_BUILD),
            ServerEvent::Gone(id) => self.remove(id),
        }
        ControlFlow::Continue(())
    }

    fn message(&mut self, id: u64, message: ClientMessage) -> ControlFlow<()> {
        if id < self.next_client && self.client_mut(id).is_none() {
            return ControlFlow::Continue(());
        }
        if self.refused(id, &message) {
            return ControlFlow::Continue(());
        }
        match message {
            ClientMessage::KillServer => {
                log::info!("server", "kill-server received", client = id);
                return ControlFlow::Break(());
            }
            ClientMessage::Hello(hello) => self.hello(id, *hello),
            ClientMessage::Event(ev) => self.input(id, ev),
            ClientMessage::Activated(token) => self.app.notification_clicked(&token),
            ClientMessage::OpenFailed(failed) => self.app.open_failed(id, &failed),
            ClientMessage::Restart => {
                log::info!("server", "restart requested", client = id);
                self.restart = Some(std::env::current_exe().unwrap_or_default());
            }
            ClientMessage::Request(text) => self.request(id, &text),
            ClientMessage::Graphics(graphics) => self.images_changed(id, graphics),
            ClientMessage::Machines(machines) => self.machines_changed(id, machines),
            ClientMessage::Tunnels(holding) => self.tunnels_reported(id, holding),
            ClientMessage::Shown => self.shown(id, Instant::now()),
            ClientMessage::Deflate => {}
        }
        ControlFlow::Continue(())
    }

    fn request(&mut self, id: u64, text: &str) {
        self.app.request(id, text, self.area, Instant::now());
        if let Some((client, size)) = self.app.take_start() {
            self.start_server(client, size);
        }
    }

    fn images_changed(&mut self, id: u64, graphics: Support) {
        log::info!(
            "server",
            "client images changed",
            client = id,
            images = graphics.images(),
            cell = graphics.cell_size(),
            missing = graphics.why_not(),
            icons = graphics.nerd_font
        );
        if let Some(client) = self.client_mut(id) {
            client.graphics.update(graphics);
        }
    }

    fn handle_app(&mut self, ev: AppEvent) {
        if let Err(e) = self.app.handle_event(ev, self.area.unwrap_or_default()) {
            log::error!("app", "an event failed", error = e);
        }
    }

    fn accept(&mut self, stream: UnixStream) {
        if let Err(e) = protocol::check_peer(&stream, protocol::own_uid()) {
            log::warning!("server", "connection refused", error = e);
            return;
        }
        let Ok(reader) = stream.try_clone() else { return };
        let peer = crate::os::socket::peer_pid(&stream).ok().filter(|pid| *pid > 0);
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        let id = self.next_client;
        self.next_client += 1;
        self.app.client_connected(id, peer);
        let (tx, out_rx) = mpsc::channel();
        let out = Outbox { tx, queued: Arc::new(AtomicUsize::new(0)) };
        let writer = spawn_client_writer(stream, out_rx, Arc::clone(&out.queued));
        spawn_client_reader(id, reader, self.tx.clone());
        self.clients.push(Client::new(id, out, writer));
    }

    fn send_to(&mut self, id: u64, msg: ServerMessage) {
        if let Some(client) = self.client_mut(id) {
            client.send(msg);
        }
    }

    fn client_mut(&mut self, id: u64) -> Option<&mut Client> {
        self.clients.iter_mut().find(|c| c.id == id)
    }

    fn input(&mut self, id: u64, ev: Event) {
        let Some(client) = self.client_mut(id).filter(|c| c.size.is_some()) else { return };
        client.pace.used(Instant::now());
        if let Event::Resize(cols, rows) = ev {
            client.size = Some((cols, rows));
            self.fit(Some(id));
            return;
        }
        if let Event::FocusGained | Event::FocusLost = ev {
            if ev == Event::FocusGained {
                client.repaint();
            }
            self.app.window_focus(id, ev == Event::FocusGained, Instant::now());
            return;
        }
        let used = is_use(&ev);
        if used {
            self.touch(id);
            self.fit(None);
        }
        let Some(area) = self.area else { return };
        if let Some(client) = self.clients.iter().find(|client| client.id == id) {
            self.app.set_queue_zone(client.zone.clone());
            self.app.set_faces(client.graphics.faces());
            self.app.set_window(id, &client.openers);
            self.app.set_machines(id, client.machines.clone());
        }
        if let Err(e) = self.app.handle_event(AppEvent::Input(ev), area) {
            log::warning!("app", "input failed", error = e);
        }
        if used {
            self.app.window_used();
        }
        self.after_input(id);
    }

    fn after_input(&mut self, id: u64) {
        self.restart = self.app.take_restart();
        if self.restart.is_some() {
            log::info!("server", "restart chosen in the window", client = id);
        }
        if self.app.take_detach() {
            log::info!("server", "client detached", client = id);
            if let Some(client) = self.client_mut(id) {
                client.leave(ServerMessage::Detached);
            }
            self.remove(id);
        }
    }

    fn touch(&mut self, id: u64) {
        self.uses += 1;
        let uses = self.uses;
        if let Some(client) = self.client_mut(id) {
            client.used = uses;
        }
    }

    fn reject(&mut self, id: u64, reason: &str) {
        log::warning!("server", "client rejected", client = id);
        if let Some(client) = self.client_mut(id) {
            client.send(ServerMessage::Rejected(reason.into()));
        }
        self.remove(id);
    }

    fn remove(&mut self, id: u64) {
        if let Some(client) = self.clients.iter().find(|c| c.id == id) {
            let level = if client.size.is_some() { Level::Info } else { Level::Debug };
            log::event!(level, "server", "client gone", client = id);
        }
        self.app.forget(id);
        let before = self.clients.len();
        self.clients.retain(|c| c.id != id);
        if self.clients.len() != before {
            self.show_latest_machines();
            self.fit(None);
            if self.clients.iter().all(|c| c.size.is_none()) {
                self.app.window_gone();
            }
        }
    }

    fn shutdown(&mut self) {
        if let Err(e) = self.stats_saver.flush(self.app.stats(), SystemTime::now()) {
            log::error!("stats", "failed to save", error = e);
        }
        if let Err(e) =
            self.todo_saver.observe(self.app.todos_saved(), Instant::now()).and_then(|_| self.todo_saver.flush())
        {
            log::error!("server", "failed to save the todo list", error = e);
        }
        if self.restart.is_some()
            && self.started()
            && let Err(e) = persist::save(&self.session, &self.app.state())
        {
            log::error!("server", "failed to save the session", error = e);
        }
        if let Err(e) =
            self.queue_saver.observe(self.app.queue_saved(), Instant::now()).and_then(|_| self.queue_saver.flush())
        {
            log::error!("server", "failed to save the queue", error = e);
        }
        self.app.flush_heavy_learned();
        self.app.stop_background();
        self.answer();
        for mut client in self.clients.drain(..) {
            client.leave(self.restart.clone().map_or(ServerMessage::Shutdown, ServerMessage::Restart));
            let Client { out, screen, writer, .. } = client;
            drop((out, screen));
            let _ = writer.join();
        }
    }
}

fn logged_save(saved: io::Result<bool>, target: &str, (done, failed): (&str, &str)) {
    match saved {
        Ok(true) => log::debug!(target, done),
        Ok(false) => {}
        Err(e) => log::error!(target, failed, error = e),
    }
}

fn describe(ev: &ServerEvent) {
    match ev {
        ServerEvent::App(AppEvent::Output(..)) => {}
        ServerEvent::App(ev) if ev.remote_frame() => {}
        ServerEvent::App(ev) => log::debug!("server", "job answered", job = ev.name()),
        ServerEvent::Accepted(_) => log::debug!("server", "connection"),
        ServerEvent::Message(id, ClientMessage::Event(ev)) => {
            if let Some(input) = input(ev) {
                log::debug!("server", "input", client = id, event = input);
            }
        }
        ServerEvent::Message(id, ClientMessage::Request(_)) => log::debug!("server", "request", client = id),
        ServerEvent::Message(id, ClientMessage::Hello(_)) => log::debug!("server", "hello", client = id),
        ServerEvent::Message(..)
        | ServerEvent::Shown(..)
        | ServerEvent::Incompatible(_)
        | ServerEvent::Gone(_)
        | ServerEvent::Shutdown => {}
    }
}

fn input(ev: &Event) -> Option<String> {
    let with = |modifiers: KeyModifiers| {
        if modifiers.is_empty() { String::new() } else { format!(" with {modifiers}") }
    };
    Some(match ev {
        Event::Key(key) => {
            let code = match key.code {
                KeyCode::Char(_) => "a character".to_string(),
                code => code.to_string(),
            };
            let kind = if key.kind == KeyEventKind::Press { String::new() } else { format!(" {:?}", key.kind) };
            format!("key {code}{}{kind}", with(key.modifiers))
        }
        Event::Mouse(mouse) if mouse.kind == MouseEventKind::Moved => return None,
        Event::Mouse(mouse) => {
            format!("mouse {:?} at {},{}{}", mouse.kind, mouse.column, mouse.row, with(mouse.modifiers))
        }
        Event::Paste(text) => format!("paste of {} bytes", text.len()),
        Event::Resize(cols, rows) => format!("resize {cols}x{rows}"),
        Event::FocusGained => "focus gained".into(),
        Event::FocusLost => "focus lost".into(),
    })
}

fn is_use(ev: &Event) -> bool {
    match ev {
        Event::Key(_) | Event::Paste(_) => true,
        Event::Mouse(mouse) => mouse.kind != MouseEventKind::Moved,
        Event::FocusGained | Event::FocusLost | Event::Resize(..) => false,
    }
}

#[cfg(test)]
mod tests;
