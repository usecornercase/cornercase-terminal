use std::io::{self, Write, stdin, stdout};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::DefaultTerminal;
use ratatui::backend::{Backend, ClearType};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

pub(super) use self::asked::Asked;
use self::imp::{Handle, read, watch_signals};
use self::switch::Switch;
use self::tunnels::{Ssh, Tunnels};
use super::probe::{env, finish_tmux_check, start_tmux_check, window_cell};
use super::{Ending, Guard, Host, INPUT_POLL, Link, Source, Target, input};
use crate::error::{Error, Result};
use crate::graphics::Support;
use crate::graphics::detect::{self, Facts, Outer};
use crate::host::notify::{self, Channel};
use crate::host::open::{Browse, Failed, Link as OpenLink, Open, Opener, Openers};
use crate::host::sound::{self, Cue, Player};
use crate::host::theme::HostTheme;
use crate::paths;
use crate::plugins::Supervisor;
use crate::protocol::{self, ClientMessage, Hello, MachineOrder, ServerMessage, TunnelOrder};
use crate::remote::tunnel::Watched;
use crate::remote::{self, Stderr};
use crate::ui::remote::{self as notice, Notice, Shown};
use crate::{host::pointer, version};

mod asked;
mod mouse;
mod switch;
mod tunnels;

enum Incoming {
    Input(Event),
    Activated(String),
    Shown,
    OpenFailed(u64, Failed),
    InputEnded,
    Server(u64, Received),
    Linked(u64, Result<Link>),
    Switched(u64, Result<Link>),
    Signal,
    Tmux(Option<Outer>),
    Tunnel(u64, Watched),
}

enum Received {
    Message(ServerMessage),
    Invalid,
    Ended,
}

enum Next {
    Show(Vec<u8>),
    Paced(Vec<u8>, u16),
    End(Ending),
    Reconnect,
    Sound(Cue),
    Open(Open),
    Browse(Browse),
    Machine(MachineOrder),
    Tunnel(TunnelOrder),
    Link(OpenLink),
    Nothing,
}

fn next(received: Received, reconnects: bool) -> Result<Next> {
    Ok(match received {
        Received::Message(ServerMessage::Frame(bytes)) => Next::Show(bytes),
        Received::Message(ServerMessage::Paced { bytes, asks }) => Next::Paced(bytes, asks),
        Received::Message(ServerMessage::Rejected(reason)) => return Err(Error::Rejected(reason)),
        Received::Invalid => return Err(Error::Rejected(INCOMPATIBLE.into())),
        Received::Message(ServerMessage::Restart(_)) | Received::Ended if reconnects => Next::Reconnect,
        Received::Message(ServerMessage::Restart(_)) => Next::End(Ending::Restart),
        Received::Message(ServerMessage::Response(_)) => Next::Nothing,
        Received::Message(ServerMessage::Sound(cue)) => Next::Sound(cue),
        Received::Message(ServerMessage::Open(open)) => Next::Open(open),
        Received::Message(ServerMessage::Browse(browse)) => Next::Browse(browse),
        Received::Message(ServerMessage::Machine(order)) => Next::Machine(order),
        Received::Message(ServerMessage::Tunnel(order)) => Next::Tunnel(order),
        Received::Message(ServerMessage::Link(link)) => Next::Link(link),
        Received::Message(ServerMessage::Detached | ServerMessage::Shutdown) | Received::Ended => {
            Next::End(Ending::Detached)
        }
    })
}

fn until_next_second(left: Duration) -> Duration {
    match left.subsec_nanos() {
        0 => left.min(SECOND),
        nanos => Duration::from_nanos(nanos.into()),
    }
}

fn seconds(left: Duration) -> u64 {
    u64::try_from(left.as_millis().div_ceil(1000)).unwrap_or(u64::MAX)
}

#[derive(Debug, Default)]
struct Retries {
    failures: u32,
    shown: bool,
}

impl Retries {
    fn linked(&mut self) {
        self.shown = false;
    }

    fn showed(&mut self) {
        self.shown = true;
        self.failures = 0;
    }

    fn lost(&mut self) -> Duration {
        if !self.shown {
            self.failures += 1;
        }
        self.delay()
    }

    fn failed(&mut self) -> Duration {
        self.failures += 1;
        self.delay()
    }

    fn delay(&self) -> Duration {
        if self.failures == 0 { Duration::ZERO } else { remote::backoff(self.failures) }
    }
}

