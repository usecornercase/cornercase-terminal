use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use super::{Handled, json, none};
use crate::agents::activity::Status;
use crate::agents::awake;
use crate::app::App;
use crate::app::changes_panel::streams::Counted;
use crate::app::hierarchy::RunningPanes;
use crate::control::{
    self, AppState, CheckInfo, ConfigInfo, Done, GroupInfo, KeepAwake, LayerInfo, PaneInfo, ProjectInfo,
    PullRequestInfo, RemoteInfo, Report, RunStatus, StackInfo, TabInfo, WorkspaceInfo,
};
use crate::git;
use crate::log::{self, Level};
use crate::process;
use crate::project::{Group, Hierarchy, Project, Tab, Workspace};
use crate::pull_request::stack::Layer;
use crate::pull_request::{Check, Ci, PullRequest};
use crate::term::Term;
use crate::version;

struct Seen<'a> {
    caller: Option<u64>,
    live: RunningPanes<'a>,
    counted: Counted,
    drawn: HashSet<u64>,
}

fn remote_infos(remotes: &[(String, String)]) -> Vec<RemoteInfo> {
    remotes.iter().map(|(name, url)| RemoteInfo { name: name.clone(), url: url.clone() }).collect()
}

pub(super) fn pull_request_info(pull: &PullRequest) -> PullRequestInfo {
    PullRequestInfo {
        number: pull.number,
        title: pull.title.clone(),
        url: pull.url.clone(),
        state: pull.state.name().into(),
        checks: pull.ci().map(|ci| ci.name().into()),
        failed: pull.failed().map(|check| check.name.clone()).collect(),
        conflicts: pull.conflicts(),
        base: Some(pull.base.clone()).filter(|base| !base.is_empty()),
        provider: pull.provider.id().into(),
        stack: stack_info(pull),
        all_checks: None,
    }
}

pub(super) fn check_info(check: &Check) -> CheckInfo {
    CheckInfo {
        name: check.name.clone(),
        workflow: check.workflow.clone(),
        outcome: check.outcome.name().into(),
        url: check.url.clone(),
    }
}

fn stack_info(pull: &PullRequest) -> Option<StackInfo> {
    let stack = pull.stack.as_ref()?;
    let layer = |l: &Layer| LayerInfo {
        number: l.number,
        title: l.title.clone(),
        url: l.url.clone(),
        state: l.state.name().into(),
        checks: l.checks.map(|ci| ci.name().into()),
        conflicts: l.conflicts(),
        review: l.review.map(|review| review.name().into()),
    };
    Some(StackInfo {
        number: stack.number,
        base: stack.base.clone(),
        position: stack.position_of(pull.number)?,
        size: stack.size,
        layers: stack.layers.iter().map(layer).collect(),
    })
}

fn pull_refreshed(pull: &PullRequest, hash: &mut DefaultHasher) {
    (pull.number, &pull.title, pull.state.name(), pull.ci().map(Ci::name), pull.conflicts(), &pull.base).hash(hash);
    pull.provider.id().hash(hash);
    pull.failed().for_each(|check| check.name.hash(hash));
    let stack = stack_info(pull);
    stack.is_some().hash(hash);
    if let Some(stack) = stack {
        (stack.number, &stack.base, stack.position, stack.size).hash(hash);
        for layer in &stack.layers {
            (layer.number, &layer.title, &layer.url, &layer.state, &layer.checks, layer.conflicts, &layer.review)
                .hash(hash);
        }
    }
}

impl App {
    pub(in crate::app) fn report(&self, caller: Option<u64>) -> Report {
        let seen = Seen {
            caller: caller.filter(|id| self.projects.tab_of_pane(*id).is_some()),
            live: self.running_panes(),
            counted: self.counted(),
            drawn: self.drawn_workspaces(),
        };
        Report {
            version: version::CURRENT.to_string(),
            boot: control::server_token().to_string(),
            caller: seen.caller,
            shown: self.project().map(|_| self.shown_ids(self.active)).unwrap_or_default(),
            groups: self.groups_info(),
            projects: self.projects_info(&seen),
            keep_awake: self.keep_awake_info(),
            view: None,
            theme: Some(self.theme_info()),
            config: Some(ConfigInfo { revision: self.config_file.revision() }),
            home: self.home.clone(),
            machines: self.machines_seen(),
            shown_remote: self.shown_remote_info(),
            shown_bot: self.shown_bot_id(),
            tunnels: self.tunnel_infos(),
            machine_tunnels: self.there_tunnel_infos(),
            collapsed_sections: self.screen.sections.listed(),
        }
    }

    fn groups_info(&self) -> Vec<GroupInfo> {
        let info = |g: &Group| GroupInfo {
            id: g.id,
            name: g.entry.name.clone(),
            collapsed: g.entry.collapsed,
            icon: g.entry.icon.to_string(),
            colour: g.entry.colour,
        };
        self.groups.iter().map(info).collect()
    }

