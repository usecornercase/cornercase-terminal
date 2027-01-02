use std::fmt;
use std::io::{self, BufRead, IsTerminal, Read, Write, stdin, stdout};
use std::net::Shutdown;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command};
use std::sync::Once;
use std::sync::atomic::Ordering;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossterm::Command as _;
use crossterm::event::{
    DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste, EnableFocusChange,
    EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::{DefaultTerminal, TerminalOptions, Viewport};

use self::probe::{probe_host, settle};
use self::window::{Asked, attach};
use crate::error::{Error, Result};
use crate::graphics::Support;
use crate::graphics::detect::Facts;
use crate::host::theme::HostTheme;
use crate::os::console::{self, AsFd, BorrowedFd};
use crate::os::process::CommandExt;
use crate::os::socket::UnixStream;
use crate::remote::inflated::Inflated;
use crate::remote::{Remote, Stderr, Use};
use crate::{host::pointer, paths, process, protocol, update::restart};

pub(crate) mod input;
mod probe;
mod requests;
mod server_process;
mod window;

pub(crate) use requests::own_connection;
#[cfg(test)]
pub(crate) use requests::share_socket;
pub(crate) use requests::use_stats_cached;
pub(crate) use requests::{
    HeavyLink, check_boot, follow_held, heavy_link, tell_held, use_boot, use_cli_tls, use_flow_when_free, use_heavy,
    use_heavy_learned, use_issue_list_all_projects, use_issue_search, use_machine_auto, use_machine_boot,
    use_machine_room, use_mark_seen, use_paste_then_send, use_paste_undo, use_pending_question, use_queue_when_free,
    use_read_messages, use_section_folds, use_start_folded, use_start_issue_prompt, use_view_no_claim,
};
pub(crate) use requests::{
    StreamEnd, answer, ask, ask_starting, close_unused_link, connect, follow, follow_all, follow_to_end, report_now,
    running_now,
};
pub(crate) use requests::{
    answered, offers_flow_run_merged, request, use_account_login, use_account_login_tab, use_account_restart,
    use_account_switch, use_accounts, use_agent_folds, use_agent_sleep, use_bot_about, use_bot_about_read,
    use_bot_asks, use_bot_chat_apps, use_bot_follow, use_bot_look, use_bot_memory, use_bot_routines, use_bot_secrets,
    use_bot_setup, use_bots, use_build_folders, use_close_agent_bound, use_close_agent_keep, use_close_agent_tabs,
    use_close_unlock, use_flow_account, use_flow_close_when_merged, use_flow_free_builds, use_flow_issue_prompt,
    use_flow_personas, use_flow_run_view, use_flow_sync, use_focus_bot, use_focus_reveal, use_fresh_branches,
    use_host_events, use_issue_names, use_issues, use_machine_hide, use_machine_shown, use_machine_start,
    use_machine_usage, use_mode_default, use_notices, use_open_into, use_persona_catalogue, use_placed_start,
    use_plugin_run_view, use_popup_terminal, use_queue_results, use_queue_routines, use_queue_undo, use_recap,
    use_search_settings, use_settings_search, use_surface_patches, use_todo_panel, use_tunnel_hold, use_tunnel_machine,
    use_tunnel_orders, use_tunnel_reverse, use_view, use_view_bot,
};
pub(crate) use requests::{hinted, input_ended, reader_gone_within, use_remote, used_remote, watched};
pub(crate) use requests::{line_done, share, unshare};
pub(crate) use server_process::{Found, find, find_or_start, running, wait_for_exit};
pub(crate) use server_process::{kill_server, restart_server};

const OTHER_BUILD: &str = "The running cornercase server comes from another build; cornercase was probably updated.";
pub(crate) const RESTART: &str = "Restart it now? [y/N] ";
const UPDATE_THERE: &str = "Run it there now? [y/N] ";
const INPUT_POLL: Duration = Duration::from_millis(100);

pub(crate) fn run() -> Result<()> {
    if std::env::var_os(protocol::NESTED_ENV).is_some() {
        return Err(Error::Nested);
    }
    match open(&Target::Local, std::env::var_os(protocol::RESTARTED_ENV).is_some()) {
        result
            if from_another_build(&result)
                && stdin().is_terminal()
                && confirm(&format!(
                    "{OTHER_BUILD}\n{}\n{RESTART}",
                    restart::confirmation(running_now().as_deref())
                )) =>
        {
            kill_server()?;
            open(&Target::Local, false)
        }
        result => result,
    }
}

fn from_another_build(result: &Result<()>) -> bool {
    matches!(result, Err(Error::Rejected(why)) if why != crate::bots::WINDOW_REFUSED)
}

pub(crate) fn remote(remote: &Remote) -> Result<()> {
    let target = Target::Remote(remote.clone());
    let host = remote.host();
    let asks = stdin().is_terminal();
    match open(&target, false) {
        result
            if from_another_build(&result)
                && asks
                && confirm(&format!(
                    "The cornercase server on {host} comes from another build; cornercase was probably updated there.\n{}\n{RESTART}",
                    restart::confirmation(None)
                )) =>
        {
            remote.kill_server()?;
            open(&target, false)
        }
        result if from_another_build(&result) => Err(Error::Rejected(format!(
            "the cornercase server on `{host}` comes from another build. \
             Run `cornercase kill-server` there (it closes all its terminals) and attach again"
        ))),
        Err(e @ (Error::RemoteOlder { .. } | Error::RemoteTooOld(_)))
            if asks && confirm(&format!("{e}.\n{UPDATE_THERE}")) =>
        {
            remote.update()?;
            open(&target, false)
        }
        result => result,
    }
}

pub(crate) fn confirm(question: &str) -> bool {
    print!("{question}");
    let _ = stdout().flush();
    answered_yes()
}

pub(crate) fn confirm_on_stderr(question: &str) -> bool {
    eprint!("{question}");
    let _ = io::stderr().flush();
    answered_yes()
}

fn answered_yes() -> bool {
    let mut answer = String::new();
    stdin().lock().read_line(&mut answer).is_ok() && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

#[derive(Debug)]
enum Ending {
    Detached,
    Restart,
    GaveUp(String),
}

#[derive(Debug, Clone)]
enum Target {
    Local,
    Remote(Remote),
}

impl Target {
    fn connect(&self, again: bool) -> Result<Link> {
        match self {
            Self::Local => {
                let found = find_or_start()?;
                Link::socket(found.stream)
            }
            Self::Remote(remote) => Link::remote(remote, Use::Window { again }),
        }
    }

    fn reconnects(&self) -> bool {
        matches!(self, Self::Remote(_))
    }

    fn host(&self) -> &str {
        self.machine().unwrap_or_default()
    }

    fn machine(&self) -> Option<&str> {
        match self {
            Self::Local => None,
            Self::Remote(remote) => Some(remote.host()),
        }
    }
}

pub(crate) trait Source: Read + Send {
    fn fd(&self) -> BorrowedFd<'_>;

    fn buffered(&self) -> bool {
        false
    }

    fn close(&self) {}
}

impl Source for UnixStream {
    fn fd(&self) -> BorrowedFd<'_> {
        self.as_fd()
    }

    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

impl Source for Inflated<ChildStdout> {
    fn fd(&self) -> BorrowedFd<'_> {
        self.get_ref().as_fd()
    }

    fn buffered(&self) -> bool {
        Self::buffered(self)
    }
}

impl<S: Source + ?Sized> Source for &mut S {
    fn fd(&self) -> BorrowedFd<'_> {
        (**self).fd()
    }

    fn buffered(&self) -> bool {
        (**self).buffered()
    }

    fn close(&self) {
        (**self).close();
    }
}