struct Lost {
    retry_at: Option<Instant>,
    error: Option<String>,
    stderr: Option<Stderr>,
    hovered: bool,
}

struct Window<'a> {
    terminal: &'a mut DefaultTerminal,
    target: Target,
    tx: Sender<Incoming>,
    theme: HostTheme,
    notify: Channel,
    pointer: Option<pointer::Terminal>,
    name: Option<String>,
    facts: Facts,
    graphics: Support,
    probe: String,
    trip: Option<Duration>,
    tty: Option<String>,
    tmux_check: TmuxCheck,
    generation: u64,
    ids: u64,
    asked: &'a mut Asked,
    out: Option<Sender<ClientMessage>>,
    guard: Option<Guard>,
    lost: Option<Lost>,
    retries: Retries,
    player: Option<Player>,
    openers: Openers,
    switch: Option<Switch>,
    switches: u64,
    plugins: Option<Supervisor>,
    tunnels: Tunnels,
}

impl Window<'_> {
    fn link(&mut self, link: Link) -> Result<()> {
        self.generation = self.next_id();
        let Link { reader, writer, guard } = link;
        self.remember(self.lost.is_some());
        let hello = self.hello(&self.target, &self.openers)?;
        let out = spawn_writer(writer, &self.target);
        let _ = out.send(ClientMessage::Hello(Box::new(hello)));
        spawn_reader(self.generation, reader, self.tx.clone());
        self.out = Some(out);
        self.guard = Some(guard);
        self.lost = None;
        self.retries.linked();
        self.tunnels.sync(self.target.machine(), Instant::now());
        self.report_tunnels();
        Ok(())
    }

    fn report_tunnels(&self) {
        if matches!(self.target, Target::Remote(_)) {
            self.send_out(ClientMessage::Tunnels(self.tunnels.holding()));
        }
    }

    fn next_id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }

    fn hello(&self, here: &Target, openers: &Openers) -> Result<Hello> {
        let size = self.terminal.size()?;
        Ok(Hello {
            version: protocol::VERSION,
            build: version::build_id(),
            cols: size.width,
            rows: size.height,
            theme: self.theme.clone(),
            notify: self.notify,
            terminal: self.name.clone(),
            pointer: self.pointer,
            graphics: self.graphics.clone(),
            probe: self.probe.clone(),
            zone: crate::queue::clock::local_zone(),
            openers: openers.ids(),
            machines: Some(Self::machines_at(here)),
            answers: self.asked.answers(),
            trip: trip_to(here, self.trip),
            margins: self.facts.replies.margins,
        })
    }

    fn wait(&self, now: Instant) -> Duration {
        let retry = self.lost.as_ref().and_then(|lost| lost.retry_at);
        let retry = retry.map_or(Duration::MAX, |at| until_next_second(at.saturating_duration_since(now)));
        let answer = self.switch_deadline().map_or(Duration::MAX, |at| at.saturating_duration_since(now));
        let tunnels = self.tunnels.next_wake(self.out.is_some());
        let tunnels = tunnels.map_or(Duration::MAX, |at| at.saturating_duration_since(now));
        retry.min(answer).min(tunnels)
    }

    fn handle(&mut self, incoming: Incoming) -> Result<Option<Ending>> {
        match incoming {
            Incoming::Signal | Incoming::InputEnded => Ok(Some(Ending::Detached)),
            Incoming::Input(Event::Paste(text)) => self.paste(&text),
            Incoming::Input(ev) => self.input(ev),
            Incoming::Activated(token) => {
                self.send_out(ClientMessage::Activated(token));
                Ok(None)
            }
            Incoming::Shown => {
                self.shown();
                Ok(None)
            }
            Incoming::OpenFailed(generation, failed) => {
                if generation == self.generation {
                    self.send_out(ClientMessage::OpenFailed(failed));
                }
                Ok(None)
            }
            Incoming::Tmux(outer) => {
                self.tmux_checked(outer);
                Ok(None)
            }
            Incoming::Tunnel(attempt, watched) => {
                if self.tunnels.watched(attempt, watched, Instant::now()) {
                    self.report_tunnels();
                }
                Ok(None)
            }
            Incoming::Server(generation, received) if generation == self.generation => self.handle_server(received),
            Incoming::Server(id, received) if self.pending_id() == Some(id) => self.answered(received),
            Incoming::Linked(generation, linked) if generation == self.generation => self.linked(linked),
            Incoming::Switched(id, linked) => {
                self.switched(id, linked)?;
                Ok(None)
            }
            Incoming::Server(..) | Incoming::Linked(..) => Ok(None),
        }
    }

    fn linked(&mut self, linked: Result<Link>) -> Result<Option<Ending>> {
        match linked {
            Ok(link) => self.link(link)?,
            Err(e) if remote::fatal(&e) => return Err(e),
            Err(e) => self.failed(&e)?,
        }
        Ok(None)
    }

    fn shown(&mut self) {
        if self.asked.answered(self.generation, Instant::now()) {
            self.send_out(ClientMessage::Shown);
        }
    }

    fn paste(&mut self, text: &str) -> Result<Option<Ending>> {
        let (text, answers) = self.asked.in_paste(text, self.generation, Instant::now());
        for _ in 0..answers {
            self.send_out(ClientMessage::Shown);
        }
        self.input(Event::Paste(text))
    }

    fn send_out(&self, message: ClientMessage) {
        if let Some(out) = &self.out {
            let _ = out.send(message);
        }
    }

    fn handle_server(&mut self, received: Received) -> Result<Option<Ending>> {
        let next = next(received, self.target.reconnects())?;
        let Some(next) = (if self.switch.is_some() { self.while_switching(next) } else { Some(next) }) else {
            return Ok(None);
        };
        match next {
            Next::Show(bytes) => self.show(&bytes)?,
            Next::Paced(bytes, asks) => {
                self.asked.add(asks, self.generation, Instant::now());
                self.show(&bytes)?;
            }
            Next::End(ending) => return Ok(Some(ending)),
            Next::Reconnect => self.lose()?,
            Next::Sound(cue) => {
                if let Some(player) = &mut self.player {
                    player.play(&cue, Instant::now());
                }
            }
            Next::Open(open) => self.openers.open(&open, self.report_failure()),
            Next::Browse(browse) => self.browse(browse),
            Next::Link(link) => self.open_link(&link),
            Next::Tunnel(order) => {
                self.tunnels.order(order, Instant::now());
                self.report_tunnels();
            }
            Next::Machine(order) => self.order(order)?,
            Next::Nothing => {}
        }
        Ok(None)
    }

    fn show(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.retries.showed();
        let mut out = stdout();
        out.write_all(bytes)?;
        out.flush()
    }

    fn report_failure(&self) -> impl FnOnce(Failed) + Send + 'static {
        let (tx, generation) = (self.tx.clone(), self.generation);
        move |failed| {
            let _ = tx.send(Incoming::OpenFailed(generation, failed));
        }
    }

    fn open_link(&self, link: &OpenLink) {
        if matches!(self.target, Target::Local) {
            self.openers.link(link, self.report_failure());
        }
    }

    fn browse(&mut self, browse: Browse) {
        let failed = self.report_failure();
        if matches!(self.target, Target::Local) {
            return self.openers.browse(browse, failed);
        }
        match self.tunnels.browse(browse) {
            Ok(local) => self.tunnels.browser().browse(local, failed),
            Err(reason) => failed(Failed { opener: Opener::Default, reason }),
        }
    }

    fn input(&mut self, ev: Event) -> Result<Option<Ending>> {
        if matches!(ev, Event::Resize(..)) {
            self.facts.resized(window_cell());
            if self.decide_again() {
                self.send_graphics();
            }
            if self.facts.checks_tmux_again() {
                self.check_tmux();
            }
        }
        if self.switch.is_some() {
            return self.switch_input(&ev);
        }
        if let Some(out) = &self.out {
            let _ = out.send(ClientMessage::Event(ev));
            return Ok(None);
        }
        let screen = self.screen()?;
        let Some(lost) = &mut self.lost else { return Ok(None) };
        match ev {
            Event::Key(key) if key.code == KeyCode::Esc && key.kind != KeyEventKind::Release => {
                return Ok(Some(Ending::GaveUp(self.target.host().to_string())));
            }
            Event::Mouse(mouse) => {
                let on = notice::hit(screen, &[notice::Button::Quit], Position::new(mouse.column, mouse.row)).is_some();
                if on && mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    return Ok(Some(Ending::GaveUp(self.target.host().to_string())));
                }
                if on != lost.hovered {
                    lost.hovered = on;
                    self.show_notice()?;
                }
            }
            Event::Resize(..) => {
                self.wipe()?;
                self.show_notice()?;
            }
            _ => {}
        }
        Ok(None)
    }

    fn decide_again(&mut self) -> bool {
        let graphics = Support { id_hi: self.graphics.id_hi, ..detect::decide(&self.facts, env) };
        let changed = graphics != self.graphics;
        self.graphics = graphics;
        changed
    }

    fn send_graphics(&self) {
        if let Some(out) = &self.out {
            let _ = out.send(ClientMessage::Graphics(self.graphics.clone()));
        }
    }

    fn check_tmux(&mut self) {
        if self.tmux_check.running {
            self.tmux_check.again = true;
            return;
        }
        self.tmux_check.running = true;
        let (tx, tty) = (self.tx.clone(), self.tty.clone());
        thread::spawn(move || {
            let outer = start_tmux_check().and_then(|child| finish_tmux_check(child, tty.as_deref()));
            let _ = tx.send(Incoming::Tmux(outer));
        });
    }

    fn tmux_checked(&mut self, outer: Option<Outer>) {
        self.tmux_check.running = false;
        if let Some(outer @ Outer::Local { .. }) = outer {
            self.facts.tmux = Some(outer);
            if self.decide_again() {
                self.send_graphics();
            }
        }
        if std::mem::take(&mut self.tmux_check.again) {
            self.check_tmux();
        }
    }

    fn tick(&mut self, now: Instant) -> Result<()> {
        self.expire_switch(now)?;
        if self.tunnels.tick(now, self.out.is_some()) {
            self.report_tunnels();
        }
        let Some(lost) = &mut self.lost else { return Ok(()) };
        if lost.retry_at.is_some_and(|at| at <= now) {
            lost.retry_at = None;
            let (target, tx, generation) = (self.target.clone(), self.tx.clone(), self.generation);
            thread::spawn(move || {
                let _ = tx.send(Incoming::Linked(generation, target.connect(true)));
            });
        }
        self.show_notice()
    }

    fn lose(&mut self) -> Result<()> {
        self.generation = self.next_id();
        self.out = None;
        let stderr = self.guard.take().and_then(|mut guard| guard.stderr.take());
        let retry_at = Some(Instant::now() + self.retries.lost());
        self.lost = Some(Lost { retry_at, error: None, stderr, hovered: false });
        self.tick(Instant::now())
    }

    fn failed(&mut self, error: &Error) -> Result<()> {
        let Some(lost) = &mut self.lost else { return Ok(()) };
        lost.retry_at = Some(Instant::now() + self.retries.failed());
        lost.error = Some(remote::reason(error));
        self.show_notice()
    }

    fn wipe(&mut self) -> Result<()> {
        self.terminal.backend_mut().clear_region(ClearType::All)?;
        Ok(())
    }

    fn screen(&self) -> Result<Rect> {
        let size = self.terminal.size()?;
        Ok(Rect::new(0, 0, size.width, size.height))
    }

    fn show_notice(&mut self) -> Result<()> {
        let screen = self.screen()?;
        let error = self.lost.as_ref().and_then(|lost| lost.error.clone().or_else(|| lost.stderr.as_ref()?.last()));
        let shown = if let Some(switch) = &self.switch {
            Shown::Switch(switch.shown(&self.target))
        } else if let Some(lost) = &self.lost {
            let retry_in = lost.retry_at.map(|at| seconds(at.saturating_duration_since(Instant::now())));
            Shown::Lost(Notice { host: self.target.host(), retry_in, error: error.as_deref(), hovered: lost.hovered })
        } else {
            return Ok(());
        };
        let mut buf = Buffer::empty(screen);
        notice::draw(&mut buf, &self.theme, &shown);
        let r = notice::area(screen);
        let cells = buf.content.iter().enumerate().filter_map(|(i, cell)| {
            let (x, y) = buf.pos_of(i);
            r.contains(Position::new(x, y)).then_some((x, y, cell))
        });
        let backend = self.terminal.backend_mut();
        backend.draw(cells)?;
        backend.hide_cursor()?;
        Backend::flush(backend)?;
        Ok(())
    }
}