    fn projects_info(&self, seen: &Seen) -> Vec<ProjectInfo> {
        let shown = self.projects.iter().enumerate().filter(|(_, p)| !p.closing);
        shown.map(|(p, project)| self.project_info(project, p == self.active, seen)).collect()
    }

    fn project_info(&self, project: &Project, active: bool, seen: &Seen) -> ProjectInfo {
        let workspaces = project.workspaces.iter().enumerate().filter(|(_, w)| !w.closing());
        ProjectInfo {
            id: project.id,
            name: self.project_label(project),
            path: project.path.clone(),
            group: project.group,
            active,
            workspaces: workspaces.map(|(w, ws)| self.workspace_info(ws, w == project.active, seen)).collect(),
            custom_name: project.name.clone(),
            collapsed: project.collapsed,
            remotes: remote_infos(&project.repo.remotes),
            repo: project.repo.identity.clone(),
            machine: None,
            paired: None,
        }
    }

    fn workspace_info(&self, ws: &Workspace, active: bool, seen: &Seen) -> WorkspaceInfo {
        WorkspaceInfo {
            id: ws.id,
            name: ws.label(),
            path: ws.path.clone(),
            branch: git::branch(&ws.path),
            worktree: ws.worktree,
            behind: ws.behind,
            pull_request: self.pull_request(ws.id).map(pull_request_info),
            setup: ws.setup().map(|(_, state)| if state.running() { "running" } else { "failed" }.to_string()),
            run_dir: self.workspace_run_dir(ws),
            run: self.run_status(ws.id),
            active,
            tabs: ws.tabs.iter().enumerate().map(|(t, tab)| self.tab_info(tab, t == ws.active, seen)).collect(),
            custom_name: ws.name.clone(),
            collapsed: ws.collapsed,
            changes: self.changes_count(ws.id, &seen.counted),
            against_base: self.against_base_info(ws, &seen.drawn),
            closed_agents: Some(self.agents.closed.count(ws.id)).filter(|count| *count > 0),
            post: self.post_info(ws.id),
            shared: self.shared_info(ws.id),
            machine: None,
        }
    }

    fn tab_info(&self, tab: &Tab, active: bool, seen: &Seen) -> TabInfo {
        TabInfo {
            id: tab.id,
            name: tab.label(&self.config),
            status: tab.status().map(|s| s.name().to_string()),
            active,
            panes: tab
                .panes
                .iter()
                .enumerate()
                .map(|(i, term)| self.pane_info(term, i == tab.active, seen.caller, &seen.live))
                .collect(),
            custom_name: tab.name.clone(),
            layout: Some(control::Layout::from(&tab.layout)),
            controller: self.tab_controller(tab.id),
            bot: tab.bot().map(str::to_string),
        }
    }

    pub(in crate::app) fn app_state(&self) -> AppState {
        AppState {
            version: version::CURRENT.to_string(),
            boot: control::server_token().to_string(),
            todos: self.todo_items(),
            queue: self.panels.queued.listed(),
            away: self.away_info(),
            update: self.update_info(),
            keep_awake: self.keep_awake_info(),
            tour: self.tour_state(),
            profile: self.config.active_profile().map(|(name, _)| name.to_string()),
            accounts: self.config.selected_accounts().clone(),
            popup: self.popup_info(),
            machines: self.machine_infos(),
            accounts_revision: self.accounts.logins.generation(),
            bots: self.bot_infos(),
        }
    }

    fn run_status(&self, workspace: u64) -> Option<RunStatus> {
        let run = self.run_of(workspace)?;
        let reached = run.reached(self.pull_request(workspace));
        Some(RunStatus {
            end: run.flow.end.name().into(),
            reached,
            close_when_merged: run.close_when_merged,
            free_builds: run.free_builds,
            exited: run.exited.iter().filter_map(|&pane| run.role_of(pane)).map(str::to_string).collect(),
        })
    }

    pub(in crate::app) fn refreshed(&self) -> u64 {
        let mut hash = DefaultHasher::new();
        let live = self.running_panes();
        for project in self.projects.iter().filter(|p| !p.closing) {
            project.id.hash(&mut hash);
            for workspace in project.workspaces.iter().filter(|w| !w.closing()) {
                self.workspace_refreshed(workspace, &live, &mut hash);
            }
        }
        if let Some(awake) = self.keep_awake_info() {
            (awake.held, awake.by, awake.unavailable).hash(&mut hash);
        }
        hash.finish()
    }

