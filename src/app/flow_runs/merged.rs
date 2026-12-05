use std::path::PathBuf;
use std::time::Instant;

use self::said::{Outcome, TreeFreed, builds_said, cut_said};
use crate::app::App;
use crate::app::closed_agents::{Plan, closed_and, closed_words, reopen_hint};
use crate::app::control::worktrees::Freeing;
use crate::app::event::AppEvent;
use crate::app::notifications::{Message, MessageKind};
use crate::app::toast::{Toast, Undo};
use crate::app::worktrees::WorktreeEvent;
use crate::control::contract::Refusal;
use crate::error::Result;
use crate::flows::run::{Run, free_due};
use crate::log::{self, Job, Level};
use crate::project::{Hierarchy, WorkspaceAt};
use crate::ui;

mod said;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Patience {
    Quiet,
    Overdue,
}

#[derive(Debug)]
pub(crate) struct BuildsToFree {
    workspace: u64,
    tabs: Vec<u64>,
    agents: Vec<u64>,
    merged: String,
    cut: usize,
    trees: Vec<(Option<String>, PathBuf)>,
    closed: Instant,
}

#[derive(Debug)]
pub(crate) struct MergedBuilds {
    entry: BuildsToFree,
    keys: Vec<u64>,
    result: Result<Vec<TreeFreed>>,
}

impl App {
    pub(in crate::app) fn close_merged_runs(&mut self, now: Instant) {
        let ids: Vec<u64> = self.runs.all().iter().map(|run| run.id).collect();
        for id in ids {
            let patience = self.patience(id, now);
            let plan = self.ready_to_close(id, patience, now);
            let due = self.runs.run_mut(id).is_some_and(|run| run.close_due(plan.is_some(), now));
            if let Some(plan) = plan.filter(|_| due || patience == Patience::Overdue) {
                self.close_merged(id, &plan, now);
            }
        }
        self.free_merged_builds(now);
    }

    fn patience(&mut self, id: u64, now: Instant) -> Patience {
        let Some(run) = self.runs.get(id) else { return Patience::Quiet };
        let pull = self.pull_request(run.workspace).cloned();
        let typed = run.members.iter().filter_map(|member| self.projects.pane_by(member.pane)?.typing.at).max();
        let overdue = self.runs.run_mut(id).is_some_and(|run| run.overdue(pull.as_ref(), typed, now));
        if overdue { Patience::Overdue } else { Patience::Quiet }
    }

    fn ready_to_close(&self, id: u64, patience: Patience, now: Instant) -> Option<Plan> {
        let run = self.runs.get(id)?;
        let wake_pending = !run.due().is_empty() || self.runs.waking(id);
        let waiting = patience == Patience::Quiet && wake_pending;
        if !run.close_when_merged || waiting || self.cleaning_up(run.workspace) {
            return None;
        }
        if !run.merged(self.pull_request(run.workspace)) {
            return None;
        }
        let plan = self.agents_close_plan(run.workspace).ok()?;
        let team_only = plan.fresh.iter().all(|pane| run.role_of(*pane).is_some());
        let own = |pane: &u64| patience == Patience::Overdue && run.role_of(*pane).is_some();
        let calm = plan.cut.iter().all(own) && plan.others.is_empty() && team_only;
        (calm && !plan.agents.iter().any(|pane| self.pane_holds(run, *pane, patience, now))).then_some(plan)
    }

    fn pane_holds(&self, run: &Run, pane: u64, patience: Patience, now: Instant) -> bool {
        let launching = self.agents.launches.of_pane(pane).next().is_some();
        if patience == Patience::Overdue && run.role_of(pane).is_some() {
            return launching;
        }
        let working = self.projects.pane_by(pane).is_some_and(|term| self.holds_restart(term, now));
        working || self.person_holds(pane, now) || launching
    }

    fn close_merged(&mut self, id: u64, plan: &Plan, now: Instant) {
        let Some(at) = self.projects.workspace_index(plan.place.1) else { return };
        let merged = format!("{} merged in {}", self.pull_noun_of(at.project()), self.projects.workspace(at).label());
        let mut free = false;
        if let Some(run) = self.runs.run_mut(id) {
            free = run.free_builds;
            run.close_when_merged = false;
            run.free_builds = false;
        }
        log::info!(
            "flow",
            "agents closed after the merge",
            workspace = plan.place.1,
            run = id,
            agents = plan.agents.len(),
            cut = plan.cut.len(),
            fresh = plan.fresh.len(),
            free_builds = free
        );
        if free {
            return self.close_to_free(at, plan, merged, now);
        }
        let cut = cut_said(plan.cut.len(), None);
        let said = format!("{merged}: {}", closed_words(plan.agents.len(), cut.as_deref()));
        self.close_agents_saying(plan, format!("{said}{}", reopen_hint(plan.agents.len())));
        let panes = plan.agents.clone();
        self.publish_message(Message {
            kind: MessageKind::FlowMerged { failed: false },
            text: said,
            workspace: Some(plan.place.1),
            panes,
            run: None,
            role: None,
        });
    }