#[derive(Debug, Default)]
struct TmuxCheck {
    running: bool,
    again: bool,
}

fn trip_to(target: &Target, trip: Option<Duration>) -> Option<Duration> {
    trip.filter(|_| !target.reconnects())
}

pub(super) fn attach(
    link: Link,
    target: &Target,
    terminal: &mut DefaultTerminal,
    host: Host,
    asked: &mut Asked,
) -> Result<Ending> {
    let Host { theme, facts, graphics, probe, trip, tty, probe_timed_out, pointer } = host;
    let name = facts.replies.terminal.clone();
    let notify = notify::detect(name.as_deref(), env);
    let (tx, rx) = mpsc::channel();
    let mut window = Window {
        terminal,
        target: target.clone(),
        tx: tx.clone(),
        theme,
        notify,
        pointer,
        name,
        facts,
        graphics,
        probe,
        trip,
        tty,
        tmux_check: TmuxCheck::default(),
        generation: 0,
        ids: 0,
        asked,
        out: None,
        guard: None,
        lost: None,
        retries: Retries::default(),
        player: local_player(),
        openers: openers_for(target),
        switch: None,
        switches: 0,
        plugins: None,
        tunnels: Tunnels::new(Box::new(Ssh { tx: tx.clone() }), local_openers(), remote::tunnels::file()),
    };
    window.sync_plugins();
    window.link(link)?;
    let _threads = Threads::spawn(tx, probe_timed_out)?;
    let ended = run_window(&mut window, &rx);
    if window.target.machine() == target.machine() { ended } else { ended.map_err(|e| Error::Elsewhere(Box::new(e))) }
}

