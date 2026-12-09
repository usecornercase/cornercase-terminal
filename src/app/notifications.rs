use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use super::App;
use super::messenger::run_id;
use super::toast::Toast;
use crate::agents::activity::Status;
use crate::control::{Event, Ids, Item, What};
use crate::host::notify::{self, Notification};
use crate::host::sound::{self, Cue};
use crate::log;
use crate::project::Hierarchy;
use crate::project::search::Goto;
use crate::ui;

#[derive(Debug, Clone)]
struct Notice {
    token: String,
    agent: String,
    place: String,
    message: String,
    status: Status,
    project: u64,
    workspace: u64,
    panes: Vec<u64>,
    machine: Option<There>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct There {
    pub(super) link: u64,
    pub(super) name: String,
    pub(super) boot: String,
}

pub(in crate::app) enum Went {
    Here(u64, Item),
    There,
}

#[derive(Debug, Default)]
struct Window {
    unfocused: bool,
    missed: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum BotGoal {
    Chat(Option<u64>),
    Ask(u64),
}

#[derive(Debug)]
pub(super) struct Notices {
    run: String,
    next: u64,
    sent: VecDeque<Notice>,
    bots: VecDeque<(String, String, BotGoal)>,
    windows: HashMap<u64, Window>,
}

impl Default for Notices {
    fn default() -> Self {
        Self { run: run_id(), next: 0, sent: VecDeque::new(), bots: VecDeque::new(), windows: HashMap::new() }
    }
}

impl Notices {
    pub(super) fn forget(&mut self, client: u64) {
        self.windows.remove(&client);
    }

    fn next_token(&mut self) -> String {
        self.next += 1;
        let token = format!("cc-{}-{}", self.run, self.next);
        if self.sent.len() >= notify::KEPT {
            self.sent.pop_front();
        }
        token
    }

    pub(super) fn bot_token(&mut self, bot: &str, goal: BotGoal) -> String {
        let token = self.next_token();
        if self.bots.len() >= notify::KEPT {
            self.bots.pop_front();
        }
        self.bots.push_back((token.clone(), bot.to_string(), goal));
        token
    }

    fn bot_of(&self, token: &str) -> Option<(&str, BotGoal)> {
        self.bots.iter().find(|(found, ..)| found == token).map(|(_, bot, goal)| (bot.as_str(), *goal))
    }

    fn find(&self, token: &str) -> Option<&Notice> {
        self.sent.iter().find(|notice| notice.token == token)
    }
}

pub(super) struct Said<'a> {
    pub(super) agent: &'a str,
    pub(super) status: Status,
    pub(super) place: String,
    pub(super) message: String,
    pub(super) project: u64,
    pub(super) workspace: u64,
    pub(super) panes: Vec<u64>,
    pub(super) sound: Option<sound::Kind>,
    pub(super) machine: Option<There>,
    pub(super) subagent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum MessageKind {
    Notify,
    QueueStarted,
    QueueUnsent,
    QueueFailed,
    QueueMissed,
    QueueKept,
    QueueWaiting,
    QueuePullRequest,
    SetupFailed,
    FlowConsent,
    FlowMerged { failed: bool },
    FlowExited,
}

impl MessageKind {
    fn id(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::QueueStarted => "queue-started",
            Self::QueueUnsent => "queue-unsent",
            Self::QueueFailed => "queue-failed",
            Self::QueueMissed => "queue-missed",
            Self::QueueKept => "queue-kept",
            Self::QueueWaiting => "queue-waiting",
            Self::QueuePullRequest => "queue-pull-request",
            Self::SetupFailed => "setup-failed",
            Self::FlowConsent => "flow-consent",
            Self::FlowMerged { .. } => "flow-merged",
            Self::FlowExited => "flow-exited",
        }
    }

