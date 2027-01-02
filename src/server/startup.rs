use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use ratatui::layout::Rect;

use super::{Graphics, OTHER_BUILD, Pace, Server};
use crate::app::App;
use crate::control::{
    self,
    start_server::{SizeFrom, Started},
};
use crate::error::Result;
use crate::host::pointer;
use crate::host::theme::HostTheme;
use crate::log;
use crate::machines::list::{self, Here};
use crate::os::open_files::{self, Raised, describe};
use crate::paths;
use crate::persist::{self, Saver};
use crate::protocol::{self, Hello};
use crate::queue;
use crate::state;
use crate::todo;
use crate::version;

pub(super) fn config_file() -> PathBuf {
    if let Err(error) = list::migrate(&Here::this_computer()) {
        log::warning!("machines", "machines.json could not be moved into config.json", error = error);
    }
    paths::config()
}

pub(super) struct Opened {
    restored: bool,
    complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Startup {
    Waiting,
    Headless,
    Windowed,
}

fn log_attached(id: u64, hello: &Hello) {
    log::info!(
        "server",
        "client attached",
        client = id,
        cols = hello.cols,
        rows = hello.rows,
        terminal = hello.terminal.as_deref().unwrap_or("unknown"),
        notify = hello.notify.id(),
        pointer = hello.pointer.map_or("none", pointer::Terminal::id),
        background = if hello.theme.background.is_some() { "known" } else { "unknown" },
        truecolor = hello.theme.truecolor,
        images = hello.graphics.images(),
        icons = hello.graphics.nerd_font,
        cell = hello.graphics.cell_size(),
        tmux = hello.graphics.tmux.id(),
        missing = hello.graphics.why_not(),
        id_hi = hello.graphics.id_hi,
        answers = hello.answers,
        trip = hello.trip.map_or_else(|| "unknown".into(), |trip| format!("{}ms", trip.as_millis())),
        margins = hello.margins,
        probe = hello.probe,
        openers = if hello.openers.is_empty() {
            "none".into()
        } else {
            hello.openers.iter().map(|opener| opener.id()).collect::<Vec<_>>().join(",")
        },
        machines = hello.machines.as_ref().map_or_else(|| "none".into(), |m| m.known.len().to_string()),
    );
}

impl Server {
    pub(super) fn started(&self) -> bool {
        self.startup != Startup::Waiting
    }

    pub(super) fn hello(&mut self, id: u64, hello: Hello) {
        if hello.version != protocol::VERSION || hello.build != self.build {
            log::warning!("server", "client from another build", client = id, build = hello.build);
            self.reject(id, OTHER_BUILD);
            return;
        }
        log_attached(id, &hello);
        let Some(client) = self.client_mut(id) else { return };
        client.size = Some((hello.cols, hello.rows));
        client.notify = hello.notify;
        client.browser = hello.terminal.as_deref() == Some(protocol::BROWSER);
        client.zone = hello.zone;
        client.openers = if client.browser { Vec::new() } else { hello.openers };
        client.machines = if client.browser { None } else { hello.machines };
        client.pointer = hello.pointer;
        client.margins = hello.margins;
        client.pace = Pace::new(hello.answers, hello.trip);
        let background = hello.theme.background.map(|c| (c.r, c.g, c.b));
        client.graphics = Graphics::new(id, hello.graphics, background);
        client.graphics.truecolor = hello.theme.truecolor;
        self.touch(id);
        self.show_machines(id);
        self.fit(Some(id));
        self.app.window_attached();
        self.first_window(id, hello.theme);
    }

    fn first_window(&mut self, id: u64, theme: HostTheme) {
        if !self.started() {
            self.startup = Startup::Windowed;
            self.app.set_theme(theme);
            if let Err(e) = self.open_first_terminals() {
                log::error!("server", "could not open a first terminal", error = e);
            }
            self.app.start_plugins();
        } else if self.startup == Startup::Headless {
            self.startup = Startup::Windowed;
            if self.app.retheme(theme) {
                log::info!("server", "first window gives its colours to the open terminals", client = id);
            } else {
                log::info!("server", "first window keeps the colours a client gave the terminals", client = id);
            }
        }
    }

    pub(super) fn start_server(&mut self, client: u64, (cols, rows): (u16, u16)) {
        let already = self.started();
        if self.area.is_none() {
            self.area = Some(Rect::new(0, 0, cols, rows));
            self.size_from = SizeFrom::StartServer;
            log::info!("server", "size", cols = cols, rows = rows, from = "start-server");
        }
        let area = self.area.unwrap_or_default();
        let mut opened = Opened { restored: false, complete: true };
        if !already {
            self.startup = Startup::Headless;
            self.app.set_queue_area(area);
            let first = self.open_first_terminals();
            self.app.start_plugins();
            match first {
                Ok(done) => opened = done,
                Err(e) => {
                    log::error!("server", "could not open a first terminal", error = e);
                    self.app.answer_start(client, Err(format!("could not open a first terminal: {e}")));
                    return;
                }
            }
        }
        let started = Started {
            already,
            restored: opened.restored,
            complete: opened.complete,
            cols: area.width,
            rows: area.height,
            size: self.size_from,
            boot: control::server_token().to_string(),
            version: version::CURRENT.to_string(),
            theme: Some(self.app.theme_info()),
        };
        self.app.answer_start(client, Ok(&started));
    }