impl Window<'_> {
    fn sync_plugins(&mut self) {
        let local = matches!(self.target, Target::Local);
        if !local {
            self.plugins = None;
        } else if self.plugins.is_none() {
            self.plugins = Some(Supervisor::of_a_window());
        }
    }
}

fn local_player() -> Option<Player> {
    sound::local_machine(|name| std::env::var(name).ok())
        .then(|| Player::detect(paths::session().parent().map(Path::to_path_buf).unwrap_or_default()))
}

fn local_openers() -> Openers {
    Openers::detect(|name| std::env::var(name).ok())
}

fn openers_for(target: &Target) -> Openers {
    if matches!(target, Target::Local) { local_openers() } else { Openers::default() }
}

fn run_window(window: &mut Window<'_>, rx: &Receiver<Incoming>) -> Result<Ending> {
    loop {
        let ending = match rx.recv_timeout(window.wait(Instant::now())) {
            Ok(incoming) => {
                let ending = window.handle(incoming)?;
                if ending.is_none() && window.wait(Instant::now()).is_zero() {
                    window.tick(Instant::now())?;
                }
                ending
            }
            Err(RecvTimeoutError::Timeout) => {
                window.tick(Instant::now())?;
                None
            }
            Err(RecvTimeoutError::Disconnected) => Some(Ending::Detached),
        };
        if let Some(ending) = ending {
            return Ok(ending);
        }
    }
}

