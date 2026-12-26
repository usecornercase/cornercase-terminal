use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::agents::activity::Activity;
use crate::agents::breakdown::Target;
use crate::agents::{self, Known, claude, codex, copilot, cursor, gemini, grok, opencode, vibe};
use crate::error::Result;

pub(in crate::agents) mod awaited;
pub(in crate::agents) mod counting;
pub(in crate::agents) mod discovery;
pub(in crate::agents) mod jsonl;
pub(in crate::agents) mod message;
mod pointer;
mod stamp;
pub(in crate::agents) mod thread;

pub(crate) use awaited::{Awaited, Choice, Question};
pub(crate) use message::{Role, Said, Spoken};
pub(crate) use pointer::Pointer;
pub(crate) use stamp::Stamp;
pub(crate) use thread::{Page, Slice, Told};

use counting::Ledger;

const TAIL: u64 = 1024 * 1024;
const SUBAGENT_STALE: Duration = Duration::from_mins(10);

pub(in crate::agents) fn fresh(at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(at).is_ok_and(|age| age < SUBAGENT_STALE) || at > now
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Context {
    pub(crate) model: String,
    pub(crate) percent: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionState {
    Unwatched,
    Pending,
    Read,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Compaction {
    pub(crate) at: Option<SystemTime>,
    pub(crate) hides: bool,
}

impl Compaction {
    pub(in crate::agents) fn happened(&mut self, at: SystemTime) {
        self.at = self.at.max(Some(at));
        self.hides = true;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Record {
    Claude(PathBuf),
    Codex(PathBuf),
    Gemini(PathBuf),
    Opencode { database: PathBuf, session: String },
    Grok(PathBuf),
    Cursor(PathBuf),
    Copilot(PathBuf),
    Vibe(PathBuf),
}

impl Record {
    pub(crate) fn last_message(&self) -> Result<Option<Said>> {
        match self {
            Self::Claude(path) => claude::message::claude(path),
            Self::Codex(path) => codex::message::codex(path),
            Self::Gemini(path) => gemini::session::last_message(path),
            Self::Opencode { database, session } => opencode::database::last_message(database, session),
            Self::Grok(path) => grok::session::last_message(path),
            Self::Cursor(path) => cursor::store::last_message(path),
            Self::Copilot(path) => copilot::message::last_message(path),
            Self::Vibe(path) => vibe::message::last_message(path),
        }
    }

    pub(crate) fn said(&self, each: &mut dyn FnMut(Spoken) -> bool) -> Result<()> {
        match self {
            Self::Claude(path) => claude::message::said(path, each),
            Self::Codex(path) => codex::message::said(path, each),
            Self::Gemini(path) => gemini::session::said_all(path, each),
            Self::Opencode { database, session } => opencode::database::said_all(database, session, each),
            Self::Grok(path) => grok::session::said_all(path, each),
            Self::Cursor(path) => cursor::store::said_all(path, each),
            Self::Copilot(path) => copilot::message::said_all(path, each),
            Self::Vibe(path) => vibe::message::said_all(path, each),
        }
    }

    pub(crate) fn awaited(&self) -> Result<Option<Awaited>> {
        match self {
            Self::Claude(path) => claude::awaited::awaited(path),
            Self::Codex(_)
            | Self::Gemini(_)
            | Self::Opencode { .. }
            | Self::Grok(_)
            | Self::Cursor(_)
            | Self::Copilot(_)
            | Self::Vibe(_) => Ok(None),
        }
    }

    pub(crate) fn said_newest_first(&self) -> bool {
        !matches!(self, Self::Vibe(_))
    }

    pub(crate) fn conversation_files(&self) -> Option<Vec<(PathBuf, PathBuf)>> {
        match self {
            Self::Claude(path) => claude::transcript::conversation_files(path),
            Self::Codex(path) => codex::rollout::conversation_files(path),
            Self::Gemini(_)
            | Self::Opencode { .. }
            | Self::Grok(_)
            | Self::Cursor(_)
            | Self::Copilot(_)
            | Self::Vibe(_) => None,
        }
    }
}

pub(in crate::agents) fn under(path: &Path, root: &str) -> Option<PathBuf> {
    let parts: Vec<_> = path.components().collect();
    let at = parts.iter().rposition(|part| part.as_os_str() == root)?;
    (at + 1 < parts.len()).then(|| parts[at..].iter().collect())
}

pub(crate) struct Look<'a> {
    pub(crate) pid: i32,
    pub(crate) args: Vec<String>,
    pub(crate) title: String,
    pub(crate) screen: &'a dyn Fn() -> String,
    pub(crate) claude_dir: Option<&'a Path>,
    pub(crate) vibe_dir: Option<&'a Path>,
    pub(crate) account_dir: Option<&'a Path>,
    pub(crate) codex: Option<CodexLook<'a>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum CodexResume {
    #[default]
    Unknown,
    Registered(String),
    Cleared,
}

impl CodexResume {
    pub(crate) fn permits(&self, id: Option<&str>) -> bool {
        match self {
            Self::Unknown => true,
            Self::Registered(chat) => Some(chat.as_str()) == id,
            Self::Cleared => id.is_none(),
        }
    }
}

pub(crate) struct CodexLook<'a> {
    pub(crate) report: &'a CodexResume,
    pub(crate) system_home: Option<&'a Path>,
    pub(crate) accounts_root: &'a Path,
    pub(crate) assigned_name: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CodexAccount {
    System,
    Named(String),
}

impl CodexAccount {
    pub(crate) fn name(&self) -> Option<&str> {
        match self {
            Self::System => None,
            Self::Named(name) => Some(name),
        }
    }
}

#[derive(Debug)]
enum Reader {
    Claude(Box<claude::Reader>),
    Codex(codex::Reader),
    Gemini(gemini::Reader),
    Opencode(opencode::Reader),
    Grok(grok::Reader),
    Cursor(cursor::Reader),
    Copilot(copilot::Reader),
    Vibe(vibe::Reader),
}

impl Reader {
    fn new(kind: Known) -> Self {
        match kind {
            Known::Claude => Self::Claude(Box::default()),
            Known::Codex => Self::Codex(codex::Reader::default()),
            Known::Gemini => Self::Gemini(gemini::Reader::default()),
            Known::Opencode => Self::Opencode(opencode::Reader::default()),
            Known::Grok => Self::Grok(grok::Reader::default()),
            Known::Cursor => Self::Cursor(cursor::Reader::default()),
            Known::Copilot => Self::Copilot(copilot::Reader::default()),
            Known::Vibe => Self::Vibe(vibe::Reader::default()),
        }
    }

    fn update(
        &mut self,
        look: &Look<'_>,
        since: SystemTime,
        shown: &mut Option<Context>,
        ledger: &mut Ledger,
    ) -> Option<SystemTime> {
        match self {
            Self::Claude(reader) => reader.update(look, since, shown, ledger),
            Self::Codex(reader) => reader.update(look, since, shown, ledger),
            Self::Gemini(reader) => reader.update(look, since, shown, ledger),
            Self::Opencode(reader) => reader.update(look, since, shown, ledger),
            Self::Grok(reader) => reader.update(look, since, shown, ledger),
            Self::Cursor(reader) => reader.update(look, since, shown, ledger),
            Self::Copilot(reader) => reader.update(look, since, shown, ledger),
            Self::Vibe(reader) => reader.update(look, since, shown, ledger),
        }
    }

    fn activity(&self, title: &str) -> Option<Activity> {
        match self {
            Self::Claude(reader) => Some(reader.activity(title)),
            Self::Codex(reader) => Some(reader.activity(title)),
            Self::Gemini(_) => gemini::Reader::activity(title),
            Self::Opencode(reader) => reader.activity(),
            Self::Grok(reader) => reader.activity(title),
            Self::Cursor(reader) => Some(reader.activity(title)),
            Self::Copilot(reader) => reader.activity(),
            Self::Vibe(_) => vibe::Reader::activity(),
        }
    }

    fn refine(&mut self, reported: Option<Activity>) -> Option<Activity> {
        match self {
            Self::Claude(reader) => reader.refine(reported),
            Self::Codex(_)
            | Self::Gemini(_)
            | Self::Opencode(_)
            | Self::Grok(_)
            | Self::Cursor(_)
            | Self::Copilot(_)
            | Self::Vibe(_) => reported,
        }
    }

    fn subagents(&self) -> usize {
        match self {
            Self::Claude(reader) => reader.subagents(),
            Self::Copilot(reader) => reader.subagents(),
            Self::Vibe(reader) => reader.subagents(),
            Self::Codex(_) | Self::Gemini(_) | Self::Opencode(_) | Self::Grok(_) | Self::Cursor(_) => 0,
        }
    }

    fn compaction(&self) -> Compaction {
        match self {
            Self::Claude(reader) => reader.compaction(),
            Self::Codex(reader) => reader.compaction(),
            Self::Gemini(reader) => reader.compaction(),
            Self::Opencode(reader) => reader.compaction(),
            Self::Grok(reader) => reader.compaction(),
            Self::Copilot(reader) => reader.compaction(),
            Self::Vibe(reader) => reader.compaction(),
            Self::Cursor(_) => Compaction::default(),
        }
    }

    fn record(&self) -> Option<Record> {
        match self {
            Self::Claude(reader) => reader.record(),
            Self::Codex(reader) => reader.record(),
            Self::Gemini(reader) => reader.record(),
            Self::Opencode(reader) => reader.record(),
            Self::Grok(reader) => reader.record(),
            Self::Cursor(reader) => reader.record(),
            Self::Copilot(reader) => reader.record(),
            Self::Vibe(reader) => reader.record(),
        }
    }

    fn conversation(&self) -> Option<&str> {
        match self {
            Self::Claude(reader) => reader.conversation(),
            Self::Codex(reader) => reader.conversation(),
            Self::Gemini(reader) => reader.conversation(),
            Self::Opencode(_) => None,
            Self::Grok(reader) => reader.conversation(),
            Self::Cursor(reader) => reader.conversation(),
            Self::Copilot(reader) => reader.conversation(),
            Self::Vibe(reader) => reader.conversation(),
        }
    }

    fn folder(&self) -> Option<&Path> {
        match self {
            Self::Claude(reader) => reader.folder(),
            Self::Codex(_)
            | Self::Gemini(_)
            | Self::Opencode(_)
            | Self::Grok(_)
            | Self::Cursor(_)
            | Self::Copilot(_)
            | Self::Vibe(_) => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Pane {
    agent: Option<(i32, SystemTime)>,
    kind: Option<Known>,
    shown: Option<Context>,
    prompted: Option<SystemTime>,
    ledger: Ledger,
    reader: Option<Reader>,
}

impl Pane {
    #[cfg(test)]
    #[cfg(unix)]
    pub(crate) fn codex_alone_after_conflict(&self) -> Option<bool> {
        match self.reader.as_ref()? {
            Reader::Codex(reader) => reader.alone_after_conflict(),
            _ => None,
        }
    }

    pub(crate) fn codex_rollout(&self) -> Option<std::sync::Weak<()>> {
        match self.reader.as_ref()? {
            Reader::Codex(reader) => reader.revision(),
            _ => None,
        }
    }

    pub(crate) fn codex_account(&self) -> Option<&CodexAccount> {
        match self.reader.as_ref()? {
            Reader::Codex(reader) => reader.account(),
            _ => None,
        }
    }

    pub(crate) fn keeps_codex_resume(&self, id: &str) -> bool {
        match self.reader.as_ref() {
            Some(Reader::Codex(reader)) => reader.keeps_resume(id),
            _ => true,
        }
    }

    pub(crate) fn kind(&self) -> Option<Known> {
        self.kind
    }

    pub(crate) fn agent(&self) -> Option<(i32, SystemTime)> {
        self.agent
    }

    pub(crate) fn take_counted(&mut self) -> agents::stats::Counted {
        self.ledger.take()
    }

    pub(crate) fn update(&mut self, kind: Option<Known>, look: &Look<'_>) {
        let Some(kind) = kind else {
            *self = Self::default();
            return;
        };
        if self.agent.is_none_or(|(seen, _)| seen != look.pid) || self.kind != Some(kind) {
            *self = Self { agent: Some((look.pid, SystemTime::now())), kind: Some(kind), ..Self::default() };
        }
        if let Some((_, since)) = self.agent {
            let reader = self.reader.get_or_insert_with(|| Reader::new(kind));
            self.prompted = self.prompted.max(reader.update(look, since, &mut self.shown, &mut self.ledger));
        }
    }

    pub(crate) fn context(&self) -> Option<&Context> {
        self.shown.as_ref()
    }

    pub(crate) fn compaction(&self) -> Compaction {
        self.reader.as_ref().map(Reader::compaction).unwrap_or_default()
    }

    pub(crate) fn prompted(&self) -> Option<SystemTime> {
        self.prompted
    }

    pub(crate) fn activity(&self, title: &str) -> Option<Activity> {
        let reader = self.reader.as_ref()?;
        match reader.activity(title)? {
            Activity::Idle | Activity::Shell if reader.subagents() > 0 => Some(Activity::Subagents),
            activity => Some(activity),
        }
    }

    pub(crate) fn refine(&mut self, reported: Option<Activity>) -> Option<Activity> {
        match self.reader.as_mut() {
            Some(reader) => reader.refine(reported),
            None => reported,
        }
    }

    pub(crate) fn subagents(&self) -> usize {
        self.reader.as_ref().map_or(0, Reader::subagents)
    }

    pub(crate) fn record_for(&self, kind: Known) -> Option<Record> {
        self.reader.as_ref().filter(|_| self.kind == Some(kind))?.record()
    }

    pub(crate) fn conversation(&self) -> Option<&str> {
        self.reader.as_ref()?.conversation()
    }

    pub(crate) fn session_state(&self) -> SessionState {
        match &self.reader {
            Some(Reader::Claude(reader)) => reader.session_state(),
            _ => SessionState::Unwatched,
        }
    }

    pub(crate) fn folder(&self) -> Option<&Path> {
        self.reader.as_ref()?.folder()
    }

    pub(crate) fn scheduled(&self, now: SystemTime) -> bool {
        match &self.reader {
            Some(Reader::Claude(reader)) => reader.scheduled(now),
            _ => false,
        }
    }

    pub(crate) fn breakdown_target(&self, account: Option<PathBuf>) -> Option<Target> {
        let (pid, _) = self.agent?;
        match self.reader.as_ref()? {
            Reader::Claude(reader) => reader.target(pid, account),
            _ => None,
        }
    }

    pub(crate) fn conversation_files(&self) -> Option<Vec<(PathBuf, PathBuf)>> {
        self.record_for(self.kind?)?.conversation_files()
    }
}

#[cfg(test)]
impl Pane {
    pub(crate) fn watching(pid: i32, kind: Known, since: SystemTime) -> Self {
        Self { agent: Some((pid, since)), kind: Some(kind), ..Self::default() }
    }

    pub(crate) fn claude_in(home: &Path, conversation: &str) -> Self {
        let transcript = claude::transcript::transcript_path(home, home, conversation).expect("a transcript's path");
        std::fs::create_dir_all(transcript.parent().expect("its folder")).expect("create its folder");
        std::fs::write(&transcript, "{}\n").expect("write the transcript");
        std::fs::create_dir_all(home.join("sessions")).expect("create the sessions folder");
        let session = serde_json::json!({"pid": 1, "sessionId": conversation, "cwd": home}).to_string();
        std::fs::write(home.join("sessions").join("1.json"), session).expect("write the session");
        let mut pane = Self::default();
        pane.update(
            Some(Known::Claude),
            &Look {
                pid: 1,
                args: Vec::new(),
                title: String::new(),
                screen: &String::new,
                claude_dir: Some(home),
                vibe_dir: None,
                account_dir: None,
                codex: None,
            },
        );
        pane
    }
}

pub(in crate::agents) fn percent(tokens: u64, window: u64) -> u16 {
    let window = window.max(1);
    let rounded = tokens.saturating_mul(100).saturating_add(window / 2) / window;
    u16::try_from(rounded.min(100)).unwrap_or(100)
}

#[cfg(test)]
pub(in crate::agents) mod tests;
