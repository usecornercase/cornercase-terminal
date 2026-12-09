use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::pressure::PressureInfo;
use crate::remote::Remote;
use crate::text;
use crate::time::Stamp;
use link::Down;

pub(crate) mod act;
pub(crate) mod ask;
pub(crate) mod clone_form;
pub(crate) mod flows;
pub(crate) mod follow;
pub(crate) mod form;
pub(crate) mod heard;
pub(crate) mod link;
pub(crate) mod list;
pub(crate) mod memory;
pub(crate) mod repo;
pub(crate) mod run_on;
pub(crate) mod send;
pub(crate) mod stream;
pub(crate) mod wake;

pub(crate) const ICONS: [(char, &str); 6] =
    [('☁', "server"), ('▭', "laptop"), ('▣', "desktop"), ('◫', "mini"), ('⌂', "home server"), ('◆', "other")];
pub(crate) const HERE_ICON: char = '▭';
pub(crate) const HERE: &str = "this computer";
pub(crate) const DEFAULT_FOLDER: &str = "~/code";

const NAME_MAX: usize = 20;
pub(crate) const EVERY: &str = "all";
const UPDATING: &str = "updating…";
pub(crate) const CONNECTING: &str = "connecting…";
pub(crate) const NOT_SEEN: &str = "not seen yet";
pub(crate) const HIDDEN: &str = "hidden";
const DESTINATION_MAX: usize = 255;
const COMMAND_OPTION: &str = "--command";

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde's skip_serializing_if takes a reference")]
fn is_true(value: &bool) -> bool {
    *value
}

fn shown_by_default() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Machine {
    pub(crate) name: String,
    pub(crate) icon: String,
    pub(crate) destination: String,
    pub(crate) folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
    #[serde(skip_serializing_if = "is_true")]
    pub(crate) shown: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unreached: bool,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            name: String::new(),
            icon: String::new(),
            destination: String::new(),
            folder: String::new(),
            command: None,
            shown: true,
            unreached: false,
        }
    }
}

impl<'de> Deserialize<'de> for Machine {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entry = Value::deserialize(deserializer)?;
        let text = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let command = Some(text("command").trim().to_string()).filter(|command| !command.is_empty());
        let flag = |key: &str, otherwise: bool| entry.get(key).and_then(Value::as_bool).unwrap_or(otherwise);
        Ok(Self {
            name: text("name"),
            icon: text("icon"),
            destination: text("destination"),
            folder: text("folder"),
            command,
            shown: flag("shown", true),
            unreached: flag("unreached", false),
        })
    }
}

impl Machine {
    pub(crate) fn remote(&self) -> Remote {
        Remote { destination: self.destination.clone(), command: self.command.clone(), option: COMMAND_OPTION }
    }

    pub(crate) fn problem(&self, others: &[Self]) -> Option<String> {
        let shape = valid_name(&self.name)
            .and(valid_destination(&self.destination))
            .and(valid_folder(&self.folder))
            .and(valid_command(self.command.as_deref().unwrap_or_default()));
        match shape {
            Err(why) => Some(why.to_string()),
            Ok(()) => name_taken(others, &self.name).or_else(|| destination_taken(others, &self.destination)),
        }
    }
}

pub(crate) fn problems(machines: &[Machine]) -> Vec<Option<String>> {
    machines.iter().enumerate().map(|(at, machine)| machine.problem(&machines[..at])).collect()
}

pub(crate) fn accepted(machines: &[Machine]) -> impl Iterator<Item = &Machine> {
    machines.iter().zip(problems(machines)).filter_map(|(machine, problem)| problem.is_none().then_some(machine))
}

pub(crate) fn linked(machines: &[Machine]) -> impl Iterator<Item = &Machine> {
    accepted(machines).filter(|machine| machine.shown)
}

pub(crate) fn set_shown(machines: &mut [Machine], name: Option<&str>, shown: bool) -> Option<Vec<String>> {
    let name = name.map(str::trim);
    let named = |machine: &Machine| name.is_none_or(|name| machine.name.eq_ignore_ascii_case(name));
    if name.is_some() && !machines.iter().any(named) {
        return None;
    }
    let changed = machines.iter_mut().filter(|machine| named(machine) && machine.shown != shown);
    Some(
        changed
            .map(|machine| {
                machine.shown = shown;
                machine.name.clone()
            })
            .collect(),
    )
}

pub(crate) fn known_icon(icon: &str) -> char {
    ICONS.iter().map(|(glyph, _)| *glyph).find(|glyph| icon.chars().eq([*glyph])).unwrap_or(ICONS[0].0)
}

