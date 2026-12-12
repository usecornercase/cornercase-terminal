use std::time::{Instant, SystemTime};

use super::Scan;
use crate::agents::sleep::{Facts, Listening};
use crate::agents::{self, AgentState};
use crate::app::App;
use crate::flows::ORCHESTRATOR;
use crate::git::worktree::setup;
use crate::ports::Port;
use crate::project::Hierarchy;
use crate::term::Term;

impl App {
    pub(in crate::app) fn sleep_facts(&self, pane: u64, scan: Option<&Scan>, now: Instant) -> Option<Facts> {
        let term = self.projects.pane_by(pane)?;
        let status = term.agent.status();
        let asleep = term.asleep();
        Some(Facts {
            asleep,
            status,
            unread: !asleep && status.is_none() && agents::detect(&self.config, &term.foreground_args()).is_some(),
            starting: self.starting(term, now),
            compacting: self.compacting(pane),
            dialog: !asleep && (term.dialog() || term.survey()),
            on_screen: self.projects.tab_with_pane(pane).is_some_and(|(_, tab)| self.seen_tabs().contains(&tab.id)),
            background_shell: term.agent.background_shell(),
            subagents: term.agent.waits_on_subagents() || term.context.subagents() > 0,
            listening: scan.and_then(|scan| self.listening(pane, &scan.ports)),
            others: scan.and_then(|scan| scan.others(pane)),
            scheduled: term.context.scheduled(SystemTime::now()),
            draft: term.draft(now) || term.typing.recent(now, self.clients.typing_holds),
            sending: self.held_sends(pane) > 0 || self.sending(pane) || self.sends_to(pane),
            resumes: term.resume.as_ref().is_some_and(|agent| self.wake_line(pane, agent).is_some()),
            orchestrator: self.runs.seat(pane).is_some_and(|(run, role)| role == ORCHESTRATOR && run.ended.is_none()),
        })
    }

    fn starting(&self, term: &Term, now: Instant) -> bool {
        let pane = term.id;
        self.agents.launches.of_pane(pane).any(|launch| launch.kind() != "enter")
            || term.resuming.is_some_and(|until| now < until)
            || self.agents.sleeps.waking(pane)
            || self.resume_holds(pane)
            || self.restart_waiting(pane).is_some()
            || self.team_restart_holds(pane).is_some()
            || self.agents.closed.closing(pane)
            || term.setup.as_ref().is_some_and(setup::Pane::running)
    }

    fn listening(&self, pane: u64, ports: &[Port]) -> Option<Listening> {
        if let Some(port) = ports.iter().find(|port| port.place.pane == Some(pane)) {
            return Some(Listening::Pane(port.number));
        }
        let workspace = self.projects.tab_of_pane(pane).map(|at| self.projects.workspace(at.workspace()).id)?;
        let theirs = |port: &&Port| port.place.pane.is_none() && port.place.workspace == Some(workspace);
        ports.iter().find(theirs).map(|port| Listening::Worktree(port.number))
    }

    pub(in crate::app) fn wake_line(&self, pane: u64, agent: &AgentState) -> Option<String> {
        match self.runs.seat(pane) {
            Some((run, role)) => self.resume_line(Some(run.flow.role(role)?), agent, run.dir.as_deref()),
            None => agents::resume_line(&self.config, agent),
        }
    }
}