    fn workspace_refreshed(&self, workspace: &Workspace, live: &RunningPanes<'_>, hash: &mut DefaultHasher) {
        (workspace.id, workspace.behind, git::branch(&workspace.path)).hash(hash);
        workspace.setup().map(|(_, state)| state.running()).hash(hash);
        if let Some(pull) = self.pull_request(workspace.id) {
            pull_refreshed(pull, hash);
        }
        self.run_status(workspace.id).hash(hash);
        self.agents.closed.count(workspace.id).hash(hash);
        self.post_info(workspace.id).hash(hash);
        self.shared_info(workspace.id).hash(hash);
        for tab in &workspace.tabs {
            self.tab_refreshed(tab, live, hash);
        }
    }

    fn tab_refreshed(&self, tab: &Tab, live: &RunningPanes<'_>, hash: &mut DefaultHasher) {
        (tab.id, tab.status().map(Status::name)).hash(hash);
        for term in &tab.panes {
            let parent = Self::live_parent(term, live);
            self.seat(term.id).map(|(_, role)| role).hash(hash);
            Self::pane_refreshed(term, self.resume_holds(term.id), parent, hash);
            (self.held_info(term.id), term.typing.drafting()).hash(hash);
            self.restart_waiting(term.id).is_some().hash(hash);
        }
    }

    fn pane_refreshed(term: &Term, resuming: bool, parent: Option<u64>, hash: &mut DefaultHasher) {
        let pid = term.foreground_pid();
        (term.id, pid, pid.and_then(process::name), term.cwd(), term.shell_pid()).hash(hash);
        (term.agent.agent(), term.agent.status().map(Status::name), term.agent.background_shell()).hash(hash);
        term.agent.status_since().hash(hash);
        term.context.conversation().hash(hash);
        term.context.context().map(|c| (&c.model, c.percent)).hash(hash);
        term.context.compaction().hides.hash(hash);
        term.context.subagents().hash(hash);
        (term.dialog(), term.survey(), term.resume.is_some(), resuming, parent, term.collapsed()).hash(hash);
        term.asleep().hash(hash);
        term.emulator.title().hash(hash);
        term.account().hash(hash);
        term.accounts().chosen().hash(hash);
        term.bot.hash(hash);
    }

    fn pane_info(&self, term: &Term, active: bool, caller: Option<u64>, live: &RunningPanes<'_>) -> PaneInfo {
        let context = term.context.context();
        let held = self.held_info(term.id);
        PaneInfo {
            id: term.id,
            path: term.cwd(),
            program: term.program(&self.config),
            agent: term.agent.agent().map(str::to_string),
            conversation: term.context.conversation().map(str::to_string),
            status: term.agent.status().map(|s| s.name().to_string()),
            background_shell: term.agent.background_shell(),
            dialog: term.dialog(),
            survey: term.survey(),
            at_prompt: Some(term.shell_in_foreground()),
            model: context.map(|c| c.model.clone()),
            context: context.and_then(|c| c.percent),
            active,
            caller: caller == Some(term.id),
            resumes: self.config.resume_agents && term.resume.is_some(),
            resuming: self.resume_holds(term.id),
            title: Some(term.emulator.title()).filter(|title| !title.is_empty()),
            parent: Self::live_parent(term, live),
            subagents: u32::try_from(term.context.subagents()).unwrap_or(u32::MAX),
            role: self.seat(term.id).map(|(_, role)| role.to_string()),
            held_sends: held.held_sends,
            draft: term.draft(Instant::now()),
            held_from: held.held_from,
            held_queued: held.held_queued,
            collapsed: term.collapsed(),
            account: term.account().map(str::to_string),
            accounts: term.accounts().chosen(),
            account_restart: self.restart_waiting(term.id).map(|_| "waiting".to_string()),
            pid: term.shell_pid(),
            memory: term.memory.bytes().filter(|_| self.config.memory),
            compacted: term.context.compaction().hides,
            bot: term.bot.clone(),
            since: term.agent.status_since().map(|at| crate::time::Stamp(at).to_string()),
            asleep: term.asleep(),
        }
    }

    fn keep_awake_info(&self) -> Option<KeepAwake> {
        match self.agents.awake.state() {
            awake::State::Off => None,
            awake::State::Released => Some(KeepAwake::default()),
            awake::State::Held(by) => Some(KeepAwake { held: true, by: Some(by), unavailable: None }),
            awake::State::Unavailable(why) => Some(KeepAwake { held: false, by: None, unavailable: Some(why) }),
        }
    }

    pub(super) fn events_request(&mut self, client: u64, events: control::Events) -> Handled {
        if let Some(pane) = events.panes.iter().find(|pane| self.projects.tab_of_pane(**pane).is_none()) {
            return Err(none("pane", *pane));
        }
        self.publish(log::enabled(Level::Info));
        self.clients.events.subscribe(client, events.panes, events.host, events.notices);
        Ok(Some(json(&Done::default())))
    }
}