fn spawn_writer(mut writer: Box<dyn Write + Send>, target: &Target) -> Sender<ClientMessage> {
    let (tx, rx) = mpsc::channel();
    let far = target.reconnects();
    thread::spawn(move || {
        let _ = if far {
            mouse::batched(&rx, |batch| protocol::send_all(&mut writer, batch))
        } else {
            rx.iter().try_for_each(|message| protocol::send(&mut writer, &message))
        };
    });
    tx
}

fn spawn_reader(generation: u64, mut reader: Box<dyn Source>, tx: Sender<Incoming>) {
    thread::spawn(move || {
        loop {
            let received = match protocol::recv::<ServerMessage>(&mut reader) {
                Ok(Some(msg)) => Received::Message(msg),
                Err(e) if e.kind() == io::ErrorKind::InvalidData => Received::Invalid,
                Ok(None) | Err(_) => Received::Ended,
            };
            let last = !matches!(received, Received::Message(_));
            if tx.send(Incoming::Server(generation, received)).is_err() || last {
                return;
            }
        }
    });
}

struct InputEnd(Sender<Incoming>);

impl Drop for InputEnd {
    fn drop(&mut self) {
        let _ = self.0.send(Incoming::InputEnded);
    }
}

struct Threads {
    stop: Arc<AtomicBool>,
    stopped: Receiver<()>,
    signals: Handle,
}

impl Threads {
    fn spawn(tx: Sender<Incoming>, probe_timed_out: bool) -> Result<Self> {
        let handle = watch_signals(tx.clone()).map_err(Error::Signals)?;
        let stop = Arc::new(AtomicBool::new(false));
        let (done, stopped) = mpsc::channel();
        let asked = Arc::clone(&stop);
        thread::Builder::new().name("input".into()).spawn(move || {
            let _done = done;
            read_input(&tx, &asked, probe_timed_out);
        })?;
        Ok(Self { stop, stopped, signals: handle })
    }
}

