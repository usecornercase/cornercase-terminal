use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use ratatui::layout::Rect;

use super::App;
use super::bots::Started;
use super::event::AppEvent;
use super::notifications::{Message, MessageKind};
use super::toast::Toast;
use super::worktree_setup::SetupRun;
use super::worktrees::WorktreeEvent;
use crate::accounts::Accounts;
use crate::agents;
use crate::agents::activity;
use crate::agents::launch::{self, Launch};
use crate::agents::parent::Parent;
use crate::control::{MemberInfo, RunInfo};
use crate::flows::progress::Progress;
use crate::flows::run::{Due, Member, RoleWorktree, Run};
use crate::flows::{self, Flow, Role, brief, builtin, folder, store};
use crate::git;
use crate::git::worktree;
use crate::host::notify::{self, Notification};
use crate::log::{self, Job, Level};
use crate::os::fs::canonical;
use crate::paths;
use crate::project::search::Goto;
use crate::project::{Hierarchy, Phase, Project, Tab, Workspace, WorkspaceAt};
use crate::queue;
use crate::state::RunState;
use crate::term::Term;
use crate::time;
use crate::ui;

mod exited;
mod merged;
pub(super) use merged::MergedBuilds;

pub(super) struct Runs {
    list: Vec<Run>,
    dir: PathBuf,
    pending_dirs: Vec<(u64, Vec<PathBuf>)>,
    wakes: Vec<Wake>,
    woken: u64,
    to_free: Vec<merged::BuildsToFree>,
    pub(super) persona_hosts: flows::persona::source::Hosts,
}

pub(super) struct Wake {
    pub(super) client: u64,
    pub(super) run: u64,
    pub(super) workspace: u64,
    pub(super) roles: Vec<Due>,
}

impl Runs {
    pub(super) fn standing(&self, pane: u64) -> Option<crate::bots::follow::Standing> {
        let run = self.list.iter().find(|run| run.pane_of(flows::ORCHESTRATOR) == Some(pane))?;
        let still = run.stopped.and_then(|since| SystemTime::now().duration_since(since).ok());
        Some(crate::bots::follow::Standing { ended: run.ended.is_some(), still })
    }

    pub(super) fn new(config_path: &Path) -> Self {
        Self {
            list: Vec::new(),
            dir: config_path.with_file_name("runs"),
            pending_dirs: Vec::new(),
            wakes: Vec::new(),
            woken: 0,
            to_free: Vec::new(),
            persona_hosts: flows::persona::source::Hosts::from_env(),
        }
    }

    pub(super) fn wait_to_free(&mut self, entry: merged::BuildsToFree) {
        self.to_free.push(entry);
    }

    pub(super) fn due_frees(&mut self, due: impl Fn(&merged::BuildsToFree) -> bool) -> Vec<merged::BuildsToFree> {
        let (now, later) = std::mem::take(&mut self.to_free).into_iter().partition(|entry| due(entry));
        self.to_free = later;
        now
    }

