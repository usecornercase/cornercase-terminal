use crossterm::event::Event;

use super::machine_links::MachineEvent;
use super::{
    ChangesEvent, FilesEvent, IssueEvent, MessengerEvent, PluginEvent, QueueEvent, QueueResultEvent, RoutineEvent,
    SearchEvent, UpdateEvent, WorktreeEvent,
};
use crate::agents::context::{self};
use crate::agents::launch::{self};
use crate::agents::usage;
use crate::error::Result;
use crate::git::clone::{Failure, files::Unwritten};
use crate::graphics::encode;
use crate::machines::stream::StreamEvent;
use crate::term;
use crate::web::tailscale;
use crate::web::{self};

#[derive(Debug)]
pub(crate) enum AppEvent {
    Input(Event),
    Queue(Box<QueueEvent>),
    QueueResult(Box<QueueResultEvent>),
    Routine(Box<RoutineEvent>),
    Output(u64, u32, term::reader::Output),
    Exited(u64, u32),
    Worktree(WorktreeEvent),
    Issues(IssueEvent),
    Changes(ChangesEvent),
    Files(FilesEvent),
    Update(UpdateEvent),
    Search(SearchEvent),
    Usage(usage::Key, Result<usage::Report>),
    Breakdown { pane: u64, pid: i32, result: Box<Result<crate::agents::breakdown::Breakdown>> },
    FlowModels(crate::agents::Known, Vec<String>),
    AgentModels { request: u64, kind: crate::agents::Known, result: Result<Vec<String>> },
    FlowFetched(crate::flows::registry::Source, std::result::Result<String, String>),
    PersonasFetched(String, std::result::Result<crate::flows::persona::source::Gathered, String>),
    LastMessage { request: u64, result: Result<Option<context::Said>> },
    LastMessageSeen { pane: u64, agent: crate::agents::Known, read: u64, said: Result<Option<context::Said>> },
    Awaited { request: u64, result: Result<Option<context::Awaited>> },
    Thread { request: u64, result: Result<Option<context::Page>> },
    Ports(super::ports_dialog::PortsEvent),
    Processes(super::processes_dialog::ProcessesEvent),
    Heavy(super::heavy::HeavyEvent),
    Encoded { key: encode::Key, result: Result<Vec<u8>> },
    RunFiles(u64, Result<crate::flows::folder::Listing>),
    RunBranch(u64, Option<String>),
    FlowFiles { request: u64, result: std::result::Result<crate::control::RunFiles, String> },
    Web(web::Event),
    Tailscale(std::result::Result<tailscale::Node, tailscale::Problem>),
    Messenger(MessengerEvent),
    Merged(crate::pull_request::merged::Answer),
    Plugin(PluginEvent),
    Login(crate::agents::Known, String, crate::accounts::login::Login),
    Restarted(Box<super::account_restart::Restarted>),
    TeamRestarted(Box<super::account_restart::TeamRestarted>),
    Machine(MachineEvent),
    Cloned { request: u64, result: std::result::Result<Vec<Unwritten>, Failure> },
    Recap(Box<super::RecapEvent>),
    Bot(Box<super::bots::BotEvent>),
    SleepChecked(Box<super::agent_sleep::Checked>),
}

impl AppEvent {
    pub(crate) fn remote_frame(&self) -> bool {
        matches!(self, Self::Machine(MachineEvent::Stream(report)) if matches!(report.event, StreamEvent::Frame(_)))
    }

    pub(crate) fn echoes_a_flood(&self) -> bool {
        matches!(self, Self::Machine(MachineEvent::Stream(_) | MachineEvent::Followed(_)))
    }

    #[cfg(test)]
    pub(crate) fn a_machine_panel_line() -> Self {
        use crate::machines::follow::{self, Followed};
        Self::Machine(MachineEvent::Followed(Followed { id: 1, event: follow::Event::Line("x".into()) }))
    }

    fn flow_name(&self) -> &'static str {
        match self {
            Self::FlowModels(..) => "flow models",
            Self::FlowFetched(..) => "flow fetched",
            _ => "personas fetched",
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Input(_) => "input",
            Self::Queue(_) => "queue prepared",
            Self::Routine(_) => "routine cleanup",
            Self::Output(..) => "output",
            Self::Exited(..) => "exited",
            Self::Worktree(event) => event.name(),
            Self::Issues(event) => event.name(),
            Self::Changes(event) => event.name(),
            Self::Files(event) => event.name(),
            Self::Update(event) => event.name(),
            Self::Search(event) => event.name(),
            Self::QueueResult(event) => event.name(),
            Self::Usage(..) => "usage",
            Self::Breakdown { .. } => "context",
            Self::FlowModels(..) | Self::FlowFetched(..) | Self::PersonasFetched(..) => self.flow_name(),
            Self::RunFiles(..) => "run files",
            Self::RunBranch(..) => "run branch",
            Self::FlowFiles { .. } => "flow files",
            Self::AgentModels { .. } => "agent models",
            Self::LastMessage { .. } | Self::LastMessageSeen { .. } => "last message",
            Self::Awaited { .. } => "pending question",
            Self::Thread { .. } => "messages",
            Self::Ports(_) => "ports",
            Self::Processes(_) => "processes",
            Self::Heavy(_) => "heavy",
            Self::Encoded { .. } => "image encoded",
            Self::Web(_) => "web",
            Self::Tailscale(_) => "tailscale",
            Self::Messenger(event) => event.name(),
            Self::Merged(_) => "merged pull requests",
            Self::Plugin(event) => event.name(),
            Self::Login(..) => "login checked",
            Self::Restarted(_) | Self::TeamRestarted(_) => "conversation moved",
            Self::Machine(_) => "machine",
            Self::Cloned { .. } => "cloned",
            Self::Recap(event) => event.name(),
            Self::Bot(event) => event.name(),
            Self::SleepChecked(_) => "sleep checked",
        }
    }
}

impl From<term::Event> for AppEvent {
    fn from(event: term::Event) -> Self {
        match event {
            term::Event::Output(id, generation, bytes) => Self::Output(id, generation, bytes),
            term::Event::Exited(id, generation) => Self::Exited(id, generation),
        }
    }
}

impl From<web::Event> for AppEvent {
    fn from(event: web::Event) -> Self {
        Self::Web(event)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    pub(super) name: String,
    pub(super) spec: launch::Spec,
    pub(super) accounts: Option<crate::accounts::Accounts>,
}

#[cfg(test)]
mod tests;
