use std::ffi::OsString;
use std::io::{self, Write as _};
use std::process::Command as Process;
use std::time::Instant;

use serde_json::Value;

use super::args::{HeavyAction, HeavyArgs};
use crate::client::{self, Link};
use crate::control::Command;
use crate::control::heavy::{HeavyRequest, HeavyTake, HeavyTurn, TurnInfo, TurnLine, TurnList};
use crate::error::{Error, Result};
use crate::heavy::{self, lasted};
use crate::os::process::{Ended, end_as, run_through};
use crate::process::{command_line, program};
use crate::text;

const COMMAND_WIDTH: usize = 40;
const NAME: &str = "heavy";
const SAID: &str = "cornercase: ";
const NO_SERVER: &str = "no cornercase server is running; running it without a turn";
const OLDER: &str =
    "the running cornercase server gives no turns (update cornercase and restart it); running it without a turn";
const STOPPED: &str = "the cornercase server stopped; running it without a turn";
const NOTHING: &str = "no heavy command is running or waiting";
const BAD_MEMORY: &str = "--memory takes an amount such as 3GB or 512MB";
const NOT_FOUND: u8 = 127;
const NOT_RUN: u8 = 126;

struct Turn {
    _connection: Link,
    line: TurnLine,
}

pub(super) fn run(args: HeavyArgs) -> Result<bool> {
    match args.action {
        Some(HeavyAction::Start { turn, print }) => start(turn, print.json),
        None if args.command.is_empty() => list(args.json),
        None => run_in_turn(&args.command, args.memory.as_deref()),
    }
}

fn list(json: bool) -> Result<bool> {
    client::use_heavy()?;
    let answer = client::ask(NAME, Command::Heavy(HeavyRequest::List))?;
    if json {
        println!("{answer}");
        return Ok(true);
    }
    let list: TurnList = parsed(answer)?;
    println!("{}", list_text(&list));
    Ok(true)
}

fn start(turn: u64, json: bool) -> Result<bool> {
    client::use_heavy()?;
    let answer = client::ask(NAME, Command::Heavy(HeavyRequest::Start(HeavyTurn { turn })))?;
    if json {
        println!("{answer}");
    } else {
        let info: TurnInfo = parsed(answer)?;
        println!("{}", turn_text(&info));
    }
    Ok(true)
}

fn parsed<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T> {
    serde_json::from_value(answer).map_err(|e| Error::Control(e.to_string()))
}

pub(super) fn list_text(list: &TurnList) -> String {
    if list.turns.is_empty() {
        return NOTHING.into();
    }
    list.turns.iter().map(turn_text).collect::<Vec<_>>().join("\n")
}

fn turn_text(info: &TurnInfo) -> String {
    let memory = info.memory.unwrap_or(info.needs);
    let command = command_line(None, &info.command, COMMAND_WIDTH);
    let why = info.waiting.as_ref().map(|why| format!("  {why}")).unwrap_or_default();
    format!("{}  {}  {}  {}  {command}{why}", info.turn, info.state, crate::host::memory::shown(memory), info.place)
}

pub(super) fn event_line(turn: u64, state: &str, command: &[String], waiting: Option<&str>) -> String {
    let command = command_line(None, command, COMMAND_WIDTH);
    match waiting {
        Some(why) => format!("heavy {turn}  {state}  {command}  {why}"),
        None => format!("heavy {turn}  {state}  {command}"),
    }
}

fn run_in_turn(command: &[OsString], memory: Option<&str>) -> Result<bool> {
    let memory = memory.map(|amount| text::parse_size(amount).ok_or_else(|| Error::WrongUsage(BAD_MEMORY.into())));
    let memory = memory.transpose()?;
    let turn = match take(command, memory) {
        Ok(turn) => Some(turn),
        Err(why) => {
            say(&why);
            None
        }
    };
    let ended = run_command(command, turn.as_ref().map(|turn| &turn.line));
    drop(turn);
    match ended? {
        Ended::Code(0) => Ok(true),
        ended => Err(Error::Exited(end_as(ended))),
    }
}

fn say(text: &str) {
    let _ = writeln!(io::stderr(), "{SAID}{text}");
}

fn request(command: &[OsString], memory: Option<u64>) -> HeavyTake {
    HeavyTake {
        command: command.iter().map(|word| word.to_string_lossy().into_owned()).collect(),
        memory,
        pid: i32::try_from(std::process::id()).unwrap_or(i32::MAX),
        folder: std::env::current_dir().ok().map(|folder| folder.display().to_string()),
        inside: std::env::var(heavy::ENV).ok().and_then(|turn| turn.trim().parse().ok()),
    }
}

fn take(command: &[OsString], memory: Option<u64>) -> std::result::Result<Turn, String> {
    let mut connection = match client::heavy_link() {
        Ok(Some(connection)) => connection,
        Ok(None) => return Err(OLDER.into()),
        Err(Error::NoServer) => return Err(NO_SERVER.into()),
        Err(error) => return Err(without_turn(&error)),
    };
    let asked = Instant::now();
    let mut waited = false;
    let mut given = None;
    let take = Command::Heavy(HeavyRequest::Take(request(command, memory)));
    let followed = client::follow_held(&mut connection, NAME, take, |value| {
        let line: TurnLine = parsed(value)?;
        if line.running() {
            given = Some(line);
            return Ok(true);
        }
        if let Some(why) = &line.waiting {
            say(&format!("waiting for room: {why}"));
            waited = true;
        }
        Ok(false)
    });
    let Some(line) = given else { return Err(not_given(followed.err())) };
    if waited {
        say(&format!("starting after {}", lasted(asked.elapsed())));
    }
    Ok(Turn { _connection: connection, line })
}

fn not_given(error: Option<Error>) -> String {
    match error {
        None | Some(Error::ServerLost) => STOPPED.into(),
        Some(error) => without_turn(&error),
    }
}

pub(super) fn without_turn(error: &Error) -> String {
    format!("could not get a turn ({error}); running it without a turn")
}

fn process_of(command: &[OsString]) -> Option<Process> {
    let (first, rest) = command.split_first()?;
    let mut process = first.to_str().map_or_else(|| Process::new(first), program::command);
    process.args(rest);
    Some(process)
}

fn run_command(command: &[OsString], line: Option<&TurnLine>) -> Result<Ended> {
    let Some(mut process) = process_of(command) else {
        return Err(Error::WrongUsage("name a command after --".into()));
    };
    if let Some(line) = line {
        process.env(heavy::ENV, line.turn.to_string());
    }
    let nice = line.filter(|line| line.lower).map(|_| heavy::NICE);
    run_through(&mut process, nice).map_err(|error| {
        let name = command.first().map(|first| first.to_string_lossy().into_owned()).unwrap_or_default();
        say(&format!("cannot run {name}: {error}"));
        Error::Exited(if error.kind() == io::ErrorKind::NotFound { NOT_FOUND } else { NOT_RUN })
    })
}

#[cfg(test)]
mod tests;