    pub(super) fn open_first_terminals(&mut self) -> Result<Opened> {
        let area = self.area.unwrap_or_default();
        let saved = state::load(&self.session);
        let restored = saved.is_some();
        let complete = saved.as_ref().is_none_or(|saved| self.app.restore(saved, area));
        match &saved {
            Some(saved) => log::info!(
                "server",
                "session restored",
                projects = saved.projects.len(),
                complete = complete,
                path = self.session.display()
            ),
            None => log::info!("server", "no session to restore", path = self.session.display()),
        }
        if !complete {
            match persist::back_up(&self.session) {
                Ok(backup) => log::warning!("server", "the session came back incomplete", copy = backup.display()),
                Err(e) => log::error!("server", "failed to keep a copy of the session", error = e),
            }
        }
        self.saver = Saver::new(self.session.clone(), saved);
        if self.app.is_empty() || !(complete || self.app.has_terms()) {
            self.app.open_here(area)?;
        }
        Ok(Opened { restored, complete })
    }

    pub(super) fn fit(&mut self, resized: Option<u64>) {
        let latest = self.clients.iter().filter(|c| c.size.is_some()).max_by_key(|c| c.used).and_then(|c| c.size);
        let Some((cols, rows)) = latest else { return };
        let area = Rect::new(0, 0, cols, rows);
        let area_changed = self.area != Some(area);
        if area_changed {
            log::info!("server", "size", cols = cols, rows = rows);
        }
        self.area = Some(area);
        self.size_from = SizeFrom::Window;
        for client in self.clients.iter_mut().filter(|c| area_changed || Some(c.id) == resized) {
            client.reset_screen(area);
        }
    }
}

pub(super) fn prepare_app(app: &mut App, path: &Path, session: &Path) -> Saver<todo::Saved> {
    if let Some(tree) = paths::dev_source() {
        name_the_source(session, tree);
        app.set_pane_socket(path);
    }
    app.set_issue_cache(paths::issue_cache(session));
    app.set_bots_dir(&paths::bots(session));
    app.set_bots_bin(&paths::bin(session));
    app.set_recap_places(&paths::journal(session), &paths::recap(session));
    app.set_plugin_places(crate::plugins::Places::new(&paths::config(), session));
    let todos = todo::load(&paths::todos(session));
    let todo_saver = Saver::new(paths::todos(session), Some(todos.saved()));
    app.set_todos(todos);
    app.set_queue(queue::load(&paths::queue(session), crate::time::now()));
    app.set_queue_path(paths::queue(session));
    app.set_setup_dir(path.parent().unwrap_or(Path::new(".")));
    app.set_runs_dir(&paths::runs(session));
    app.set_pasted_dir(&paths::pasted(session));
    app.set_accounts_dir(&paths::accounts_of(session));
    let first_run = crate::tour::first_run(session, &paths::stats(session), &crate::star::load(&paths::star(session)));
    let stats = crate::agents::stats::load(&paths::stats(session), SystemTime::now());
    log::info!(
        "stats",
        "loaded",
        since = stats.view(SystemTime::now()).since,
        hours = stats.saved(SystemTime::now()).hours.len()
    );
    app.set_stats(stats);
    app.set_star(paths::star(session));
    app.set_heavy_learned(paths::heavy(session));
    app.set_tour(paths::tour(session), first_run);
    todo_saver
}

pub(super) fn name_the_source(session: &Path, tree: &str) {
    let path = paths::source(session);
    let written =
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, format!("{tree}\n")));
    if let Err(error) = written {
        log::warning!("server", "cannot name the source tree", path = path.display(), error = error);
    }
}

#[cfg(test)]
mod tests;

const REFUSED_PAUSE: Duration = Duration::from_millis(50);
const REFUSED_EVERY: Duration = Duration::from_secs(60);

pub(super) fn raise_open_files() {
    match open_files::raise() {
        Ok(Some(Raised { was, now })) => log::info!("server", "open files", limit = describe(now), was = describe(was)),
        Ok(None) => {}
        Err(error) => log::warning!("server", "could not raise the open files limit", error = error),
    }
}

pub(super) fn refused(error: &io::Error, said: Option<Instant>) -> Option<Instant> {
    let now = Instant::now();
    let due = said.is_none_or(|said| now.duration_since(said) >= REFUSED_EVERY);
    thread::sleep(REFUSED_PAUSE);
    if !(open_files::exhausted(error) && due) {
        return said;
    }
    log::error!("server", "out of open files: new connections are refused until some close", error = error);
    Some(now)
}
