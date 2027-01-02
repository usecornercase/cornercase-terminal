use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::agents::headless::Access;

pub(crate) mod asks;
pub(crate) mod brief;
pub(crate) mod chat;
pub(crate) mod face;
pub(crate) mod folder;
pub(crate) mod follow;
pub(crate) mod form;
pub(crate) mod memory;
pub(crate) mod routines;
pub(crate) mod secrets;
pub(crate) mod turn;

pub(crate) const MAX_BOTS: usize = 50;
pub(crate) const NAME_MAX: usize = 40;
pub(crate) const ID_MAX: usize = 32;
pub(crate) const MESSAGE_MAX: usize = 20_000;
pub(crate) const NOTES_CAP: usize = 8 * 1024;
pub(crate) const TURN_TIMEOUT: Duration = Duration::from_mins(15);
pub(crate) const STOP_REFUSED: &str = "a bot cannot stop its own server";
pub(crate) const WINDOW_REFUSED: &str = "a bot cannot attach as a window";
pub(crate) const LAST_CHARS: usize = 200;
pub(crate) const BOT_ENV: &str = "CORNERCASE_BOT";
pub(crate) const BOT_RUN_ENV: &str = "CORNERCASE_BOT_RUN";
pub(crate) const ACCESS_CHANGE: &str = "a bot cannot change a bot's access";
pub(crate) const ELSEWHERE: &str = "a bot works on this computer only: it cannot act on another machine";
pub(crate) const NO_PLUGINS: &str = "a bot cannot run or change cornercase's plugins";
pub(crate) const NO_MACHINES: &str = "a bot cannot change cornercase's machines";
pub(crate) const NO_TUNNELS: &str = "a bot cannot open or close a tunnel";
pub(crate) const NO_HEAVY: &str = "a bot cannot run a program through cornercase";
pub(crate) const RUNS_PROGRAMS: [&str; 1] = ["heavy"];

pub(crate) struct ServerStop {
    pub(crate) command: &'static str,
    pub(crate) asks: &'static [&'static str],
}

pub(crate) const SERVER_STOPS: [ServerStop; 3] = [
    ServerStop { command: "kill-server", asks: &["kill-server"] },
    ServerStop { command: "restart", asks: &["restart", "restart-when-idle"] },
    ServerStop { command: "update", asks: &["update-install"] },
];

pub(crate) fn stop_commands() -> Vec<&'static str> {
    SERVER_STOPS.iter().map(|stop| stop.command).collect()
}

pub(crate) fn denied_commands() -> Vec<&'static str> {
    stop_commands().into_iter().chain(RUNS_PROGRAMS).collect()
}

pub(crate) fn stops_server(asked: &str) -> bool {
    SERVER_STOPS.iter().any(|stop| stop.asks.contains(&asked))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Bot {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) agent: String,
    #[serde(default)]
    pub(crate) model: Option<String>,
    #[serde(default)]
    pub(crate) effort: Option<String>,
    #[serde(default)]
    pub(crate) account: Option<String>,
    pub(crate) access: Access,
    pub(crate) created: i64,
    #[serde(default)]
    pub(crate) conversation: Option<String>,
    #[serde(default = "yes", skip_serializing_if = "is_on")]
    pub(crate) follow: bool,
    #[serde(default, skip_serializing_if = "ChatApps::is_away")]
    pub(crate) chat_apps: ChatApps,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) look: Option<face::Look>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) briefed: Option<Briefed>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) memory_edits: u64,
}

impl Bot {
    pub(crate) fn look_in_use(&self) -> face::Look {
        self.look.unwrap_or_else(|| face::Look::of(&self.id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Briefed {
    pub(crate) name: String,
    pub(crate) access: Access,
    pub(crate) follow: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) memory: u64,
}

impl Briefed {
    pub(crate) fn of(bot: &Bot) -> Self {
        Self { name: bot.name.clone(), access: bot.access, follow: bot.follow, memory: bot.memory_edits }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChatApps {
    #[default]
    Away,
    Always,
    Off,
}

impl ChatApps {
    pub(crate) const NAMES: [&str; 3] = ["away", "always", "off"];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Away => "away",
            Self::Always => "always",
            Self::Off => "off",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [Self::Away, Self::Always, Self::Off].into_iter().find(|choice| choice.name() == text.trim())
    }

    #[expect(clippy::trivially_copy_pass_by_ref, reason = "serde's skip_serializing_if takes a reference")]
    fn is_away(&self) -> bool {
        *self == Self::Away
    }
}

fn yes() -> bool {
    true
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde's skip_serializing_if takes a reference")]
fn is_on(follow: &bool) -> bool {
    *follow
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde's skip_serializing_if takes a reference")]
fn is_zero(count: &u64) -> bool {
    *count == 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NameProblem {
    Invalid(String),
    Taken(String),
}

impl NameProblem {
    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Invalid(text) | Self::Taken(text) => text,
        }
    }
}

pub(crate) fn name_refusal(name: &str, others: &[&Bot]) -> Option<NameProblem> {
    let length = name.chars().count();
    if length == 0 || length > NAME_MAX {
        return Some(NameProblem::Invalid(format!("a bot's name takes 1 to {NAME_MAX} characters, not {length}")));
    }
    if name.chars().any(char::is_control) {
        return Some(NameProblem::Invalid(String::from("a bot's name takes no control characters")));
    }
    let lower = name.to_lowercase();
    others
        .iter()
        .find(|other| other.name.to_lowercase() == lower)
        .map(|other| NameProblem::Taken(format!("there is a bot called {} already", other.name)))
}

pub(crate) fn message_refusal(text: &str) -> Option<String> {
    let count = text.chars().count();
    if text.trim().is_empty() {
        return Some(String::from("the message is empty"));
    }
    (count > MESSAGE_MAX).then(|| format!("the message is {count} characters; a bot takes at most {MESSAGE_MAX}"))
}

pub(crate) fn new_id(name: &str, taken: &[&Bot], on_disk: &dyn Fn(&str) -> bool) -> String {
    let base = match crate::issues::slug(name, ID_MAX) {
        slug if slug.is_empty() => String::from("bot"),
        slug => slug,
    };
    let used = |id: &str| taken.iter().any(|bot| bot.id == id) || on_disk(id);
    let mut id = base.clone();
    let mut n = 2;
    while used(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub(crate) fn is_named(id: &str, name: &str, key: &str, by_name: bool) -> bool {
    let key = key.trim();
    if by_name { name.to_lowercase() == key.to_lowercase() } else { id == key }
}

pub(crate) fn find<'a>(bots: &'a [&'a Bot], key: &str) -> Option<&'a Bot> {
    let found = |by_name: bool| bots.iter().copied().find(|bot| is_named(&bot.id, &bot.name, key, by_name));
    found(false).or_else(|| found(true))
}

#[cfg(test)]
pub(crate) fn sample(id: &str, name: &str) -> Bot {
    Bot {
        id: id.to_string(),
        name: name.to_string(),
        agent: String::from("claude"),
        model: None,
        effort: None,
        account: None,
        access: Access::Cornercase,
        created: 100,
        conversation: None,
        follow: true,
        chat_apps: ChatApps::Away,
        look: None,
        briefed: None,
        memory_edits: 0,
    }
}

#[cfg(test)]
mod tests;