pub(crate) fn icon_named(text: &str) -> Option<char> {
    let text = text.trim();
    ICONS
        .iter()
        .find(|(glyph, name)| text.chars().eq([*glyph]) || name.eq_ignore_ascii_case(text))
        .map(|(glyph, _)| *glyph)
}

pub(crate) fn own_name(configured: &str, host: Option<String>) -> Option<String> {
    let configured = configured.trim();
    if configured.is_empty() { host } else { Some(configured.to_string()) }
}

pub(crate) fn valid_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("the name is required");
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    if name.chars().count() > NAME_MAX || !name.chars().all(allowed) {
        return Err("use letters, digits, `.`, `_` and `-`, at most 20 characters");
    }
    if name.eq_ignore_ascii_case(EVERY) {
        return Err("`all` is kept for every machine at once");
    }
    if memory::is_auto(name) {
        return Err("`auto` is kept for the machine with the most free memory");
    }
    Ok(())
}

pub(crate) fn valid_destination(destination: &str) -> Result<(), &'static str> {
    if destination.is_empty() {
        return Err("the destination is required");
    }
    if destination.starts_with('-') {
        return Err("a destination cannot start with `-`");
    }
    if destination.chars().any(|c| c.is_whitespace() || text::hidden(c)) {
        return Err("a destination cannot hold spaces, control or invisible characters");
    }
    if destination.len() > DESTINATION_MAX {
        return Err("a destination is at most 255 bytes");
    }
    Ok(())
}

pub(crate) fn valid_folder(folder: &str) -> Result<(), &'static str> {
    if folder.is_empty() {
        return Err("the folder is required");
    }
    if folder.chars().any(text::hidden) {
        return Err("a folder cannot hold control or invisible characters");
    }
    if !(folder.starts_with('/') || folder == "~" || folder.starts_with("~/")) {
        return Err("use an absolute path or one starting with ~/");
    }
    Ok(())
}

pub(crate) fn valid_command(command: &str) -> Result<(), &'static str> {
    if command.chars().any(text::hidden) {
        return Err("a command cannot hold control or invisible characters");
    }
    Ok(())
}

pub(crate) fn name_taken(others: &[Machine], name: &str) -> Option<String> {
    others
        .iter()
        .find(|other| other.name.eq_ignore_ascii_case(name))
        .map(|other| format!("another machine is already called `{}`", other.name))
}

pub(crate) fn destination_taken(others: &[Machine], destination: &str) -> Option<String> {
    others
        .iter()
        .find(|other| other.destination == destination)
        .map(|other| format!("the machine `{}` already uses this destination", other.name))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    #[default]
    Connecting,
    Linked,
    Unreachable,
    Older,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) state: State,
    pub(crate) version: Option<String>,
    pub(crate) server_version: Option<String>,
    pub(crate) seen: Option<i64>,
    pub(crate) down: Option<Down>,
    pub(crate) updating: bool,
    pub(crate) update_failed: Option<String>,
}

impl Status {
    pub(crate) fn linked(&mut self, release: String, server_version: String, now: i64) {
        *self = Self {
            state: State::Linked,
            version: Some(release),
            server_version: Some(server_version),
            seen: Some(now),
            updating: self.updating,
            ..Self::default()
        };
    }

    pub(crate) fn down(&mut self, down: Down, now: i64) {
        if self.state == State::Linked {
            self.seen = Some(now);
        }
        if let Down::Older(there) = &down {
            self.state = State::Older;
            self.version.clone_from(there);
            self.server_version = None;
        } else {
            self.state = State::Unreachable;
        }
        self.down = Some(down);
    }
}

fn ago(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3_600 => format!("{} min", secs / 60),
        3_600..86_400 => format!("{} h", secs / 3_600),
        _ => text::plural(usize::try_from(secs / 86_400).unwrap_or(usize::MAX), "day", "days"),
    }
}

impl State {
    pub(crate) fn mark(self) -> char {
        match self {
            Self::Connecting => '◌',
            Self::Linked => '●',
            Self::Unreachable => '○',
            Self::Older => '◐',
        }
    }
}

pub(crate) fn hide_destination(text: &str, name: &str, destination: &str) -> String {
    let host = destination.rsplit_once('@').map_or(destination, |(_, host)| host);
    [destination, host]
        .into_iter()
        .filter(|hidden| !hidden.is_empty())
        .fold(text.to_string(), |text, hidden| hide_word(&text, hidden, name))
}

