use std::io::{self, IsTerminal, Write, stdin, stdout};
use std::net::Shutdown;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use super::args::UpdateArgs;
use crate::client::{
    Found, RESTART, answer, answered, confirm, find, input_ended, kill_server, report_now, request, restart_server,
    running_now, wait_for_exit, watched,
};
use crate::error::{Error, Result};
use crate::os::console::{self, AsFd, BorrowedFd};
use crate::os::fs::canonicalize;
use crate::os::socket::UnixStream;
use crate::protocol::{self, ServerMessage};
use crate::update::{self, Install, Outcome};
use crate::version::CURRENT;
use crate::{control, update::restart};

const RESTART_WHEN_IDLE: &str = "Restart it once no agent is working? [y/N] ";
const WAITING: &str = "the server restarts once no agent is working; Ctrl+C cancels the restart";
const RESTARTED: &str = "restarted the cornercase server; your session comes back the next time cornercase starts";
const TOO_OLD_TO_WAIT: &str = "the running cornercase server is too old to wait for its agents; run \
    `cornercase restart` once none is working";
const STOPPED_INSTEAD: &str = "the cornercase server was stopped before every agent was idle, so it did not restart";
const KILL_INSIDE: &str = "This terminal runs inside the server you are about to stop, so it closes too.";
const KILL_ASK: &str = "Stop it now? [y/N] ";
const KILL_REFUSED: &str = "this terminal runs inside the cornercase server, so kill-server would stop the server it runs \
    in; pass --yes to stop it anyway, or set CORNERCASE_SOCKET to the socket of the server you mean";
