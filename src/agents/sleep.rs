use std::time::Duration;

use super::activity::Status;
use super::opencode;

mod others;

pub(crate) use self::others::{Others, Watch, read as read_others};

pub(crate) const GAP: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    Hand,
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Listening {
    Pane(u16),
    Worktree(u16),
}

#[expect(clippy::struct_excessive_bools, reason = "each flag is one point of the list of what never sleeps")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) asleep: bool,
    pub(crate) status: Option<Status>,
    pub(crate) unread: bool,
    pub(crate) starting: bool,
    pub(crate) compacting: bool,
    pub(crate) dialog: bool,
    pub(crate) on_screen: bool,
    pub(crate) background_shell: bool,
    pub(crate) subagents: bool,
    pub(crate) listening: Option<Listening>,
    pub(crate) others: Option<Others>,
    pub(crate) scheduled: bool,
    pub(crate) draft: bool,
    pub(crate) sending: bool,
    pub(crate) resumes: bool,
    pub(crate) orchestrator: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Asleep,
    NoAgent,
    Unread,
    Starting,
    Working,
    Compacting,
    Waiting,
    Dialog,
    OnScreen,
    BackgroundShell,
    Subagents,
    Listening(Listening),
    Others(Others),
    Unchecked,
    Gone,
    Changed,
    Scheduled,
    Draft,
    Sending,
    CannotResume,
    Orchestrator,
}

impl Stop {
    pub(crate) fn why(self, agent: &str) -> String {
        match self {
            Self::Asleep => "is already asleep".into(),
            Self::NoAgent => "runs no agent".into(),
            Self::Unread => "cornercase cannot read its status".into(),
            Self::Starting => "its agent is being started or resumed".into(),
            Self::Working => "is working".into(),
            Self::Compacting => "is compacting its conversation".into(),
            Self::Waiting => "waits for an answer".into(),
            Self::Dialog => "shows a dialog".into(),
            Self::OnScreen => "is on screen: go to another tab first".into(),
            Self::BackgroundShell => "has a command running in the background".into(),
            Self::Subagents => "has subagents at work".into(),
            Self::Listening(Listening::Pane(port)) => format!("a program it started listens on port {port}"),
            Self::Listening(Listening::Worktree(port)) => format!("a program in its worktree listens on port {port}"),
            Self::Others(Others::Beside) => "its shell runs something besides the agent".into(),
            Self::Others(Others::Late) => "runs a program it started after it began".into(),
            Self::Others(Others::Unread) => "cornercase cannot read its processes".into(),
            Self::Unchecked => "cornercase could not check its ports and processes".into(),
            Self::Gone => "is gone".into(),
            Self::Changed => "changed while it was checked".into(),
            Self::Scheduled => "has a scheduled task that would not run".into(),
            Self::Draft => "holds a draft".into(),
            Self::Sending => "a message is on its way to it".into(),
            Self::CannotResume if agent == opencode::NAME => "opencode cannot resume a conversation".into(),
            Self::CannotResume => "its conversation cannot be resumed".into(),
            Self::Orchestrator => "is the orchestrator of a run that has not ended".into(),
        }
    }
}

type Check = fn(&Facts, Asked) -> Option<Stop>;

const CHECKS: [Check; 18] = [
    |f, _| f.asleep.then_some(Stop::Asleep),
    |f, _| (f.status.is_none() && !f.unread && !f.starting).then_some(Stop::NoAgent),
    |f, _| f.unread.then_some(Stop::Unread),
    |f, _| f.starting.then_some(Stop::Starting),
    |f, _| {
        (f.status == Some(Status::Working) && !f.compacting && !f.background_shell && !f.subagents)
            .then_some(Stop::Working)
    },
    |f, _| f.compacting.then_some(Stop::Compacting),
    |f, _| (f.status == Some(Status::Waiting)).then_some(Stop::Waiting),
    |f, _| f.dialog.then_some(Stop::Dialog),
    |f, _| f.on_screen.then_some(Stop::OnScreen),
    |f, _| f.background_shell.then_some(Stop::BackgroundShell),
    |f, _| f.subagents.then_some(Stop::Subagents),
    |f, _| f.listening.map(Stop::Listening),
    |f, _| f.others.map(Stop::Others),
    |f, _| f.scheduled.then_some(Stop::Scheduled),
    |f, _| f.draft.then_some(Stop::Draft),
    |f, _| f.sending.then_some(Stop::Sending),
    |f, _| (!f.resumes).then_some(Stop::CannotResume),
    |f, asked| (asked == Asked::Idle && f.orchestrator).then_some(Stop::Orchestrator),
];

pub(crate) fn sees_background(agent: &str) -> bool {
    agent == super::claude::NAME || agent == super::copilot::NAME
}

pub(crate) fn decide(facts: &Facts, asked: Asked) -> Result<(), Stop> {
    CHECKS.iter().find_map(|check| check(facts, asked)).map_or(Ok(()), Err)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Rest(Duration);

impl Rest {
    pub(crate) fn tick(&mut self, resting: bool, elapsed: Duration) {
        if !resting {
            self.0 = Duration::ZERO;
        } else if elapsed <= GAP {
            self.0 += elapsed;
        }
    }

    pub(crate) fn past(self, after: Duration) -> bool {
        self.0 >= after
    }
}

#[cfg(test)]
mod tests;