    fn failed(self) -> bool {
        matches!(self, Self::FlowMerged { failed: true })
    }
}

pub(in crate::app) struct Message {
    pub(in crate::app) kind: MessageKind,
    pub(in crate::app) text: String,
    pub(in crate::app) workspace: Option<u64>,
    pub(in crate::app) panes: Vec<u64>,
    pub(in crate::app) run: Option<u64>,
    pub(in crate::app) role: Option<String>,
}

pub(super) fn wording(status: Status) -> (&'static str, sound::Kind) {
    match status {
        Status::Waiting => ("needs you", sound::Kind::NeedsYou),
        Status::Failed => ("failed", sound::Kind::NeedsYou),
        _ => ("finished", sound::Kind::Finished),
    }
}

impl App {
    pub(super) fn tell(&mut self, said: Said<'_>) {
        let token = self.messages.notices.next_token();
        let notice = Notice {
            token: token.clone(),
            agent: said.agent.to_string(),
            place: said.place,
            message: said.message,
            status: said.status,
            project: said.project,
            workspace: said.workspace,
            panes: said.panes,
            machine: said.machine,
        };
        let toast = Toast {
            go: Some(token.clone()),
            ..Toast::new(notice.message.clone(), ui::ToastIcon::Agent(notice.status))
        };
        self.alert_windows(&notice.message, &token);
        if let Some(kind) = said.sound {
            let path = match kind {
                sound::Kind::NeedsYou => &self.config.sound_waiting,
                sound::Kind::Finished => &self.config.sound_done,
            };
            self.outbox.play(Cue { kind, path: path.clone() });
        }
        let event = notice_event(token, &notice, said.sound, said.subagent);
        self.messages.notices.sent.push_back(notice);
        self.messages.toast = Some(toast);
        self.clients.events.publish(&[event]);
    }

    pub(in crate::app) fn publish_message(&mut self, said: Message) {
        let ids = self.message_ids(said.workspace, &said.panes);
        let failed = said.kind.failed();
        let what = What::Message {
            kind: said.kind.id().to_string(),
            message: notify::clean(&said.text),
            panes: said.panes,
            failed,
            run: said.run,
            role: said.role,
            resource: None,
            level: None,
        };
        self.publish_what(what, ids);
    }

    pub(in crate::app) fn message_ids(&self, workspace: Option<u64>, panes: &[u64]) -> Ids {
        let from_pane =
            || panes.iter().find_map(|pane| self.projects.tab_of_pane(*pane)).map(crate::project::TabAt::workspace);
        let at = workspace.and_then(|id| self.projects.workspace_index(id)).or_else(from_pane);
        at.map(|at| self.ids_of_workspace(at)).unwrap_or_default()
    }

    pub(in crate::app) fn publish_what(&mut self, what: What, ids: Ids) {
        let time = crate::time::Stamp(std::time::SystemTime::now()).to_string();
        self.clients.events.publish(&[Event { time, what, ids }]);
    }

    fn alert_windows(&mut self, message: &str, token: &str) {
        if let Some(n) = Notification::new(message, &self.config.desktop_notifications) {
            self.outbox.notify(Some(Notification { token: Some(token.to_string()), ..n }));
            for window in self.messages.notices.windows.values_mut().filter(|w| w.unfocused) {
                window.missed = Some(token.to_string());
            }
        }
    }

    pub(super) fn tells(&self, principal: bool) -> bool {
        principal || self.config.notify_subagents
    }

    pub(super) fn sound_for(&self, kind: sound::Kind, principal: bool) -> Option<sound::Kind> {
        (self.config.sound && (principal || self.config.sound_subagents)).then_some(kind)
    }

    pub(in crate::app) fn notice_from_a_machine(&self, token: &str) -> bool {
        self.messages.notices.find(token).is_some_and(|notice| notice.machine.is_some())
    }

    pub(in crate::app) fn act_on_notice(&mut self, token: &str) -> Option<Result<Went, String>> {
        let notice = self.messages.notices.find(token).cloned()?;
        if self.messages.toast.as_ref().is_some_and(|toast| toast.go.as_deref() == Some(token)) {
            self.messages.toast = None;
        }
        for window in self.messages.notices.windows.values_mut().filter(|w| w.missed.as_deref() == Some(token)) {
            window.missed = None;
        }
        let gone = || format!("{} in {} is gone", notice.agent, notice.place);
        if let Some(there) = &notice.machine {
            return Some(if self.go_there(there, notice.workspace) { Ok(Went::There) } else { Err(gone()) });
        }
        if let Some(pane) = self.notice_pane(&notice) {
            return Some(Ok(Went::Here(notice.project, Item::Pane(pane))));
        }
        let open =
            self.projects.workspace_in(notice.project, notice.workspace).is_some_and(|at| self.workspace_open(at));
        Some(if open { Ok(Went::Here(notice.project, Item::Workspace(notice.workspace))) } else { Err(gone()) })
    }

