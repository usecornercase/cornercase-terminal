use std::collections::BTreeMap;

use super::feed::no_run;
use crate::agents::Known;
use crate::app::App;
use crate::app::account_restart::{Asked, Seats, TeamChange, TeamOutcome};
use crate::app::control::accounts::provider;
use crate::app::control::{Handled, Pending, Stage, conflict, json, malformed, none};
use crate::app::flow_runs::closed_run_says;
use crate::control::contract::Refusal;
use crate::control::{Done, FlowAccount, FlowAccountSet, SkippedPane};
use crate::flows::run::Run;
use crate::log;
use crate::project::Hierarchy;

const NAME_ONE: &str = "name at least one agent and its account, such as {\"claude\": \"personal\"}";

fn state(asked: &[Asked]) -> &'static str {
    if asked.contains(&Asked::Waiting) {
        "waiting"
    } else if asked.contains(&Asked::Cancelled) {
        "cancelled"
    } else {
        "unchanged"
    }
}

fn fill(set: &mut FlowAccountSet, seats: Seats) {
    set.skipped = seats.skipped.into_iter().map(|(pane, why)| SkippedPane { pane, why }).collect();
    set.cut = seats.cut;
    set.fresh = seats.fresh;
}

impl App {
    pub(in crate::app::control) fn flow_account_request(
        &mut self,
        client: u64,
        caller: Option<u64>,
        ask: &FlowAccount,
    ) -> Handled {
        let id = self.flow_account_run(caller, ask)?;
        let kinds = self.flow_account_kinds(id, ask)?;
        if let Some((run, role)) = caller.and_then(|pane| self.runs.seat(pane)).filter(|(run, _)| run.id == id) {
            let pane = caller.unwrap_or_default();
            return Err(conflict(format!(
                "pane {pane} is the {role} of run {}: an agent of the team cannot change its team's account, since \
                 it would restart itself; ask from outside the run",
                run.id
            )));
        }
        for (kind, to) in &kinds {
            self.check_team_account(id, *kind, to).map_err(conflict)?;
        }
        let mut asked = Vec::new();
        for (kind, to) in &kinds {
            asked.push(self.ask_team_account(id, *kind, to).map_err(conflict)?);
        }
        log::info!("flow", "account change asked", run = id, agents = kinds.len(), now = ask.now);
        if !ask.now || !asked.contains(&Asked::Waiting) {
            return Ok(Some(json(&self.flow_account_answer(id, ask, state(&asked)))));
        }
        let key = self.clients.requests.key();
        if let Some(change) = self.agents.restarts.team_mut(id) {
            change.requests.push(key);
        }
        let pending =
            Pending { client: Some(client), key, timeout: None, done: Done::default(), stage: Stage::Reading };
        self.clients.requests.pending.push(pending);
        if let Err(e) = self.restart_team(id) {
            log::warning!("flow", "could not restart a team", run = id, error = e);
            self.end_team_change(id, &e);
        }
        Ok(None)
    }

    fn flow_account_run(&self, caller: Option<u64>, ask: &FlowAccount) -> Result<u64, Refusal> {
        if let Some(id) = ask.run {
            let run = self.runs.get(id).ok_or_else(|| none("run", id))?;
            if ask.workspace.is_some_and(|workspace| workspace != run.workspace) {
                return Err(malformed(format!("run {id} is not in workspace {}", ask.workspace.unwrap_or_default())));
            }
            return Ok(id);
        }
        let workspace = self.flow_workspace(caller, ask.workspace)?;
        if self.agents.closed.has_run(workspace) {
            return Err(conflict(closed_run_says(workspace, "reopen them first")));
        }
        self.run_of(workspace).map(|run| run.id).ok_or_else(|| no_run(workspace))
    }

    fn flow_account_kinds(&mut self, id: u64, ask: &FlowAccount) -> Result<Vec<(Known, String)>, Refusal> {
        if ask.accounts.is_empty() {
            return Err(malformed(NAME_ONE));
        }
        self.relist_accounts();
        let run = self.runs.get(id).ok_or_else(|| none("run", id))?;
        let team = self.team_kinds(run);
        let mut kinds = Vec::new();
        for (agent, account) in &ask.accounts {
            let kind = provider(agent)?;
            self.known_account(kind, account)?;
            if !team.contains(&kind) {
                return Err(conflict(format!("the team of run {id} has no {agent} role that can change accounts")));
            }
            kinds.push((kind, account.clone()));
        }
        Ok(kinds)
    }

    fn flow_account_set(&self, run: &Run, accounts: BTreeMap<String, String>) -> FlowAccountSet {
        let project = self.projects.workspace_index(run.workspace).map(|at| self.projects[at.project()].id);
        FlowAccountSet {
            run: run.id,
            project: project.unwrap_or_default(),
            workspace: run.workspace,
            accounts,
            ..FlowAccountSet::default()
        }
    }

    fn flow_account_answer(&self, id: u64, ask: &FlowAccount, state: &str) -> FlowAccountSet {
        let Some(run) = self.runs.get(id) else { return FlowAccountSet::default() };
        let mut set = self.flow_account_set(run, ask.accounts.clone());
        set.state = state.to_string();
        set.changed = state != "unchanged";
        if let Ok(plan) = self.team_plan(id) {
            fill(&mut set, plan.seats);
        }
        set
    }

    pub(in crate::app) fn flow_account_answered(
        &mut self,
        id: u64,
        change: &TeamChange,
        outcome: &Result<TeamOutcome, String>,
    ) {
        let accounts = change.to.iter().map(|(kind, to)| (kind.name().to_string(), to.clone())).collect();
        let mut set = match self.runs.get(id) {
            Some(run) => self.flow_account_set(run, accounts),
            None => FlowAccountSet { run: id, accounts, ..FlowAccountSet::default() },
        };
        let reply = match outcome {
            Ok(outcome) => {
                set.state = "restarted".to_string();
                set.changed = true;
                set.restarted.clone_from(&outcome.restarted);
                fill(&mut set, outcome.seats.clone());
                Ok(json(&set))
            }
            Err(why) => Err(conflict(why.clone())),
        };
        for key in &change.requests {
            if let Some(pending) = self.clients.requests.take(*key) {
                self.refuse_or_answer(pending.client, reply.clone());
            }
        }
    }
}