impl Source for Box<dyn Source> {
    fn fd(&self) -> BorrowedFd<'_> {
        (**self).fd()
    }

    fn buffered(&self) -> bool {
        (**self).buffered()
    }

    fn close(&self) {
        (**self).close();
    }
}

pub(crate) struct Link {
    reader: Box<dyn Source>,
    writer: Box<dyn Write + Send>,
    guard: Guard,
}

#[derive(Default)]
struct Guard {
    child: Option<Child>,
    stderr: Option<Stderr>,
    collector: Option<JoinHandle<()>>,
    remote: Option<Remote>,
    socket: Option<UnixStream>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            process::stop(child);
        }
        if let Some(socket) = self.socket.take() {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

impl Link {
    fn socket(stream: UnixStream) -> Result<Self> {
        let guard =
            Guard { child: None, stderr: None, collector: None, remote: None, socket: Some(stream.try_clone()?) };
        Ok(Self { reader: Box::new(stream.try_clone()?), writer: Box::new(stream), guard })
    }

    fn remote(remote: &Remote, usage: Use) -> Result<Self> {
        let piped = remote.connect(usage)?;
        Ok(Self {
            reader: Box::new(piped.reader),
            writer: Box::new(piped.writer),
            guard: Guard {
                child: Some(piped.child),
                stderr: Some(piped.stderr),
                collector: piped.collector,
                remote: Some(remote.clone()),
                socket: None,
            },
        })
    }
}

fn open(target: &Target, restarted: bool) -> Result<()> {
    let link = target.connect(false).inspect_err(|_| {
        if restarted {
            release_screen();
        }
    })?;
    let exe = std::env::current_exe();

    let mut terminal = screen(restarted)?;
    let host = probe_host();
    let mut forget = host.graphics.forget();
    forget.extend(host.pointer.map(pointer::Terminal::reset).unwrap_or_default());
    write_ansi(input_modes_on);
    install_panic_hook(forget.clone());
    let mut asked = Asked::new(host.facts.replies.status);
    let result = attach(link, target, &mut terminal, host, &mut asked);
    write_out(&forget);
    restore_input_modes();
    if asked.answers() {
        settle();
    }
    if !matches!(result, Ok(Ending::Restart)) {
        ratatui::restore();
        console::restore_modes();
    }
    match result? {
        Ending::Restart => come_back(exe),
        Ending::Detached => Ok(()),
        Ending::GaveUp(host) => {
            println!("stopped reconnecting to {host}; its shells keep running there");
            Ok(())
        }
    }
}

fn screen(restarted: bool) -> Result<DefaultTerminal> {
    console::keep_modes();
    if let Err(error) = console::enter_raw() {
        console::restore_modes();
        return Err(Error::Console(error));
    }
    restore_console_on_panic();
    Ok(if restarted {
        ratatui::init_with_options(TerminalOptions { viewport: Viewport::Fullscreen })
    } else {
        ratatui::init()
    })
}

fn restore_console_on_panic() {
    static HOOKED: Once = Once::new();
    HOOKED.call_once(|| {
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            console::restore_modes();
            prev_hook(info);
        }));
    });
}

