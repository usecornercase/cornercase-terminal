use std::time::Instant;

use super::{Asker, Handled, Pending, Stage, conflict, json, none};
use crate::app::App;
use crate::app::agent_sleep::{Origin, Slept};
use crate::control::contract::Refusal;
use crate::control::{AgentsSlept, AgentsWoken, Done, SkippedPane, SleepTargets};
use crate::project::Hierarchy;
use crate::term::Term;

impl App {
    pub(in crate::app::control) fn agents_sleep_request(
        &mut self,
        client: u64,
        asker: Asker,
        ask: &SleepTargets,
    ) -> Handled {
        let panes = self.sleep_targets(asker, ask, false)?;
        let key = self.clients.requests.key();
        let pending =
            Pending { client: Some(client), key, timeout: None, done: Done::default(), stage: Stage::Reading };
        self.clients.requests.pending.push(pending);
        self.ask_sleep(panes, Origin::Request(key, ask.panes.len() == 1), Instant::now());
        Ok(None)
    }

    pub(in crate::app) fn agents_slept(&mut self, key: u64, one: bool, slept: Slept) {
        let Some(pending) = self.clients.requests.take(key) else { return };
        let reply = match (one, slept.asleep.as_slice(), slept.skipped.as_slice()) {
            (true, [], [(pane, why)]) => Err(conflict(format!("pane {pane}: {why}"))),
            _ => Ok(json(&AgentsSlept { asleep: slept.asleep, skipped: skipped(slept.skipped) })),
        };
        self.refuse_or_answer(pending.client, reply);
    }

    pub(in crate::app::control) fn agents_wake_request(&mut self, asker: Asker, ask: &SleepTargets) -> Handled {
        let now = Instant::now();
        let mut woken = AgentsWoken::default();
        for pane in self.sleep_targets(asker, ask, true)? {
            match self.wake_pane(pane, now) {
                Ok(()) => woken.waking.push(pane),
                Err(why) => woken.skipped.push(SkippedPane { pane, why }),
            }
        }
        if let ([pane], [], [refused]) = (ask.panes.as_slice(), woken.waking.as_slice(), woken.skipped.as_slice()) {
            return Err(conflict(format!("pane {pane}: {}", refused.why)));
        }
        Ok(Some(json(&woken)))
    }

    fn sleep_targets(&self, asker: Asker, ask: &SleepTargets, asleep: bool) -> Result<Vec<u64>, Refusal> {
        if !ask.panes.is_empty() {
            if let Some(&pane) = ask.panes.iter().find(|&&pane| self.projects.tab_of_pane(pane).is_none()) {
                return Err(none("pane", pane));
            }
            return Ok(unique(&ask.panes));
        }
        let terms: Vec<&Term> = if let Some(tab) = ask.tab {
            let at = self.projects.tab_index(tab).ok_or_else(|| none("tab", tab))?;
            self.projects.tab(at).panes.iter().collect()
        } else {
            let workspace = self.closed_target(asker, ask.workspace)?;
            let at = self.projects.workspace_index(workspace).ok_or_else(|| none("workspace", workspace))?;
            self.projects.workspace(at).terms().collect()
        };
        let agents = terms.into_iter().filter(|term| term.agent.status().is_some() && term.asleep() == asleep);
        Ok(agents.map(|term| term.id).collect())
    }
}

fn unique(panes: &[u64]) -> Vec<u64> {
    panes.iter().enumerate().filter(|&(i, pane)| !panes[..i].contains(pane)).map(|(_, &pane)| pane).collect()
}

fn skipped(panes: Vec<(u64, String)>) -> Vec<SkippedPane> {
    panes.into_iter().map(|(pane, why)| SkippedPane { pane, why }).collect()
}