const INSIDE: &str = "This terminal is one of them, so it closes too.";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum When {
    Now,
    Idle { timeout: Option<f64> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
enum Ended {
    Updated { from: &'static str, version: String, path: String },
    UpToDate { version: &'static str },
    Manual { version: &'static str, latest: String, command: &'static str },
    Available { version: &'static str, latest: String, path: String },
}

fn releases() -> Result<String> {
    let url = std::env::var(update::LATEST_ENV).ok();
    if cfg!(debug_assertions) && url.is_none() {
        return Err(Error::DevelopmentBuild);
    }
    Ok(url.unwrap_or_else(|| update::DEFAULT_LATEST.into()))
}

fn checking(url: &str, exe: &Path, target: Option<&str>) -> Result<Ended> {
    let Some(release) = update::check(url, CURRENT)? else {
        return Ok(Ended::UpToDate { version: CURRENT });
    };
    Ok(match update::install(exe, target) {
        Install::Replace(path) => {
            Ended::Available { version: CURRENT, latest: release.version, path: path.to_string_lossy().into_owned() }
        }
        Install::Command(command) => Ended::Manual { version: CURRENT, latest: release.version, command },
    })
}

fn installing(url: &str, exe: &Path, target: Option<&str>) -> Result<Ended> {
    Ok(match update::install_latest(url, CURRENT, &update::install(exe, target), target)? {
        Outcome::UpToDate => Ended::UpToDate { version: CURRENT },
        Outcome::Updated(version) => {
            Ended::Updated { from: CURRENT, version, path: exe.to_string_lossy().into_owned() }
        }
        Outcome::Manual(latest, command) => Ended::Manual { version: CURRENT, latest, command },
    })
}

fn say(ended: &Ended) {
    match ended {
        Ended::UpToDate { .. } => println!("cornercase {CURRENT} is up to date"),
        Ended::Updated { version, .. } => println!("updated cornercase {CURRENT} → {version}"),
        Ended::Available { latest, .. } => announce(latest, "cornercase update"),
        Ended::Manual { latest, command, .. } => announce(latest, command),
    }
}

fn json_line(ended: &Ended) -> Result<String> {
    Ok(serde_json::to_string(ended).map_err(|e| Error::Control(e.to_string()))? + "\n")
}

fn status(ended: &Ended, check: bool) -> Result<bool> {
    if matches!(ended, Ended::Manual { .. }) && !check { Err(Error::UpdateByHand) } else { Ok(true) }
}

pub(super) fn update(args: &UpdateArgs) -> Result<bool> {
    let url = releases()?;
    let exe = canonicalize(std::env::current_exe()?)?;
    let target = update::target();
    let ended = if args.check { checking(&url, &exe, target)? } else { installing(&url, &exe, target)? };
    if args.json {
        super::print_json_text(&json_line(&ended)?)?;
    } else {
        say(&ended);
        if matches!(ended, Ended::Updated { .. }) {
            offer_restart(args.yes, args.when.when())?;
        }
    }
    status(&ended, args.check)
}

fn announce(version: &str, command: &str) {
    println!("cornercase {version} is out (you have {CURRENT}). Update it with:\n{command}");
}

fn offer_restart(yes: bool, when: When) -> Result<()> {
    if server_running()?
        && !restart_if_confirmed(Some(&format!("The running cornercase server still runs {CURRENT}.")), yes, when)?
    {
        println!(
            "the server keeps running {CURRENT}; run `cornercase kill-server` and start cornercase to use the new one"
        );
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Kill {
    Go,
    Ask,
    Refuse,
}

fn decide(inside: bool, yes: bool, terminal: bool) -> Kill {
    match (inside && !yes, terminal) {
        (false, _) => Kill::Go,
        (true, true) => Kill::Ask,
        (true, false) => Kill::Refuse,
    }
}

pub(super) fn kill(yes: bool) -> Result<bool> {
    let report = report_now();
    let running = report.as_ref().map(restart::from_report);
    let inside = report.is_some_and(|report| report.caller.is_some());
    match decide(inside, yes, stdin().is_terminal()) {
        Kill::Refuse => {
            eprintln!("error: {KILL_REFUSED}");
            return Ok(false);
        }
        Kill::Ask if !confirm(&format!("{KILL_INSIDE}\n{}\n{KILL_ASK}", restart::stopping(running.as_deref()))) => {
            println!("the server keeps running");
            return Ok(true);
        }
        Kill::Ask | Kill::Go => {}
    }
    if !kill_server()? {
        eprintln!("no cornercase server is running");
    } else if let Some(line) = running.as_deref().and_then(restart::stopped) {
        println!("{line}");
    }
    Ok(true)
}

pub(super) fn restart(yes: bool, when: When) -> Result<()> {
    if !server_running()? {
        eprintln!("no cornercase server is running");
    } else if !restart_if_confirmed(None, yes, when)? {
        let hint = if stdin().is_terminal() { "" } else { "; pass --yes to restart it without asking" };
        println!("the server keeps running{hint}");
    }
    Ok(())
}

fn server_running() -> Result<bool> {
    Ok(find()?.is_some())
}

fn restart_if_confirmed(intro: Option<&str>, yes: bool, when: When) -> Result<bool> {
    let inside = std::env::var_os(protocol::NESTED_ENV).is_some();
    let lead: Vec<&str> = [intro, inside.then_some(INSIDE)].into_iter().flatten().collect();
    let running = if yes || stdin().is_terminal() { running_now() } else { None };
    let stops = restart::confirmation(running.as_deref());
    let ask = if when == When::Now { RESTART } else { RESTART_WHEN_IDLE };
    let question =
        if lead.is_empty() { format!("{stops}\n{ask}") } else { format!("{}\n{stops}\n{ask}", lead.join(" ")) };
    let confirmed = yes || (stdin().is_terminal() && confirm(&question));
    if !confirmed {
        return Ok(false);
    }
    if yes {
        println!("{stops}");
    }
    if let When::Idle { timeout } = when {
        restart_when_idle(timeout, inside)?;
        return Ok(true);
    }
    if inside {
        println!("restarting the cornercase server");
    }
    if restart_server()? {
        println!("{RESTARTED}");
        if let Some(line) = running.as_deref().and_then(restart::stopped) {
            println!("{line}");
        }
    }
    Ok(true)
}

fn tied_input() -> Option<BorrowedFd<'static>> {
    std::env::var_os(protocol::TIED_ENV).and_then(|_| watched(console::stdin()))
}

#[derive(Debug)]
enum Waited {
    Restarted(Option<Box<control::Report>>),
    InputEnded,
}

fn restart_when_idle(timeout: Option<f64>, inside: bool) -> Result<()> {
    let mut input = tied_input();
    if input_ended(None, &mut input, Some(Duration::ZERO)) {
        return Ok(());
    }
    let Found { socket, mut stream } = find()?.ok_or(Error::NoServer)?;
    request(&mut stream, control::Command::RestartWhenIdle(control::RestartWhenIdle { timeout }))?;
    println!("{WAITING}");
    let _ = stdout().flush();
    let report = match wait_for_restart(&mut stream, input, inside)? {
        Waited::InputEnded => return Ok(()),
        Waited::Restarted(report) => report.map(|report| *report),
    };
    wait_for_exit(&socket);
    println!("{RESTARTED}");
    if let Some(line) = report.as_ref().map(restart::from_report).as_deref().and_then(restart::stopped) {
        println!("{line}");
    }
    Ok(())
}

fn wait_for_restart(stream: &mut UnixStream, mut input: Option<BorrowedFd<'_>>, inside: bool) -> Result<Waited> {
    let mut report: Option<control::Report> = None;
    loop {
        if report.is_none() && input_ended(Some(stream.as_fd()), &mut input, None) {
            let _ = stream.shutdown(Shutdown::Both);
            return Ok(Waited::InputEnded);
        }
        match protocol::recv::<ServerMessage>(stream) {
            Ok(Some(ServerMessage::Response(text))) => {
                report = Some(answer(answered(&text).map_err(too_old_to_wait)?)?);
                if inside {
                    println!("restarting the cornercase server");
                }
            }
            Ok(Some(ServerMessage::Restart(_))) => return Ok(Waited::Restarted(report.map(Box::new))),
            Ok(Some(ServerMessage::Shutdown)) => return Err(Error::Control(STOPPED_INSTEAD.into())),
            Ok(Some(ServerMessage::Rejected(_))) => return Err(Error::OldServer("restart --when-idle")),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(Error::OldServer("restart --when-idle")),
            Ok(Some(ServerMessage::Frame(_) | ServerMessage::Paced { .. } | ServerMessage::Detached)) => {}
            Ok(Some(message)) => debug_assert!(message.window_only()),
            Ok(None) | Err(_) if report.is_some() => return Ok(Waited::Restarted(report.map(Box::new))),
            Ok(None) | Err(_) => return Err(Error::ServerGone),
        }
    }
}

fn too_old_to_wait(error: Error) -> Error {
    match error {
        Error::Control(message) if message.contains("has no `restart-when-idle` command") => {
            Error::Control(TOO_OLD_TO_WAIT.into())
        }
        other => other,
    }
}

#[cfg(test)]
mod tests;
