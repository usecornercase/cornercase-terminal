use std::collections::BTreeMap;
use std::time::Instant;

use ratatui::layout::Rect;
use serde_json::{Value, json};

use crate::app::App;
use crate::app::control::{Handled, malformed, none};
use crate::app::flow_runs::{Starting, Tight};
use crate::control::contract::Refusal;
use crate::control::{FlowRun, QueueAdd};
use crate::log;
use crate::machines::HERE;
use crate::machines::memory::Short;
use crate::project::Hierarchy;

pub(super) fn refuse_mix(run: &FlowRun) -> Result<(), Refusal> {
    let refused = [
        (run.machine.is_some(), "`machine`: to wait for a machine's room use `queue add --when free --machine`"),
        (run.ignore_memory, "`ignore_memory`: one waits for room, the other starts without it"),
        (run.focus, "`focus`: a queued run starts without moving the window"),
        (run.close_when_merged, "`close_when_merged`: the queue does not keep it"),
        (run.folded, "`folded`: the queue does not keep it"),
    ];
    let wrong = refused.iter().find(|(given, _)| run.when_free && *given);
    wrong.map_or(Ok(()), |(_, why)| Err(malformed(format!("`when_free` does not go with {why}"))))
}

fn warning(short: &Short) -> String {
    let sentence = short.sentence(HERE);
    format!("{sentence}; it starts anyway: --when-free waits for room, --ignore-memory skips this check")
}

impl App {
    pub(in crate::app::control) fn run_here(
        &mut self,
        client: u64,
        project: u64,
        starting: Starting,
        (area, now): (Rect, Instant),
    ) -> Handled {
        let (tight, short) = (starting.tight, self.short_here(&starting.flow, now));
        if tight == Tight::Queue
            && let Some(reason) = self.waits_here(short.as_ref())
        {
            let id = self.queue_run(project, starting, area)?;
            return Ok(Some(json!({ "queued": id, "reason": reason })));
        }
        let handled = self.run_flow(Some(client), project, starting, area)?;
        if let Some(short) = short.filter(|_| tight == Tight::Warn) {
            log::info!("flow", "starts without room", needs = short.needs, free = short.free);
            self.clients.requests.warned.insert(client, warning(&short));
        }
        Ok(handled)
    }

    fn waits_here(&self, short: Option<&Short>) -> Option<String> {
        let ahead = self.panels.queued.queue().waiting().first().copied();
        short
            .map(|short| short.sentence(HERE))
            .or_else(|| ahead.map(|id| format!("queued agent {id} is already waiting for room")))
    }

    pub(in crate::app) fn queue_run(
        &mut self,
        project: u64,
        mut starting: Starting,
        area: Rect,
    ) -> Result<u64, Refusal> {
        let p = self.projects.project_index(project).ok_or_else(|| none("project", project))?;
        starting.branch = starting.branch.trim().to_string();
        self.run_refusal(p, &starting)?;
        let worktree = Some(starting.branch.clone()).filter(|branch| !branch.is_empty());
        if worktree.is_some() {
            self.flow_branch(p, project, &starting)?;
        }
        self.set_queue_area(area);
        let add = QueueAdd {
            zone: self.window_zone(),
            when: Some("free".into()),
            machine: Some(HERE.into()),
            accounts: self.queued_accounts(&starting),
            flow: Some(starting.flow.name),
            project: Some(project),
            prompt: Some(starting.task),
            worktree,
            label: starting.name.clone(),
            workspace_name: starting.name,
            fresh: starting.fresh,
            ..QueueAdd::default()
        };
        let answer = self.add_queue_request(None, None, None, &add)?;
        let id = answer.as_ref().and_then(|answer| answer.get("id")).and_then(Value::as_u64);
        id.ok_or_else(|| "the run could not be queued".into())
    }

    fn queued_accounts(&self, starting: &Starting) -> BTreeMap<String, String> {
        let flow = &starting.flow;
        let team = |kind: &str| std::iter::once(&flow.orchestrator).chain(&flow.roles).any(|role| role.agent == kind);
        let selected = self.config.selected_accounts().keys().filter(|kind| team(kind));
        let own_login: BTreeMap<String, String> = selected.map(|kind| (kind.clone(), String::new())).collect();
        own_login.into_iter().chain(starting.accounts.chosen()).collect()
    }
}