fn come_back(exe: io::Result<PathBuf>) -> Result<()> {
    let _ = crossterm::terminal::disable_raw_mode();
    console::restore_modes();
    wait_for_exit(&paths::socket());
    let error = match exe {
        Ok(exe) => Command::new(exe).env(protocol::RESTARTED_ENV, "1").env_remove(protocol::REMOTE_ENV).exec(),
        Err(e) => e,
    };
    release_screen();
    Err(error.into())
}

fn install_panic_hook(forget: Vec<u8>) {
    let main = thread::current().id();
    let failures = std::sync::atomic::AtomicU64::new(0);
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if thread::current().id() == main {
            write_out(&forget);
            restore_input_modes();
            prev_hook(info);
        } else if (failures.fetch_add(1, Ordering::Relaxed) + 1).is_power_of_two() {
            input::report(&format!("{info}"));
        }
    }));
}

fn write_out(bytes: &[u8]) {
    if !bytes.is_empty() {
        let mut out = stdout();
        let _ = out.write_all(bytes).and_then(|()| out.flush());
    }
}

fn write_ansi(commands: impl FnOnce(&mut String) -> fmt::Result) {
    let mut ansi = String::new();
    if commands(&mut ansi).is_ok() {
        write_out(ansi.as_bytes());
    }
}

fn input_modes_on(out: &mut String) -> fmt::Result {
    EnableBracketedPaste.write_ansi(out)?;
    EnableMouseCapture.write_ansi(out)?;
    EnableFocusChange.write_ansi(out)?;
    PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES).write_ansi(out)
}

fn input_modes_off(out: &mut String) -> fmt::Result {
    DisableBracketedPaste.write_ansi(out)?;
    DisableMouseCapture.write_ansi(out)?;
    DisableFocusChange.write_ansi(out)
}

fn all_input_modes_off(out: &mut String) -> fmt::Result {
    PopKeyboardEnhancementFlags.write_ansi(out)?;
    input_modes_off(out)
}

fn restore_input_modes() {
    write_ansi(all_input_modes_off);
}

fn release_screen() {
    let _ = console::enter_raw();
    write_ansi(input_modes_off);
    ratatui::restore();
    console::restore_modes();
}

struct Host {
    theme: HostTheme,
    facts: Facts,
    graphics: Support,
    probe: String,
    trip: Option<Duration>,
    tty: Option<String>,
    probe_timed_out: bool,
    pointer: Option<pointer::Terminal>,
}

#[cfg(test)]
mod tests;