    pub(super) fn all(&self) -> &[Run] {
        &self.list
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(super) fn seat(&self, pane: u64) -> Option<(&Run, &str)> {
        self.list.iter().find_map(|run| Some((run, run.role_of(pane)?)))
    }

    pub(super) fn of_workspace(&self, workspace: u64) -> Option<&Run> {
        self.list.iter().find(|run| run.workspace == workspace)
    }

    pub(super) fn of_workspace_mut(&mut self, workspace: u64) -> Option<&mut Run> {
        self.list.iter_mut().find(|run| run.workspace == workspace)
    }

    pub(super) fn get(&self, id: u64) -> Option<&Run> {
        self.list.iter().find(|run| run.id == id)
    }

    pub(super) fn has(&self, id: u64) -> bool {
        self.list.iter().any(|run| run.id == id)
    }

    pub(super) fn run_mut(&mut self, id: u64) -> Option<&mut Run> {
        self.list.iter_mut().find(|run| run.id == id)
    }

    pub(super) fn take_of(&mut self, workspace: u64) -> Option<Run> {
        let i = self.list.iter().position(|run| run.workspace == workspace)?;
        let mut run = self.list.remove(i);
        run.sent.clear();
        run.merged_since = None;
        run.merged_seen = None;
        Some(run)
    }

    pub(super) fn prompted(&mut self, from: Option<u64>, to: u64, at: Instant) {
        for run in &mut self.list {
            if from.is_some() && run.pane_of(flows::ORCHESTRATOR) == from {
                run.sent_to(to, at);
            } else {
                run.forget_sent(to);
            }
        }
    }

    pub(super) fn owed_at(&self, pane: u64) -> Option<String> {
        let (run, role) = self.seat(pane)?;
        (role == flows::ORCHESTRATOR).then(|| run.owed()).flatten()
    }

    pub(super) fn next_wake(&mut self) -> u64 {
        self.woken += 1;
        self.woken
    }

    pub(super) fn start_wake(&mut self, wake: Wake) {
        self.wakes.push(wake);
    }

    pub(super) fn waking(&self, run: u64) -> bool {
        self.wakes.iter().any(|wake| wake.run == run)
    }

    pub(super) fn woke(&mut self, client: u64) -> Option<Wake> {
        let i = self.wakes.iter().position(|wake| wake.client == client)?;
        Some(self.wakes.remove(i))
    }

    pub(super) fn put(&mut self, run: Run) {
        self.list.push(run);
    }

    pub(super) fn end_in(&mut self, workspace: u64) -> usize {
        let ended = self.list.iter().filter(|run| run.workspace == workspace).count();
        self.list.retain(|run| run.workspace != workspace);
        ended
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn push(&mut self, run: Run) {
        self.list.push(run);
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn clear(&mut self) {
        self.list.clear();
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn first_mut(&mut self) -> &mut Run {
        self.list.first_mut().expect("a run")
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Tight {
    #[default]
    Warn,
    Ignore,
    Queue,
}

impl Tight {
    pub(super) fn asked(ignore_memory: bool, when_free: bool) -> Self {
        match (when_free, ignore_memory) {
            (true, _) => Self::Queue,
            (false, true) => Self::Ignore,
            (false, false) => Self::Warn,
        }
    }
}

#[expect(clippy::struct_excessive_bools, reason = "independent choices a run starts with")]
pub(super) struct Starting {
    pub(super) flow: Flow,
    pub(super) task: String,
    pub(super) branch: String,
    pub(super) focus: bool,
    pub(super) view: Option<u64>,
    pub(super) note: Option<String>,
    pub(super) trees: Vec<(RoleWorktree, bool)>,
    pub(super) parent: Option<Parent>,
    pub(super) accounts: Accounts,
    pub(super) name: Option<String>,
    pub(super) close_when_merged: bool,
    pub(super) free_builds: bool,
    pub(super) fresh: Option<bool>,
    pub(super) folded: bool,
    pub(super) summary: bool,
    pub(super) bot: Option<super::control::Starter>,
    pub(super) tight: Tight,
}

impl Starting {
    pub(super) fn new(flow: Flow, task: String, branch: String, accounts: Accounts) -> Self {
        Self {
            flow,
            task,
            branch,
            focus: true,
            view: None,
            note: None,
            trees: Vec::new(),
            parent: None,
            accounts,
            name: None,
            close_when_merged: false,
            free_builds: false,
            fresh: None,
            folded: false,
            summary: false,
            bot: None,
            tight: Tight::default(),
        }
    }

    pub(super) fn follow_task(&mut self) {
        if self.name.is_none() && self.branch.trim() == flows::branch(&self.task) {
            self.branch = String::new();
        }
    }
}

pub(super) struct RunTrees {
    pub(super) run: Option<PathBuf>,
    pub(super) branch: String,
    pub(super) roles: Vec<(String, String)>,
    pub(super) fresh: Option<Duration>,
}

struct RunPanes<'a> {
    roles: &'a [Role],
    trees: &'a [(RoleWorktree, bool)],
    setup: bool,
    dir: &'a Path,
    accounts: &'a Accounts,
    personas: &'a BTreeMap<String, String>,
}

#[derive(Debug)]
pub(crate) struct Made {
    pub(crate) run: Option<PathBuf>,
    pub(crate) roles: Vec<(RoleWorktree, bool)>,
}

fn make_trees(repo: &Path, dir: &Path, trees: RunTrees) -> crate::error::Result<Made> {
    let RunTrees { run, branch, roles, fresh } = trees;
    let branch = branch.as_str();
    let mut made_paths: Vec<PathBuf> = Vec::new();
    let built = || -> crate::error::Result<Vec<(RoleWorktree, bool)>> {
        if let Some(path) = &run {
            made_paths.push(path.clone());
            worktree::make(repo, branch, path, fresh)?;
        }
        let mut trees = Vec::with_capacity(roles.len());
        for (role, role_branch) in roles {
            let (path, made) = if let Some(path) = git::checkout_of(repo, &role_branch) {
                (path, false)
            } else {
                let path = worktree::checkout_path(dir, repo, &role_branch);
                made_paths.push(path.clone());
                worktree::create_from(repo, &role_branch, &path, branch)?;
                (path, true)
            };
            trees.push((RoleWorktree { role, path: canonical(path), branch: role_branch }, made));
        }
        Ok(trees)
    };
    match built() {
        Ok(roles) => Ok(Made { run: run.map(canonical), roles }),
        Err(e) => {
            discard(repo, &made_paths);
            Err(e)
        }
    }
}

pub(super) fn closed_run_refusal(workspace: u64) -> String {
    closed_run_says(workspace, "reopen or forget them")
}

pub(super) fn closed_run_says(workspace: u64, then: &str) -> String {
    format!("workspace {workspace} has a flow's agents closed: {then}")
}

fn folder_removed(result: &crate::error::Result<(usize, u64)>, job: &mut Job) -> Option<AppEvent> {
    if let Ok((files, bytes)) = result {
        job.note("files", files);
        job.note("bytes", bytes);
    }
    None
}

fn forget_moved_end(projects: &mut [Project], run: &mut Run) {
    let id = run.workspace;
    let branch = projects.workspace_by(id).and_then(|w| git::checked_out(&w.path));
    let Some(ended) = run.moved_to(branch.as_deref()) else { return };
    let pane = run.pane_of(flows::ORCHESTRATOR);
    if let Some(term) = pane.and_then(|pane| projects.pane_by_mut(pane)) {
        term.agent.mark(false);
        term.agent.stamp(SystemTime::now());
    }
    log::info!(
        "flow",
        "end forgotten on another branch",
        workspace = id,
        ended = ended,
        branch = branch.unwrap_or_default()
    );
}

fn discard(repo: &Path, paths: &[PathBuf]) {
    for path in paths.iter().rev().filter(|path| path.exists()) {
        if let Err(e) = worktree::remove(repo, path, true, false) {
            log::warning!("worktree", "could not clean up after a flow that did not start", error = e);
        }
    }
}

impl App {
    pub(crate) fn set_runs_dir(&mut self, dir: &Path) {
        self.runs.dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    }

    pub(super) fn defer_run_dirs(&mut self, workspace: u64, dirs: Vec<PathBuf>) {
        if !dirs.is_empty() {
            self.runs.pending_dirs.push((workspace, dirs));
        }
    }

    pub(super) fn flush_run_dirs(&mut self) {
        let projects = &self.projects;
        let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.runs.pending_dirs)
            .into_iter()
            .partition(|(id, _)| projects.workspace_index(*id).is_none());
        self.runs.pending_dirs = kept;
        for (_, dirs) in gone {
            self.remove_run_dirs(dirs);
        }
    }

    pub(super) fn remove_run_dirs(&self, dirs: Vec<PathBuf>) {
        for dir in dirs {
            let job = Job::new(Level::Info, "flow", "remove folder").with("path", dir.display());
            self.spawn_job(job, move || Ok(folder::remove(&dir)?), |result, job| folder_removed(&result, job));
        }
    }

    pub(super) fn flow_listing(&self, project: Option<&Path>) -> store::Listing {
        let project = project.map(store::project_dir);
        store::list(
            builtin::for_config(&self.config),
            store::Chosen {
                hidden: &self.config.hidden_flows,
                order: &self.config.flow_order,
                default: &self.config.default_flow,
            },
            &paths::flows(self.config_file.path()),
            project.as_deref(),
        )
    }

    pub(super) fn start_run(&mut self, project: u64, mut starting: Starting, area: Rect) -> Result<(), String> {
        starting.follow_task();
        self.run_flow(None, project, starting, area).map(drop).map_err(String::from)
    }

    pub(super) fn spawn_run_worktrees(&self, p: usize, trees: RunTrees, request: u64) {
        let (run, branch, roles) = (trees.run.is_some(), trees.branch.clone(), trees.roles.len());
        let project = &self.projects[p];
        let (id, repo) = (project.id, project.path.clone());
        let dir = self.config.worktrees_dir(self.home.as_deref());
        let job = Job::new(Level::Info, "worktree", "add for a flow").with("project", id).with("branch", &branch);
        let job = job.with("roles", roles).with("run", run).with("fresh", trees.fresh.is_some());
        self.spawn_job(
            job,
            move || make_trees(&repo, &dir, trees),
            move |result, _| Some(AppEvent::Worktree(WorktreeEvent::Run { project: id, result, request })),
        );
    }

    pub(super) fn discard_worktrees(&self, p: usize, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let repo = self.projects[p].path.clone();
        let job = Job::new(Level::Info, "worktree", "clean up a flow").with("worktrees", paths.len());
        self.spawn_job(
            job,
            move || {
                discard(&repo, &paths);
                Ok(())
            },
            |_, _| None,
        );
    }

    pub(super) fn run_refusal(&self, p: usize, starting: &Starting) -> Result<(), String> {
        let mut problems = starting.flow.problems();
        problems.extend(starting.flow.persona_problems(&self.persona_ids()));
        if !problems.is_empty() {
            return Err(format!("flow {} cannot run: {}", starting.flow.name, problems.join("; ")));
        }
        let flow = &starting.flow;
        let kinds = std::iter::once(&flow.orchestrator).chain(&flow.roles).map(|role| role.agent.as_str());
        self.agents_missing(kinds).map_err(|missing| {
            format!(
                "flow {} needs {}, which this server cannot find on its PATH; install it, or set its command in \
                 settings → agents",
                flow.name,
                missing.join(", ")
            )
        })?;
        if starting.task.trim().is_empty() {
            return Err("the flow needs a task: say what the team should do".into());
        }
        if starting.close_when_merged && flow.end != flows::End::PullRequest {
            return Err(format!(
                "flow {} leaves the commits, so it opens no pull request to close its agents on",
                flow.name
            ));
        }
        let project = &self.projects[p];
        if project.closing {
            return Err(format!("project {} is closing", project.id));
        }
        if !git::is_repo_root(&project.path) {
            return Err(format!(
                "project {} is not the root of a git repository, so a flow cannot make its worktree",
                project.id
            ));
        }
        Ok(())
    }

    pub(super) fn agents_missing<'a>(&self, kinds: impl Iterator<Item = &'a str>) -> Result<(), Vec<String>> {
        let mut missing: Vec<String> = Vec::new();
        for program in
            kinds.map(|kind| agents::command(&self.config, kind)).filter(|program| !agents::installed(program))
        {
            if !missing.contains(&program) {
                missing.push(program);
            }
        }
        if missing.is_empty() { Ok(()) } else { Err(missing) }
    }

    fn spawn_run_panes(&mut self, area: Rect, at: WorkspaceAt, panes: &RunPanes) -> Result<Vec<Term>, String> {
        let RunPanes { roles, trees, setup, dir, accounts, personas } = *panes;
        let (p, workspace) = (at.project(), self.projects.workspace(at));
        let (id, path) = (workspace.id, workspace.path.clone());
        let mut terms = Vec::with_capacity(roles.len());
        let script = self.setup_script(p);
        let own = |role: &Role| trees.iter().find(|(tree, _)| tree.role == role.name);
        let run_dir = Some(dir);
        for (i, role) in roles.iter().enumerate() {
            let tree = own(role);
            let given = accounts.clone();
            let term = match (&script, tree) {
                (Some(script), _) if i == 0 && setup => {
                    let at = SetupRun { project: p, workspace: id, path: path.clone(), script, run: run_dir };
                    self.spawn_setup(area, at, given)
                }
                (Some(script), Some((tree, true))) => {
                    let at = SetupRun { project: p, workspace: id, path: tree.path.clone(), script, run: run_dir };
                    self.spawn_setup(area, at, given)
                }
                _ => {
                    let cwd = tree.map_or_else(|| path.clone(), |(tree, _)| tree.path.clone());
                    self.spawn_in(area, cwd, run_dir, given)
                }
            };
            match term {
                Ok(term) => terms.push(term),
                Err(e) => {
                    folder::discard(dir, personas);
                    self.projects.workspace_mut(at).run_dirs.retain(|kept| kept != dir);
                    return Err(e.to_string());
                }
            }
        }
        Ok(terms)
    }

    fn open_check(&self, at: WorkspaceAt) -> Result<u64, String> {
        let (project, workspace) = (&self.projects[at.project()], self.projects.workspace(at));
        let id = workspace.id;
        if project.closing {
            return Err(format!("project {} is closing", project.id));
        }
        match workspace.phase {
            Phase::Open => {}
            Phase::Removing(_) => return Err(format!("workspace {id} is being removed")),
            Phase::Closing => return Err(format!("workspace {id} is closing")),
        }
        if self.runs.list.iter().any(|run| run.workspace == id) {
            return Err(format!("workspace {id} already runs a flow, and a workspace runs one at a time"));
        }
        if self.agents.closed.has_run(id) {
            return Err(closed_run_refusal(id));
        }
        Ok(id)
    }

    fn new_run(
        &mut self,
        workspace: u64,
        (flow, task): (Flow, String),
        (close_when_merged, summary): (bool, bool),
    ) -> Run {
        let mut run = Run::new(workspace, flow, task);
        run.id = self.take_id();
        run.close_when_merged = close_when_merged;
        run.summary = summary;
        run
    }

    pub(super) fn open_run(
        &mut self,
        place: WorkspaceAt,
        starting: Starting,
        area: Rect,
        setup: bool,
    ) -> Result<RunInfo, String> {
        let id = self.open_check(place)?;
        let Starting { flow, task, branch, focus, view, note, trees, parent, accounts, name, .. } = starting;
        let named = Some(flow.orchestrator.agent.as_str()).filter(|agent| !agent.trim().is_empty());
        let orchestrator = agents::resolve(&self.config, named, None);
        let roles: Vec<Role> = std::iter::once(flow.orchestrator.clone()).chain(flow.roles.iter().cloned()).collect();
        let personas = self.run_personas(&flow)?;
        let mut run = self.new_run(id, (flow, task), (starting.close_when_merged, starting.summary));
        run.free_builds = starting.free_builds;
        run.personas = personas;
        let project = self.projects[place.project()].id;
        let mut info = RunInfo {
            run: run.id,
            project,
            workspace: id,
            branch,
            note,
            close_when_merged: starting.close_when_merged,
            free_builds: starting.free_builds,
            ..RunInfo::default()
        };
        let dir = self.make_run_dir(place, &run.task, &run.personas)?;
        let panes =
            RunPanes { roles: &roles, trees: &trees, setup, dir: &dir, accounts: &accounts, personas: &run.personas };
        let terms = self.spawn_run_panes(area, place, &panes)?;
        self.name_flow_workspace(place, name);
        let seats: Vec<RoleWorktree> = trees.iter().map(|(tree, _)| tree.clone()).collect();
        log::info!("flow", "run folder made", workspace = id, path = dir.display(), task_bytes = run.task.len());
        run.dir = Some(dir.clone());
        info.run_dir = Some(dir);
        (run.members, info.members) = self.seat_members(place, &roles, terms, &seats);
        self.remember_role_trees(place, &seats);
        self.adopt_members(&run, parent);
        self.fold_at_start(run.members[0].pane, starting.folded);
        self.tag_started(run.members[0].pane, starting.bot, Started { agent: orchestrator, arm: true });
        self.launch_run(&run, &roles, &seats, &info.branch);
        self.runs.list.push(run);
        if focus {
            info.projection = self.focus_run(&info, view);
        }
        Ok(info)
    }

    fn make_run_dir(
        &mut self,
        place: WorkspaceAt,
        task: &str,
        personas: &BTreeMap<String, String>,
    ) -> Result<PathBuf, String> {
        let path = self.projects.workspace(place).path.clone();
        let day = queue::clock::day(time::now(), &self.window_zone());
        let dir =
            folder::make(&self.runs.dir, &path, &day).map_err(|e| format!("could not make the run's folder: {e}"))?;
        if let Err(e) = folder::write_task(&dir, task) {
            folder::discard(&dir, personas);
            return Err(format!("could not write the task to the run's folder: {e}"));
        }
        if let Err(e) = folder::ensure_personas(&dir, personas) {
            folder::discard(&dir, personas);
            return Err(format!("could not write the personas to the run's folder: {e}"));
        }
        self.projects.workspace_mut(place).run_dirs.push(dir.clone());
        Ok(dir)
    }

    fn focus_run(&mut self, info: &RunInfo, view: Option<u64>) -> Option<u64> {
        let first = info.members.first()?;
        if view.is_none() {
            let place = Goto::Place { project: info.project, workspace: Some(info.workspace), tab: Some(first.tab) };
            self.goto(place);
            self.show_flow();
            return None;
        }
        self.focus_in_view(view, first.pane).unwrap_or_else(|refusal| {
            log::warning!("flow", "the run was not shown in its view", error = refusal.message);
            None
        })
    }

    fn name_flow_workspace(&mut self, at: WorkspaceAt, name: Option<String>) {
        let workspace = self.projects.workspace_mut(at);
        if workspace.name.is_none() {
            workspace.name = name;
        }
    }

    fn seat_members(
        &mut self,
        at: WorkspaceAt,
        roles: &[Role],
        terms: Vec<Term>,
        seats: &[RoleWorktree],
    ) -> (Vec<Member>, Vec<MemberInfo>) {
        let (mut members, mut infos) = (Vec::new(), Vec::new());
        for (role, term) in roles.iter().zip(terms) {
            let pane = term.id;
            let tab = Tab::new(self.take_id(), Some(role.name.clone()), term);
            members.push(Member { role: role.name.clone(), pane });
            let tree = seats.iter().find(|tree| tree.role == role.name);
            infos.push(MemberInfo {
                role: role.name.clone(),
                agent: role.agent.clone(),
                tab: tab.id,
                pane,
                worktree: tree.map(|tree| tree.path.clone()),
                branch: tree.map(|tree| tree.branch.clone()),
            });
            self.projects.push_tab(at, tab);
        }
        (members, infos)
    }

    fn remember_role_trees(&mut self, at: WorkspaceAt, seats: &[RoleWorktree]) {
        for tree in seats {
            let remembered = &mut self.projects.workspace_mut(at).role_worktrees;
            if !remembered.iter().any(|known| known.path == tree.path) {
                remembered.push(tree.clone());
            }
            self.worktree_workspace(at.project(), tree.path.clone());
        }
    }

    fn adopt_members(&mut self, run: &Run, parent: Option<Parent>) {
        let own = run.members[0].pane;
        self.link(own, parent);
        for member in &run.members[1..] {
            self.link(member.pane, Some(Parent::pane(own)));
        }
    }

    fn launch_run(&mut self, run: &Run, roles: &[Role], seats: &[RoleWorktree], branch: &str) {
        let dir = run.dir.as_deref();
        let now = Instant::now();
        let mut team = Vec::new();
        for (role, member) in roles.iter().zip(&run.members).skip(1) {
            let branch = seats.iter().find(|tree| tree.role == role.name).map(|tree| tree.branch.as_str());
            let spec = self.flow_spec(role, brief::member(&self.config, role, branch, dir), dir);
            self.agents.launches.add(Launch::new(member.pane, spec, now));
            team.push(member.pane);
        }
        let members = brief::Team { members: &run.members, trees: seats, config: &self.config };
        let task = if run.summary { queue::outcome::closing(&run.task) } else { run.task.clone() };
        let spec = self.flow_spec(&roles[0], brief::brief(&run.flow, &task, branch, members, dir), dir);
        let mut launch = Launch::new(run.members[0].pane, spec, now);
        launch.after = team;
        self.agents.launches.add(launch);
        log::info!(
            "flow",
            "run started",
            workspace = run.workspace,
            flow = run.flow.name,
            agents = roles.len(),
            worktrees = seats.len()
        );
    }

    pub(super) fn member_waits(&mut self, pane: u64) {
        let Some((run, role)) = self.runs.seat(pane) else { return };
        let (workspace, role) = (run.workspace, role.to_string());
        let Some(at) = self.projects.workspace_index(workspace) else { return };
        let place = self.place_name(at);
        let message = notify::clean(&format!(
            "{role} waits for you in {place}: accept or refuse Claude Code's bypass permissions mode in its tab"
        ));
        log::info!("flow", "a member waits for you", workspace = workspace, role = role);
        self.outbox.notify(Notification::new(&message, &self.config.desktop_notifications));
        self.messages.toast = Some(Toast::new(message.clone(), ui::ToastIcon::Agent(activity::Status::Waiting)));
        self.publish_message(Message {
            kind: MessageKind::FlowConsent,
            text: message,
            workspace: Some(workspace),
            panes: vec![pane],
            run: None,
            role: None,
        });
    }

    pub(super) fn run_failed(&mut self, message: &str) {
        log::warning!("flow", "the run did not start", error = message);
        if !self.start_flow_settled(Some(message)) {
            self.messages.toast = Some(Toast::new(format!("the flow did not start: {message}"), ui::ToastIcon::Bug));
        }
    }

    pub(super) fn flow_spec(&self, role: &Role, prompt: String, dir: Option<&Path>) -> launch::Spec {
        let command = flows::command(&self.config, role, dir).unwrap_or_default();
        launch::Spec { command, prompt: Some(prompt), submit: true, trusted: true }
    }

    pub(super) fn run_panes(&self, orchestrators: bool) -> Vec<u64> {
        let members = self.runs.list.iter().flat_map(|run| &run.members);
        members.filter(|m| (m.role == flows::ORCHESTRATOR) == orchestrators).map(|m| m.pane).collect()
    }

    pub(super) fn latch_run_ends(&mut self) {
        let projects = &self.projects;
        for run in &mut self.runs.list {
            let marked = run
                .pane_of(flows::ORCHESTRATOR)
                .and_then(|pane| projects.pane_by(pane))
                .is_some_and(|term| term.agent.pending());
            let id = run.workspace;
            let branch = || git::checked_out(&projects.workspace_by(id)?.path);
            if run.latch(marked, branch) {
                log::info!("flow", "end marked", workspace = id, branch = run.ended.as_deref().unwrap_or_default());
            }
        }
    }

    pub(super) fn forget_moved_run_ends(&mut self) {
        for run in self.runs.list.iter_mut().filter(|run| run.ended.is_some()) {
            forget_moved_end(&mut self.projects, run);
        }
    }

    pub(super) fn forget_runs(&mut self) {
        let projects = &self.projects;
        let open = |id: u64| projects.workspace_by(id).is_some_and(Workspace::open);
        self.runs.list.retain(|run| {
            let kept = open(run.workspace) && run.members.iter().any(|m| projects.pane_by(m.pane).is_some());
            if !kept {
                log::info!("flow", "run ended", workspace = run.workspace, flow = run.flow.name);
            }
            kept
        });
        self.forget_flow_reads(None);
        self.end_flow_messages();
        self.forget_team_accounts();
    }

    pub(super) fn resume_line(
        &self,
        role: Option<&Role>,
        agent: &agents::AgentState,
        dir: Option<&Path>,
    ) -> Option<String> {
        match role {
            Some(role) if role.agent == agent.kind => {
                flows::resume(&self.config, role, agent.conversation.clone(), dir)
            }
            _ => agents::resume_line(&self.config, agent),
        }
    }

    pub(super) fn restore_run(
        &mut self,
        workspace: u64,
        saved: &RunState,
        tabs: &mut [(usize, Tab)],
        dir: Option<&Path>,
    ) {
        let mut run = Run::new(workspace, saved.flow.clone(), saved.task.clone());
        run.dir = dir.map(Path::to_path_buf);
        saved.apply_to(&mut run);
        run.id = self.take_id();
        run.progress = Progress::resumed(&run.flow, saved.stage, &saved.rounds);
        for seat in &saved.members {
            let found = tabs.iter().find(|(t, _)| *t == seat.tab).and_then(|(_, tab)| tab.panes.get(seat.pane));
            if let Some(term) = found {
                run.members.push(Member { role: seat.role.clone(), pane: term.id });
            }
        }
        log::info!("flow", "run restored", workspace = workspace, flow = run.flow.name, agents = run.members.len());
        let own = run.pane_of(flows::ORCHESTRATOR);
        if let Some(own) = own {
            let members = tabs.iter_mut().flat_map(|(_, tab)| &mut tab.panes);
            for term in members.filter(|term| term.id != own && run.role_of(term.id).is_some()) {
                term.parent = Some(Parent::pane(own));
            }
        }
        if let Some(term) = tabs.iter().flat_map(|(_, tab)| &tab.panes).find(|term| Some(term.id) == own) {
            self.brief_again(&run, term, brief::restored(&run.members, run.dir.as_deref()));
        }
        self.runs.list.push(run);
    }

    pub(super) fn brief_again(&mut self, run: &Run, term: &Term, prompt: String) {
        let briefed = |agent: &&agents::AgentState| agent.kind == run.flow.orchestrator.agent;
        let Some(agent) =
            term.resume.as_ref().filter(|_| term.resuming.is_some() && !term.agent.pending()).filter(briefed)
        else {
            return;
        };
        let Some(line) = self.resume_line(Some(&run.flow.orchestrator), agent, run.dir.as_deref()) else { return };
        self.launch_briefed(run, (term.id, term.resuming), line, prompt);
    }

    pub(super) fn launch_briefed(
        &mut self,
        run: &Run,
        (pane, until): (u64, Option<Instant>),
        line: String,
        prompt: String,
    ) {
        let spec = launch::Spec { command: line, prompt: Some(prompt), submit: true, trusted: true };
        let mut launch = Launch::new(pane, spec, Instant::now());
        launch.after = run.members.iter().map(|m| m.pane).filter(|other| *other != pane).collect();
        launch.resume = until;
        self.agents.launches.replace(launch);
    }
}
