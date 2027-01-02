use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::agents::headless::{Action, Ran};
use crate::agents::probe::Running;
use crate::bots::brief::{TOLD_KEPT, Told};
use crate::bots::chat::{self, AgentRef, Line};
use crate::bots::face;
use crate::bots::follow::BATCH;
use crate::bots::secrets::{self as keeping, Kept, KeyState};
use crate::bots::turn::Session;
use crate::bots::{Bot, TURN_TIMEOUT, folder};
use crate::editor::Editor;
use crate::error::Result;

mod ask_dialog;
mod asks;
mod faces;
mod follow;
mod form;
mod links;
mod manage;
mod memory;
mod menu;
mod page;
mod reports;
mod routines;
mod routines_dialog;
mod secrets;
mod secrets_dialog;
mod section;
mod select;
mod shown;
mod talk;
mod turns;
mod window;

pub(super) use faces::behind_a_dialog;
pub(super) use follow::{Read, Started};
pub(super) use menu::BotItem;
pub(super) use secrets_dialog::{Secrets, pasted};
pub(super) use shown::Chat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Thread {
    Chat,
    Run(u64),
}

pub(super) struct Starting {
    pub(super) session: Session,
    pub(super) cornercase: bool,
}

impl Starting {
    pub(super) fn chat() -> Self {
        Self { session: Session::Chat, cornercase: false }
    }
}

pub(super) struct Followed {
    pub(super) pane: u64,
    pub(super) kind: String,
    pub(super) run: Option<u64>,
    pub(super) armed: bool,
    pub(super) watch: Option<super::settle::Watch>,
}

pub(super) struct Report {
    pub(super) run: Option<u64>,
    pub(super) agent: AgentRef,
    pub(super) header: String,
    pub(super) body: String,
    pub(super) text: String,
    pub(super) at: Instant,
}

pub(super) struct Turn {
    pub(super) id: u64,
    pub(super) thread: Thread,
    pub(super) asked: Vec<u64>,
    pub(super) running: Running,
    pub(super) stopping: bool,
    pub(super) dropped: Vec<u64>,
    pub(super) started: Instant,
    pub(super) steps: usize,
    pub(super) briefed: crate::bots::Briefed,
    pub(super) account: Option<String>,
}

pub(super) struct Run {
    pub(super) turn: u64,
    pub(super) entry: u64,
    pub(super) client: u64,
    pub(super) label: String,
    pub(super) clock: String,
    pub(super) running: Running,
    pub(super) stopping: bool,
    pub(super) account: Option<String>,
}

pub(super) struct Live {
    pub(super) key: u64,
    pub(super) draft: Editor,
    pub(super) bot: Bot,
    pub(super) folder: PathBuf,
    pub(super) next_line: u64,
    pub(super) last: Option<Line>,
    pub(super) failed: bool,
    pub(super) turn: Option<Turn>,
    pub(super) runs: Vec<Run>,
    pub(super) unseen: Vec<Told>,
    pub(super) held: Vec<(u64, String)>,
    pub(super) unread: usize,
    pub(super) waited: HashSet<u64>,
    pub(super) answers: VecDeque<(u64, Line)>,
    pub(super) following: Vec<Followed>,
    pub(super) reports: Vec<Report>,
    pub(super) secrets: Kept,
    pub(super) retired: Vec<crate::bots::secrets::Entry>,
    pub(super) asks: Vec<crate::bots::asks::Ask>,
    pub(super) notes: Vec<String>,
}

pub(super) struct Bots {
    pub(super) dir: Option<PathBuf>,
    pub(super) key_path: Option<PathBuf>,
    pub(super) key: KeyState,
    pub(super) bin: Option<PathBuf>,
    pub(super) live: Vec<Live>,
    pub(super) timeout: Duration,
    pub(super) batch: Duration,
    pub(super) next_turn: u64,
    pub(super) next_key: u64,
    pub(super) next_ask: u64,
    pub(super) shown: Option<Chat>,
    pub(super) page: bool,
    pub(super) last: Option<String>,
    pub(super) faces: faces::Faces,
}

impl Default for Bots {
    fn default() -> Self {
        Self {
            dir: None,
            key_path: None,
            key: KeyState::Missing,
            bin: None,
            live: Vec::new(),
            timeout: TURN_TIMEOUT,
            batch: BATCH,
            next_turn: 1,
            next_key: 1,
            next_ask: 1,
            shown: None,
            page: false,
            last: None,
            faces: faces::Faces::default(),
        }
    }
}

impl Bots {
    pub(super) fn take_key(&mut self) -> u64 {
        let key = self.next_key;
        self.next_key += 1;
        key
    }

    pub(super) fn folder_of(&self, key: u64) -> Option<PathBuf> {
        self.by_key(key).map(|at| self.live[at].folder.clone())
    }

    pub(in crate::app) fn by_id(&self, id: &str) -> Option<usize> {
        self.live.iter().position(|live| live.bot.id == id)
    }

    pub(super) fn by_key(&self, key: u64) -> Option<usize> {
        self.live.iter().position(|live| live.key == key)
    }
}