    pub(crate) fn notification_clicked(&mut self, token: &str) {
        if let Some((bot, goal)) = self.messages.notices.bot_of(token).map(|(bot, goal)| (bot.to_string(), goal)) {
            match goal {
                BotGoal::Chat(run) => self.go_to_bot(&bot, run),
                BotGoal::Ask(ask) => self.go_to_ask(&bot, ask),
            }
            return;
        }
        let Some(went) = self.act_on_notice(token) else { return };
        let (pane, to) = match went {
            Ok(Went::Here(_, Item::Pane(pane))) => {
                self.jump_to_pane(pane);
                (pane, "pane")
            }
            Ok(Went::Here(project, Item::Workspace(workspace))) => {
                self.goto(Goto::Place { project, workspace: Some(workspace), tab: None });
                (0, "workspace")
            }
            Ok(Went::There) => (0, "machine"),
            Ok(Went::Here(..)) => return,
            Err(gone) => {
                self.messages.toast = Some(Toast::new(gone, ui::ToastIcon::Check));
                (0, "gone")
            }
        };
        log::info!("activity", "notification clicked", pane = pane, to = to);
    }

    fn notice_pane(&self, notice: &Notice) -> Option<u64> {
        let at = self.projects.workspace_in(notice.project, notice.workspace).filter(|&at| self.workspace_open(at))?;
        let kept: Vec<_> = self.projects.workspace(at).terms().filter(|term| notice.panes.contains(&term.id)).collect();
        kept.iter().find(|term| term.agent.status().is_some_and(Status::needs_you)).or(kept.first()).map(|term| term.id)
    }

    pub(crate) fn window_focus(&mut self, client: u64, focused: bool, now: Instant) {
        let window = self.messages.notices.windows.entry(client).or_default();
        let back = focused && window.unfocused;
        window.unfocused = !focused;
        if !focused {
            return;
        }
        let missed = window.missed.take();
        if back {
            self.ask_pull_requests_on_return(now);
        }
        let Some(token) = missed else { return };
        let Some(notice) = self.messages.notices.find(&token).cloned().filter(|notice| notice.machine.is_none()) else {
            return;
        };
        let needs = self.projects.workspace_in(notice.project, notice.workspace).is_some_and(|at| {
            let tabs = &self.projects.workspace(at).tabs;
            let terms = || tabs.iter().flat_map(|tab| &tab.panes).filter(|term| notice.panes.contains(&term.id));
            let seen = self.seen_tabs();
            let shown = seen.iter().any(|id| {
                tabs.iter().any(|tab| tab.id == *id && tab.panes.iter().any(|term| notice.panes.contains(&term.id)))
            });
            !shown && terms().any(|term| term.agent.status().is_some_and(Status::needs_you))
        });
        if needs {
            self.messages.toast = Some(Toast {
                at: Instant::now(),
                go: Some(token),
                ..Toast::new(notice.message, ui::ToastIcon::Agent(notice.status))
            });
            log::info!("activity", "notification shown again", client = client);
        }
    }
}

fn notice_event(token: String, notice: &Notice, sound: Option<sound::Kind>, subagent: bool) -> Event {
    Event {
        time: crate::time::Stamp(std::time::SystemTime::now()).to_string(),
        what: What::Notice {
            token,
            agent: notice.agent.clone(),
            status: notice.status.name().to_string(),
            place: notify::clean(&notice.place),
            message: notice.message.clone(),
            panes: notice.panes.clone(),
            sound: sound.map(|kind| kind.id().to_string()),
            machine: notice.machine.as_ref().map(|there| there.name.clone()),
            subagent,
        },
        ids: match notice.machine {
            Some(_) => Ids::default(),
            None => Ids { project: Some(notice.project), workspace: Some(notice.workspace), ..Ids::default() },
        },
    }
}
