use std::collections::BTreeMap;

use super::flow_accounts;
use crate::app::App;
use crate::app::issues_dialog::run_on::lacking;
use crate::app::machine_links::checks::Checked;
use crate::app::overlay::Overlay;
use crate::control::FlowRun;
use crate::flows::Flow;
use crate::flows::start::{Start, There};
use crate::flows::store::Listing;
use crate::log;
use crate::machines::run_on::{self, RunOn, Target};
use crate::machines::send::Send;
use crate::project::Hierarchy;

pub(in crate::app) struct Run {
    pub(in crate::app) flow: Box<Flow>,
    pub(in crate::app) task: String,
    pub(in crate::app) branch: String,
    pub(in crate::app) workspace: Option<String>,
    pub(in crate::app) accounts: BTreeMap<String, String>,
}

impl App {
    pub(in crate::app) fn start_flow_run_on_chosen(&mut self) {
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        if start.machine().is_some() {
            self.start_flow_on_machine();
        } else {
            self.start_flow_back_here(start.project);
        }
    }

    pub(in crate::app) fn start_flow_on_machine(&mut self) {
        let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay else { return };
        let Some(target) = start.machine().cloned() else { return };
        start.set_listing(Listing::default(), None);
        start.accounts = Vec::new();
        let project = start.project;
        let there = self.project_there(target.link, project).map(|there| there.id);
        self.recheck_machine(&target.name, there);
        self.follow_start_flow_run_on();
    }

    fn start_flow_needs(&self, start: &Start, project: u64) -> u64 {
        let Some(saved) = start.selected() else { return self.config.default_memory() };
        self.flow_needs(project, &saved.flow.name)
            .unwrap_or_else(|_| saved.flow.memory_needed().unwrap_or_else(|| self.config.default_memory()))
    }

    fn start_flow_auto_moved(&mut self, run_on: Option<RunOn>) {
        if let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay {
            start.run_on = run_on;
            start.machine_moved();
        }
        self.start_flow_run_on_chosen();
    }

    fn start_flow_back_here(&mut self, project: u64) {
        let Some(at) = self.projects.project_index(project) else { return };
        let listing = self.flow_listing(Some(&self.projects[at].path));
        let accounts = self.account_choices().map(|choices| flow_accounts(&choices)).unwrap_or_default();
        let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay else { return };
        start.set_listing(listing, None);
        start.accounts = accounts;
        self.follow_start_tight();
    }

    pub(in crate::app) fn follow_start_flow_run_on(&mut self) {
        self.read_start_flow_run_on();
        self.follow_start_tight();
    }

    fn read_start_flow_run_on(&mut self) {
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        let project = start.project;
        let mut run_on = RunOn::kept(self.run_on_for(project), start.run_on.as_ref());
        let needs = self.start_flow_needs(start, project);
        let chose = run_on.as_ref().and_then(|run_on| self.auto_choice(run_on, project, needs));
        if chose.is_some_and(|chose| run_on.as_mut().is_some_and(|run_on| run_on.settle_auto(chose))) {
            return self.start_flow_auto_moved(run_on);
        }
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        let target = run_on.as_ref().and_then(RunOn::machine).cloned();
        let read = target.map(|target| self.read_there(start, &target));
        let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay else { return };
        start.run_on = run_on;
        let Some(Read { there, listing, accounts }) = read else { return };
        start.there = Some(there);
        if let Some(listing) = listing {
            start.set_listing(listing, None);
        }
        if let Some(accounts) = accounts {
            start.read_accounts_there(accounts);
        }
    }

    fn read_there(&self, start: &Start, target: &Target) -> Read {
        let era = self.held_by(target.link).map_or(0, |held| held.era);
        let was = start.there().filter(|was| was.era == era).cloned().unwrap_or_default();
        let id = self.project_there(target.link, start.project).map(|there| there.id);
        let listed = was.listed && was.project == id;
        let (listing, unlisted) = taken(id.filter(|_| !listed).map(|id| self.flows_there(&target.name, id)));
        let (accounts, unaccounted) = taken((!was.accounted).then(|| self.flow_accounts_there(&target.name)));
        let asked = start.asked.as_ref().zip(id).map(|((_, source), id)| self.tracker_there(&target.name, id, source));
        let pending = matches!(asked, Some(Checked::Waiting));
        let tracker = asked.and_then(lacking);
        let there = There {
            place: self.where_there(target.link, start.project, true),
            cloned: id.is_some(),
            listed: listed || listing.is_some(),
            accounted: was.accounted || accounts.is_some(),
            tracked: !pending,
            lacking: tracker.or(unlisted).or(unaccounted),
            project: id,
            era,
        };
        Read { there, listing, accounts }
    }

    pub(in crate::app) fn start_flow_clone(&mut self) {
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        let Some(target) = start.machine().cloned() else { return };
        let project = start.project;
        self.open_clone_on_machine(&target, project);
    }

    pub(in crate::app) fn start_flow_there(&mut self, run: Run) {
        let Some(Overlay::StartFlow { start, .. }) = &self.overlay else { return };
        let Some(target) = start.machine().cloned() else { return };
        if self.still_cloning(target.link, start.project) {
            return;
        }
        let Some(id) = self.project_there(target.link, start.project).map(|there| there.id) else {
            log::info!("flows", "project not on the machine", name = target.name);
            if let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay {
                start.notice = Some(run_on::not_there(&target.name));
            }
            return;
        };
        let (issue, source) = start.asked.clone().unzip();
        log::info!("flows", "start on a machine", name = target.name, project = id);
        let flow = FlowRun {
            name: run.flow.name,
            prompt: run.task,
            worktree: Some(run.branch),
            project: Some(id),
            issue,
            source,
            workspace_name: run.workspace,
            accounts: run.accounts,
            ..FlowRun::default()
        };
        let sent = self.send_from_dialog(&target, Send::FlowRun(flow));
        let Some(Overlay::StartFlow { start, .. }) = &mut self.overlay else { return };
        match sent {
            Ok(()) => start.waiting = true,
            Err(why) => start.notice = Some(why),
        }
    }
}

struct Read {
    there: There,
    listing: Option<Listing>,
    accounts: Option<Vec<crate::accounts::AgentAccounts>>,
}

fn taken<T>(checked: Option<Checked<T>>) -> (Option<T>, Option<String>) {
    match checked {
        Some(Checked::Read(read)) => (Some(read), None),
        Some(Checked::Failed(why)) => (None, Some(why)),
        Some(Checked::Waiting) | None => (None, None),
    }
}
