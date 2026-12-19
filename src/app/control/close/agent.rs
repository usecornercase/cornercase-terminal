use crate::app::App;
use crate::app::close_agent::Plan;
use crate::app::control::{Handled, conflict, json};
use crate::control::arrange::{AgentClosing, PaneRef};
use crate::control::contract::Refusal;
use crate::control::{self};
use crate::log;
use crate::project::Hierarchy;

impl App {
    pub(in crate::app::control) fn close_agent_request(&mut self, ask: &control::CloseAgent) -> Handled {
        let plan = self.agent_close_plan(ask.pane)?;
        let mut answer = self.agent_closing(&plan);
        if !ask.check {
            unconfirmed(&plan, ask)?;
            self.close_planned_agent(&plan, ask.keep);
            answer.closed = true;
            answer.closed_agents = self.agents.closed.count(plan.place.1);
            if plan.run.is_some() && !ask.keep {
                answer.warning = Some(format!(
                    "the flow run ended; use agents close --workspace {} or --keep to keep it to reopen",
                    plan.place.1
                ));
            }
        }
        Ok(Some(json(&answer)))
    }

    fn close_planned_agent(&mut self, plan: &Plan, keep: bool) {
        log::info!(
            "control",
            "close agent",
            pane = plan.pane,
            tabs = plan.closing.tabs.len(),
            run = plan.run.is_some(),
            keep = keep
        );
        if keep {
            self.keep_closing_agent(plan);
        }
        self.close_tabs(&plan.closing.tabs);
    }

    fn agent_closing(&self, plan: &Plan) -> AgentClosing {
        AgentClosing {
            pane: plan.pane,
            agent: self.projects.pane_by(plan.pane).and_then(|term| term.agent.agent()).map(str::to_string),
            project: plan.place.0,
            workspace: plan.place.1,
            run: plan.run,
            tabs: plan.closing.tabs.clone(),
            stops: self.pane_refs(&plan.stops),
            keeps: self.pane_refs(&plan.closing.elsewhere),
            closed_agents: self.agents.closed.count(plan.place.1),
            ..AgentClosing::default()
        }
    }

    fn pane_refs(&self, panes: &[u64]) -> Vec<PaneRef> {
        let found = panes.iter().filter_map(|&pane| Some((pane, self.projects.tab_of_pane(pane)?)));
        found
            .map(|(pane, at)| {
                let (project, workspace) = (&self.projects[at.project()], self.projects.workspace(at.workspace()));
                PaneRef {
                    pane,
                    agent: self.projects.pane_by(pane).and_then(|term| term.agent.agent()).map(str::to_string),
                    project: project.id,
                    workspace: workspace.id,
                    tab: self.projects.tab(at).id,
                }
            })
            .collect()
    }
}

fn unconfirmed(plan: &Plan, ask: &control::CloseAgent) -> Result<(), Refusal> {
    let tabs = added(&plan.closing.tabs, ask.tabs.as_deref());
    let stops = added(&plan.stops, ask.stops.as_deref());
    let named: Vec<String> = [named("close tab", "close tabs", &tabs), named("stop pane", "stop panes", &stops)]
        .into_iter()
        .flatten()
        .collect();
    if named.is_empty() {
        return Ok(());
    }
    let (were, pane) = (if tabs.len() + stops.len() == 1 { "was" } else { "were" }, plan.pane);
    Err(conflict(format!(
        "closing pane {pane} would now also {}, which {were} not confirmed; nothing was closed: \
         check again with `cornercase close --agent --pane {pane} --check`",
        named.join(" and ")
    )))
}

fn added(now: &[u64], confirmed: Option<&[u64]>) -> Vec<u64> {
    confirmed.map(|confirmed| now.iter().copied().filter(|id| !confirmed.contains(id)).collect()).unwrap_or_default()
}

fn named(one: &str, several: &str, ids: &[u64]) -> Option<String> {
    let listed = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
    match ids.len() {
        0 => None,
        1 => Some(format!("{one} {listed}")),
        _ => Some(format!("{several} {listed}")),
    }
}