fn read_input(tx: &Sender<Incoming>, stop: &AtomicBool, probe_timed_out: bool) {
    let _ended = InputEnd(tx.clone());
    let input = stdin();
    input::run(
        stop,
        probe_timed_out,
        input::Source { poll: |wait| input::readable(&input, wait), read: |bytes| read(&input, bytes) },
        |input| {
            tx.send(match input {
                input::Input::Event(event) => Incoming::Input(event),
                input::Input::Activated(token) => Incoming::Activated(token),
                input::Input::Shown => Incoming::Shown,
            })
            .is_ok()
        },
        thread::sleep,
    );
}

impl Drop for Threads {
    fn drop(&mut self) {
        self.signals.close();
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.stopped.recv_timeout(INPUT_POLL * 3);
    }
}
const INCOMPATIBLE: &str = "the running cornercase server is incompatible with this build. \
    Run `cornercase kill-server` (it closes all its terminals) and start cornercase again";
const SECOND: Duration = Duration::from_secs(1);

#[cfg(unix)]
mod imp {
    use std::io::{self, Stdin};
    use std::sync::mpsc::Sender;
    use std::thread;

    use crossterm::event::Event;
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGWINCH};
    use signal_hook::iterator::Signals;

    use super::Incoming;

    pub(super) use signal_hook::iterator::Handle;

    pub(super) fn watch_signals(tx: Sender<Incoming>) -> io::Result<Handle> {
        let mut signals = Signals::new([SIGTERM, SIGHUP, SIGINT, SIGWINCH])?;
        let handle = signals.handle();
        thread::spawn(move || forward_signals(&mut signals, &tx));
        Ok(handle)
    }

    fn signal_incoming(signal: i32) -> Option<Incoming> {
        if signal != SIGWINCH {
            return Some(Incoming::Signal);
        }
        let (cols, rows) = crossterm::terminal::size().ok()?;
        Some(Incoming::Input(Event::Resize(cols, rows)))
    }

    fn forward_signals(signals: &mut Signals, tx: &Sender<Incoming>) {
        for signal in signals.forever() {
            let Some(incoming) = signal_incoming(signal) else { continue };
            if tx.send(incoming).is_err() || signal != SIGWINCH {
                break;
            }
        }
    }

    pub(super) fn read(input: &Stdin, bytes: &mut [u8]) -> io::Result<usize> {
        rustix::io::read(input, bytes).map_err(Into::into)
    }
}

#[cfg(windows)]
mod imp {
    use std::io::{self, Stdin};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::thread;

    use crossterm::event::Event;
    use windows_sys::Win32::System::Console::{
        CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    };

    use super::{INPUT_POLL, Incoming};
    use crate::os::console;

    pub(super) struct Handle(Sender<()>);

    impl Handle {
        pub(super) fn close(&self) {
            console::off_ctrl();
            let _ = self.0.send(());
        }
    }

    pub(super) fn watch_signals(tx: Sender<Incoming>) -> io::Result<Handle> {
        let (stop, stopped) = mpsc::channel();
        let ending = tx.clone();
        thread::Builder::new().name("console size".into()).spawn(move || watch_size(&tx, &stopped))?;
        console::on_ctrl(move |event| ctrl_incoming(event).is_some_and(|incoming| ending.send(incoming).is_ok()))?;
        Ok(Handle(stop))
    }

    pub(super) fn ctrl_incoming(event: u32) -> Option<Incoming> {
        matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT)
            .then_some(Incoming::Signal)
    }

    #[derive(Debug, Default)]
    pub(super) struct Size(pub(super) Option<(u16, u16)>);

    impl Size {
        pub(super) fn changed(&mut self, now: Option<(u16, u16)>) -> Option<Event> {
            let (cols, rows) = now?;
            (self.0.replace((cols, rows)) != Some((cols, rows))).then_some(Event::Resize(cols, rows))
        }
    }

    fn watch_size(tx: &Sender<Incoming>, stopped: &Receiver<()>) {
        let mut size = Size(crossterm::terminal::size().ok());
        while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(INPUT_POLL) {
            if let Some(resized) = size.changed(crossterm::terminal::size().ok())
                && tx.send(Incoming::Input(resized)).is_err()
            {
                return;
            }
        }
    }

    pub(super) fn read(_input: &Stdin, bytes: &mut [u8]) -> io::Result<usize> {
        console::read_input(bytes)
    }
}

#[cfg(test)]
mod tests;