fn hide_word(text: &str, hidden: &str, name: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut from = 0;
    for (at, _) in text.match_indices(hidden) {
        let end = at + hidden.len();
        if whole(text, at, end) {
            shown.push_str(&text[from..at]);
            shown.push_str(name);
            from = end;
        }
    }
    shown.push_str(&text[from..]);
    shown
}

fn whole(text: &str, at: usize, end: usize) -> bool {
    let mut after = text[end..].chars();
    let goes_on = match after.next() {
        Some('.') => after.next().is_some_and(in_host),
        next => next.is_some_and(in_host),
    };
    !text[..at].chars().next_back().is_some_and(in_host) && !goes_on
}

fn in_host(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | '@' | '.')
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Info {
    pub(crate) name: String,
    pub(crate) icon: String,
    pub(crate) destination: String,
    pub(crate) folder: String,
    #[serde(default = "shown_by_default", skip_serializing_if = "is_true")]
    pub(crate) shown: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) command: Option<String>,
    pub(crate) state: State,
    pub(crate) version: Option<String>,
    pub(crate) server_version: Option<String>,
    pub(crate) seen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retry_at: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) updating: bool,
    pub(crate) problem: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) memory: Option<memory::MemoryInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pressure: Option<PressureInfo>,
}

impl Info {
    pub(crate) fn of(
        machine: &Machine,
        status: Option<&Status>,
        problem: Option<String>,
        error: Option<String>,
    ) -> Self {
        let unlinked = if problem.is_some() || !machine.shown { State::Unreachable } else { State::Connecting };
        Self {
            name: machine.name.clone(),
            icon: known_icon(&machine.icon).to_string(),
            destination: machine.destination.clone(),
            folder: machine.folder.clone(),
            shown: machine.shown,
            command: machine.command.clone(),
            state: status.map_or(unlinked, |status| status.state),
            version: status.and_then(|status| status.version.clone()),
            server_version: status.and_then(|status| status.server_version.clone()),
            seen: status.and_then(|status| status.seen).and_then(stamp),
            retry_at: None,
            error,
            updating: status.is_some_and(|status| status.updating),
            problem,
            memory: None,
            pressure: None,
        }
    }

    pub(crate) fn mark(&self) -> char {
        if self.problem.is_some() {
            State::Unreachable.mark()
        } else if !self.shown {
            State::Connecting.mark()
        } else {
            self.state.mark()
        }
    }

    pub(crate) fn note(&self, now: SystemTime) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        if !self.shown {
            return HIDDEN.into();
        }
        if self.updating {
            return UPDATING.into();
        }
        match self.state {
            State::Connecting => CONNECTING.into(),
            State::Linked => {
                let release = self.version.as_deref().unwrap_or_default();
                let running = self.server_version.as_deref().filter(|running| *running != release);
                let note = running.map(|running| format!(" · its server runs {running} until it restarts there"));
                let free = self.memory.as_ref().and_then(memory::MemoryInfo::memory);
                let free =
                    free.map(|memory| format!(" · {}", crate::host::memory::free_of(memory.available, memory.total)));
                let pressure = self.pressure.and_then(PressureInfo::note).map(|note| format!(" · {note}"));
                let (free, pressure) = (free.unwrap_or_default(), pressure.unwrap_or_default());
                format!("linked · {release}{free}{pressure}{}", note.unwrap_or_default())
            }
            State::Unreachable => format!("unreachable · {}", self.seen_ago(now).unwrap_or_else(|| NOT_SEEN.into())),
            State::Older => self.version.as_ref().map_or_else(|| "older".into(), |there| format!("older · {there}")),
        }
    }

    fn seen_ago(&self, now: SystemTime) -> Option<String> {
        seen_ago(self.seen.as_deref()?, now)
    }
}

pub(crate) fn stamp(secs: i64) -> Option<String> {
    let secs = u64::try_from(secs).ok()?;
    Some(Stamp(UNIX_EPOCH + Duration::from_secs(secs)).to_string())
}

pub(crate) fn seen_ago(seen: &str, now: SystemTime) -> Option<String> {
    let seen = Stamp::parse(seen)?;
    Some(ago(now.duration_since(seen).unwrap_or_default().as_secs()))
}

#[cfg(test)]
pub(crate) fn machine(name: &str, destination: &str) -> Machine {
    let (icon, folder) = (ICONS[0].0.to_string(), DEFAULT_FOLDER.into());
    Machine { name: name.into(), icon, destination: destination.into(), folder, ..Machine::default() }
}

#[cfg(test)]
mod tests;