    fn close_to_free(&mut self, at: WorkspaceAt, plan: &Plan, merged: String, closed: Instant) {
        let workspace = self.projects.workspace(at);
        let own = workspace.worktree.then(|| (None, workspace.path.clone()));
        let roles = workspace.role_worktrees.iter().map(|tree| (Some(tree.role.clone()), tree.path.clone()));
        let trees = own.into_iter().chain(roles).collect();
        let cut = cut_said(plan.cut.len(), Some("freeing the builds"));
        let said = format!("{merged}: {}", closed_and(plan.agents.len(), cut.as_deref()));
        self.close_agents_saying(plan, said);
        let (workspace, tabs, agents) = (plan.place.1, plan.tabs.clone(), plan.agents.clone());
        let cut = plan.cut.len();
        self.runs.wait_to_free(BuildsToFree { workspace, tabs, agents, merged, cut, trees, closed });
    }

    fn free_merged_builds(&mut self, now: Instant) {
        let projects = &self.projects;
        let due = self.runs.due_frees(|entry| {
            let gone = entry.tabs.iter().all(|tab| projects.tab_index(*tab).is_none());
            free_due(entry.closed, now, gone)
        });
        for entry in due {
            self.start_free(entry);
        }
    }

    fn start_free(&mut self, entry: BuildsToFree) {
        let (claims, keys) = self.claim_frees(entry.trees.iter().map(|(_, path)| path.as_path()), false);
        let targets: Vec<_> =
            entry.trees.iter().zip(claims).map(|((role, path), claim)| (role.clone(), path.clone(), claim)).collect();
        let job = Job::new(Level::Info, "flow", "free builds after the merge")
            .with("workspace", entry.workspace)
            .with("worktrees", entry.trees.len());
        self.spawn_job(
            job,
            move || Ok(targets.into_iter().map(freed_tree).collect::<Vec<_>>()),
            move |result, _| {
                let done = MergedBuilds { entry, keys, result };
                Some(AppEvent::Worktree(WorktreeEvent::MergedBuilds(Box::new(done))))
            },
        );
    }

    pub(in crate::app) fn merged_builds_freed(&mut self, done: MergedBuilds) {
        let MergedBuilds { entry, keys, result } = done;
        self.end_frees(&keys);
        let (clause, failed) = match &result {
            Ok(trees) => builds_said(trees),
            Err(e) => (format!("could not free the builds: {e}"), true),
        };
        let count = entry.agents.len();
        let cut = cut_said(entry.cut, Some(&clause));
        let text = format!("{}: {}", entry.merged, closed_words(count, cut.as_deref()));
        let mut toast = Toast::new(
            format!("{text}{}", reopen_hint(count)),
            if failed { ui::ToastIcon::Bug } else { ui::ToastIcon::Check },
        );
        if self.agents.closed.has_run(entry.workspace) {
            toast.undo = Some(Undo::Agents(entry.workspace));
        }
        self.messages.toast = Some(toast);
        log::info!("flow", "builds freed after the merge", workspace = entry.workspace, failed = failed);
        let (workspace, panes) = (Some(entry.workspace), entry.agents);
        self.publish_message(Message {
            kind: MessageKind::FlowMerged { failed },
            text,
            workspace,
            panes,
            run: None,
            role: None,
        });
    }
}

fn freed_tree((role, path, target): (Option<String>, PathBuf, std::result::Result<Freeing, Refusal>)) -> TreeFreed {
    let outcome = match target.map_err(|refusal| refusal.message) {
        Err(message) => Outcome::Failed(message),
        Ok(freeing) => match freeing.unless_risky() {
            Ok(Ok(freed)) => Outcome::Freed(freed),
            Ok(Err(risky)) => Outcome::Kept(risky),
            Err(e) => Outcome::Failed(e.to_string()),
        },
    };
    TreeFreed { role, path, outcome }
}