#[derive(Debug)]
pub(crate) enum BotEvent {
    Step { bot: String, turn: u64, step: Action },
    Ended { bot: String, turn: u64, result: Result<Ran>, took: Duration },
    Read { bot: String, read: Box<Read> },
}

impl BotEvent {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Step { .. } => "bot step",
            Self::Ended { .. } => "bot turn",
            Self::Read { .. } => "bot read",
        }
    }
}

impl Live {
    pub(in crate::app) fn answering(&self) -> bool {
        self.turn.is_some() || !self.runs.is_empty()
    }

    pub(in crate::app) fn trees(&self) -> impl Iterator<Item = &Running> {
        self.turn.iter().map(|turn| &turn.running).chain(self.runs.iter().map(|run| &run.running))
    }

    pub(super) fn new(bot: Bot, folder: PathBuf, key: u64) -> Self {
        Self {
            key,
            draft: Editor::default(),
            bot,
            folder,
            next_line: 1,
            last: None,
            failed: false,
            turn: None,
            runs: Vec::new(),
            unseen: Vec::new(),
            held: Vec::new(),
            unread: 0,
            waited: HashSet::new(),
            answers: VecDeque::new(),
            following: Vec::new(),
            reports: Vec::new(),
            secrets: Kept::default(),
            retired: Vec::new(),
            asks: Vec::new(),
            notes: Vec::new(),
        }
    }
}

pub(super) enum News {
    Line(Box<Line>),
    State(&'static str),
    Change(&'static str, Option<&'static str>),
}

impl super::App {
    pub(super) fn publish_bot(&mut self, bot: &str, news: News) {
        let (mut line, mut state, mut change, mut look) = (None, None, None, None);
        match news {
            News::Line(found) => line = Some(found),
            News::State(text) => state = Some(text.to_string()),
            News::Change(text, worn) => (change, look) = (Some(text.to_string()), worn.map(str::to_string)),
        }
        let what = crate::control::What::Bot { bot: bot.to_string(), line, state, change, look };
        let time = crate::time::Stamp(std::time::SystemTime::now()).to_string();
        self.clients.events.publish(&[crate::control::Event { time, what, ids: crate::control::Ids::default() }]);
    }

    pub(super) fn publish_bot_change(&mut self, at: usize, change: &'static str) {
        let bot = &self.panels.bots.live[at].bot;
        let (id, look) = (bot.id.clone(), bot.look_in_use().name());
        self.publish_bot(&id, News::Change(change, Some(look)));
    }

    pub(super) fn publish_bot_removed(&mut self, id: &str) {
        self.publish_bot(id, News::Change("removed", None));
    }

    pub(crate) fn set_bots_bin(&mut self, dir: &Path) {
        self.panels.bots.bin = Some(std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf()));
    }

    pub(crate) fn set_bots_dir(&mut self, dir: &Path) {
        let key_path = keeping::key_path(dir);
        self.panels.bots.key = keeping::read_key(&key_path);
        self.panels.bots.key_path = Some(key_path);
        self.panels.bots.dir = Some(dir.to_path_buf());
        let bots = folder::load_all(dir);
        let key = self.panels.bots.key.clone();
        let loaded: Vec<(Live, u64)> =
            bots.into_iter().map(|bot| load_chat(dir, bot, self.panels.bots.take_key(), &key)).collect();
        let after = loaded.iter().map(|(_, last)| last + 1).max().unwrap_or(1);
        self.panels.bots.next_ask = self.panels.bots.next_ask.max(after);
        self.panels.bots.live = loaded.into_iter().map(|(live, _)| live).collect();
        self.panels.bots.shown = None;
        self.panels.bots.page = false;
        self.restore_bot_posts();
    }
}

fn load_chat(dir: &Path, bot: Bot, key: u64, secret_key: &KeyState) -> (Live, u64) {
    let folder = folder::of(dir, &bot.id);
    let path = folder.join(folder::CHAT_FILE);
    let _ = chat::heal(&path);
    let mut lines = chat::read(&path);
    let state = chat::replay(&lines);
    for notice in chat::restart_notices(&state, crate::time::now()) {
        if chat::append(&path, &notice).is_ok() {
            lines.push(notice);
        }
    }
    let last = lines.iter().rev().find(|line| matches!(line.kind, chat::Kind::You | chat::Kind::Bot)).cloned();
    let mut unseen = chat::unseen(&lines);
    unseen.drain(..unseen.len().saturating_sub(TOLD_KEPT));
    let mut notes = chat::noted(&lines);
    notes.drain(..notes.len().saturating_sub(TOLD_KEPT));
    let secrets = keeping::load(&folder, &bot.id, secret_key);
    if secrets.is_unreadable() {
        crate::log::warning!("bots", "secrets unreadable", bot = bot.id);
    }
    let failed = lines.iter().rev().find_map(|line| face::failed(line.kind)).unwrap_or(false);
    let last_ask = lines.iter().filter_map(|line| line.ask).max().unwrap_or(0);
    let live = Live {
        next_line: chat::replay(&lines).next_id,
        last,
        failed,
        unseen,
        notes,
        secrets,
        ..Live::new(bot, folder, key)
    };
    (live, last_ask)
}
