use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::layout::Rect;

use super::wait::Condition;
use super::{Asked, Asker, Handled, NO_PROJECT, Pending, Stage, Starter, Waits, deadline, json, name_of, none, sized};
use crate::accounts::Accounts;
use crate::agents;
use crate::agents::launch::{self, Launch};
use crate::agents::parent::{By, Parent};
use crate::app::App;
use crate::app::bots::Started;
use crate::app::worktrees::NewBranch;
use crate::config;
use crate::control::contract::Refusal;
use crate::control::{self, Done, Ids, Item};
use crate::error;
use crate::git;
use crate::machines::memory;
use crate::machines::send::Send;
use crate::os::fs::{canonical, canonicalize};
use crate::project::split::Dir;
use crate::project::vscode;
use crate::project::{Hierarchy, WorkspaceAt};

pub(super) struct Within {
    pub(super) timeout: Option<(Instant, f64)>,
    pub(super) named: Option<String>,
    pub(super) accounts: Accounts,
}

enum Place {
    Open(WorkspaceAt),
    Create(usize, String),
}

#[derive(Clone, Copy)]
struct Worktree<'a> {
    project: usize,
    branch: &'a str,
    fresh: Option<bool>,
}

struct Making {
    start: (launch::Spec, Option<String>),
    wait: Option<Condition>,
    named: Option<String>,
    accounts: Accounts,
    started: Started,
    timeout: Option<(Instant, f64)>,
}

pub(super) struct Then {
    start: Option<(launch::Spec, Option<String>)>,
    wait: Option<Condition>,
    focus: bool,
    view: Option<u64>,
    parent: Option<Parent>,
    named: Option<String>,
    accounts: Accounts,
    placed: bool,
    folded: bool,
    bot: Option<Starter>,
    started: Started,
}

impl Then {
    pub(super) fn accounts(&self) -> &Accounts {
        &self.accounts
    }
}

const PLACED_UNWAITED: &str = "`placed` answers once the tab is open, so it takes no `wait` or `timeout`";

const NO_AGENT: &str = "say which agent to start, such as `cornercase start claude`: settings → agents is on auto \
    and no agent runs here";

impl App {
    pub(super) fn open_request(
        &mut self,
        client: u64,
        asker: Asker,
        open: &control::Open,
        area: Option<Rect>,
    ) -> Handled {
        if let Some(group) = open.into {
            self.group_index(group).ok_or_else(|| none("group", group))?;
        }
        let wanted = config::expand_home(&open.path.to_string_lossy(), self.home.as_deref());
        if vscode::is_workspace(&wanted) {
            self.bot_imports(client)?;
            return self.import_request(asker, open, &wanted, area);
        }
        let path = canonicalize(&wanted).map_err(|e| format!("cannot open `{}`: {e}", open.path.display()))?;
        self.bot_opens(client, &path)?;
        if !path.is_dir() {
            return Err(format!("`{}` is not a folder", path.display()).into());
        }
        let p = self.open_folder(path, area)?;
        if let Some(group) = open.into {
            self.join_group(p, group);
        }
        let ids = self.shown_ids(p);
        let projection = self.show_if(asker.view, open.focus, Item::Project(self.projects[p].id))?;
        Ok(Some(json(&Done { ids, projection, ..Done::default() })))
    }

    fn import_request(&mut self, asker: Asker, open: &control::Open, file: &Path, area: Option<Rect>) -> Handled {
        let workspace = vscode::read(file).map_err(|e| e.to_string())?;
        let mut imported = self.import_workspace(workspace, open.into, sized(area)?);
        if let Some(&first) = imported.projects.first() {
            imported.projection = self.show_if(asker.view, open.focus, Item::Project(first))?;
        }
        Ok(Some(json(&imported)))
    }

    pub(in crate::app) fn open_folder(&mut self, path: PathBuf, area: Option<Rect>) -> Result<usize, String> {
        match self.projects.iter().position(|p| p.path == path && !p.closing) {
            Some(p) => Ok(p),
            None => self.add_project(path, sized(area)?).map_err(|e| e.to_string()),
        }
    }

    pub(super) fn project_of(&self, asker: Asker, id: Option<u64>) -> Result<usize, Refusal> {
        match id {
            Some(id) => self.projects.project_index(id).ok_or_else(|| none("project", id)),
            None => Ok(self.here(asker).project.ok_or(NO_PROJECT)?),
        }
    }

    pub(super) fn new_workspace_request(
        &mut self,
        client: u64,
        asker: Asker,
        new: control::NewWorkspace,
        area: Option<Rect>,
    ) -> Handled {
        if let Some(machine) = new.machine.clone() {
            return self.relay_request(client, &machine, Send::NewWorkspace(new));
        }
        let area = sized(area)?;
        let name = name_of(Some(new.name)).ok_or("the workspace needs a name")?;
        let p = self.project_of(asker, new.project)?;
        if new.worktree {
            if let Some(open) = self.workspace_on(p, &name) {
                return Err(format!("branch {name} is already open in workspace {open}").into());
            }
            let accounts = self.active_accounts();
            let (focus, view) = (new.focus, asker.view);
            let then = Then {
                start: None,
                wait: None,
                focus,
                view,
                parent: None,
                named: None,
                accounts,
                placed: false,
                folded: false,
                bot: None,
                started: Started { agent: None, arm: false },
            };
            self.create_worktree(client, Worktree { project: p, branch: &name, fresh: new.fresh }, then, None)?;
            return Ok(None);
        }
        let path = self.projects[p].path.clone();
        let workspace = self.new_workspace(area, path, Some(name), false).map_err(|e| e.to_string())?;
        let at = self.projects.push_workspace(p, workspace);
        let ids = self.ids(p, Some(at), self.projects.tab_at(p, at.index(), 0));
        let projection = self.show_if(asker.view, new.focus, Item::Tab(ids.tab.unwrap_or_default()))?;
        Ok(Some(json(&Done { ids, projection, ..Done::default() })))
    }

    pub(super) fn new_tab_request(&mut self, asked: Asked, new: control::NewTab) -> Handled {
        let Asked { client, asker, area, now } = asked;
        let area = sized(area)?;
        let at = match new.workspace {
            Some(id) => self.usable_workspace(id)?,
            None => self.here_workspace(asker)?,
        };
        let accounts = self.requested_accounts_from(asker.caller, new.profile.as_deref(), &new.accounts)?;
        let tab = self.push_tab_in(at, area, name_of(new.name), accounts).map_err(|e| e.to_string())?;
        let ids = self.ids_of_tab(tab);
        let pane = ids.pane.unwrap_or_default();
        self.adopt(pane, asker.caller);
        let agent = new.command.as_deref().and_then(|command| self.command_agent(command));
        self.tag_started(pane, asker.bot, Started { agent, arm: true });
        let projection = self.show_if(asker.view, new.focus, Item::Pane(pane))?;
        let launch = new.command.map(|command| Launch::command(pane, command, now));
        let waits =
            Waits { done: Done { ids, projection, ..Done::default() }, stage: Stage::launch(None), timeout: None };
        Ok(self.launch_within(client, launch, waits))
    }

    pub(super) fn split_request(&mut self, asked: Asked, split: control::Split) -> Handled {
        let Asked { client, asker, area, now } = asked;
        let area = sized(area)?;
        let pane = self.target(asker, split.pane, None)?;
        let at = self.projects.tab_of_pane(pane).ok_or_else(|| none("pane", pane))?;
        let (dir, way) = if split.down { (Dir::Down, "down") } else { (Dir::Right, "right") };
        let tab = self.projects.tab(at);
        if !tab.can_split(self.tab_area(tab.id, area), pane, dir) {
            return Err(format!("pane {pane} is too small to split {way}").into());
        }
        let new =
            self.split_pane(pane, dir, area, false).map_err(|e| e.to_string())?.ok_or_else(|| none("pane", pane))?;
        let ids = Ids { pane: Some(new), ..self.ids_of_tab(at) };
        self.adopt(new, asker.caller);
        let agent = split.command.as_deref().and_then(|command| self.command_agent(command));
        self.tag_started(new, asker.bot, Started { agent, arm: true });
        let projection = self.show_if(asker.view, split.focus, Item::Pane(new))?;
        let launch = split.command.map(|command| Launch::command(new, command, now));
        let waits =
            Waits { done: Done { ids, projection, ..Done::default() }, stage: Stage::launch(None), timeout: None };
        Ok(self.launch_within(client, launch, waits))
    }

    pub(super) fn start_request(&mut self, asked: Asked, start: control::Start) -> Handled {
        if let Some(machine) = start.machine.clone() {
            if memory::is_auto(&machine) {
                return self.auto_start(asked, start, false);
            }
            return self.relay_request(asked.client, &machine, Send::Start(start));
        }
        if start.placed && (start.wait || start.timeout.is_some()) {
            return Err(super::malformed(PLACED_UNWAITED));
        }
        let area = sized(asked.area)?;
        let timeout = deadline(start.timeout, asked.now)?;
        let accounts = self.requested_accounts_from(asked.asker.caller, start.profile.as_deref(), &start.accounts)?;
        if start.issue.is_some() {
            if start.wait {
                Condition::of(start.until.clone())?;
            }
            return self.start_issue_request(
                asked.client,
                asked.asker,
                start,
                Within { timeout, named: None, accounts },
            );
        }
        if start.source.is_some() {
            return Err(super::malformed("--source needs --issue"));
        }
        let asked = Asked { area: Some(area), ..asked };
        self.start_within(asked, &start, Within { timeout, named: None, accounts })
    }

    pub(super) fn start_within(&mut self, asked: Asked, start: &control::Start, within: Within) -> Handled {
        let Asked { client, asker, area, now } = asked;
        let Within { timeout, named, accounts } = within;
        let area = sized(area)?;
        let wait = start.wait.then(|| Condition::of(start.until.clone())).transpose()?;
        let (spec, kind) = self.start_spec(client, asker, start)?;
        let started = Started { agent: kind, arm: !start.wait };
        let name = name_of(start.name.clone());
        let at = match self.start_place(asker, start, named.as_deref())? {
            Place::Open(at) => at,
            Place::Create(p, branch) => {
                let making = Making { start: (spec, name), wait, named, accounts, started, timeout };
                return self.start_in_new_worktree(asked, start, (p, &branch), making);
            }
        };
        let tab = self.push_tab_in(at, area, name, accounts).map_err(|e| e.to_string())?;
        let ids = self.ids_of_tab(tab);
        let pane = ids.pane.unwrap_or_default();
        self.adopt(pane, asker.caller);
        self.tag_started(pane, asker.bot, started);
        self.fold_at_start(pane, start.folded);
        let projection = self.show_if(asker.view, start.focus, Item::Pane(pane))?;
        let launch = Launch::new(pane, spec, now);
        let done = Done { ids, projection, ..Done::default() };
        if start.placed {
            self.add_launch(Some(client), launch, None);
            return Ok(Some(json(&done)));
        }
        let waits = Waits { done, stage: Stage::launch(wait), timeout };
        Ok(self.launch_within(client, Some(launch), waits))
    }

    fn start_in_new_worktree(
        &mut self,
        asked: Asked,
        start: &control::Start,
        (project, branch): (usize, &str),
        making: Making,
    ) -> Handled {
        let Asked { client, asker, .. } = asked;
        let Making { start: begin, wait, named, accounts, started, timeout } = making;
        let (focus, view, parent, placed) = (start.focus, asker.view, self.caller_link(asker.caller), start.placed);
        let (bot, start_with, folded) = (asker.bot, Some(begin), start.folded);
        let then = Then { start: start_with, wait, focus, view, parent, named, accounts, placed, folded, bot, started };
        let at = Worktree { project, branch, fresh: start.fresh };
        self.create_worktree(client, at, then, timeout)?;
        Ok(None)
    }

    fn command_agent(&self, command: &str) -> Option<String> {
        let words: Vec<String> = command.split_whitespace().map(str::to_string).collect();
        agents::detect(&self.config, &words)
    }

    fn start_spec(
        &self,
        client: u64,
        asker: Asker,
        start: &control::Start,
    ) -> Result<(launch::Spec, Option<String>), Refusal> {
        if let Some(spec) = self.queued_spec(client) {
            return Ok((spec, None));
        }
        let kind = self.agent_kind(asker, start.agent.clone())?;
        let prompt = start.prompt.clone().filter(|p| !p.trim().is_empty());
        let (mode, model, effort) = (start.mode.as_deref(), start.model.as_deref(), start.effort.as_deref());
        let command = agents::start_line(&self.config, &kind, mode, model, effort)?;
        self.bot_starts(client, &kind, mode)?;
        self.bot_prompts(client, &kind, prompt.as_deref())?;
        Ok((launch::Spec { command, prompt, submit: true, trusted: false }, Some(kind)))
    }

    fn start_place(&mut self, asker: Asker, start: &control::Start, named: Option<&str>) -> Result<Place, Refusal> {
        if let Some(id) = start.workspace {
            return self.usable_workspace(id).map(Place::Open);
        }
        if let Some(branch) = start.worktree.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            let p = self.project_of(asker, start.project)?;
            let open = self.workspace_on(p, branch).and_then(|id| self.projects.workspace_index(id));
            if let (Some(at), Some(name)) = (open, named) {
                self.name_workspace(at, name);
            }
            return Ok(open.map_or_else(|| Place::Create(p, branch.to_string()), Place::Open));
        }
        if let Some(project) = start.project {
            return self.root_workspace(project).map(Place::Open);
        }
        Ok(Place::Open(self.here_workspace(asker)?))
    }

    fn root_workspace(&mut self, project: u64) -> Result<WorkspaceAt, Refusal> {
        let p = self.projects.project_index(project).ok_or_else(|| none("project", project))?;
        let path = self.projects[p].path.clone();
        if let Some(at) = self.projects.find_workspace(p, |workspace| workspace.open() && workspace.path == path) {
            return Ok(at);
        }
        let id = self.take_id();
        Ok(self.projects.push_workspace(p, crate::project::Workspace::new(id, path, None, false)))
    }

    fn name_workspace(&mut self, at: WorkspaceAt, name: &str) {
        let workspace = self.projects.workspace_mut(at);
        if workspace.name.is_none() {
            workspace.name = Some(name.to_string());
        }
    }

    pub(in crate::app) fn adopt(&mut self, pane: u64, caller: Option<u64>) {
        let link = self.caller_link(caller);
        self.link(pane, link);
    }

    pub(in crate::app) fn fold_at_start(&mut self, pane: u64, folded: bool) {
        if let Some(term) = self.projects.pane_by_mut(pane).filter(|_| folded) {
            term.fold = Some(By::Start);
        }
    }

    pub(in crate::app) fn caller_link(&mut self, caller: Option<u64>) -> Option<Parent> {
        let term = self.projects.pane_by_mut(caller?)?;
        let _ = term.see_agent(&self.config);
        Some(Parent { pane: term.id, by: term.running().by()? })
    }

    pub(in crate::app) fn link(&mut self, pane: u64, parent: Option<Parent>) {
        let parent = parent.filter(|parent| parent.pane != pane && self.projects.pane_by(parent.pane).is_some());
        if let Some(term) = self.projects.pane_by_mut(pane) {
            term.parent = parent;
        }
    }

    pub(in crate::app) fn agent_kind(&self, asker: impl Into<Asker>, agent: Option<String>) -> Result<String, String> {
        let kinds = agents::kinds(&self.config);
        if let Some(agent) = agent {
            return if kinds.contains(&agent) {
                Ok(agent)
            } else {
                Err(format!(
                    "unknown agent `{agent}`; cornercase knows {}, and more can be added with agent_commands in \
                     config.json",
                    kinds.join(", ")
                ))
            };
        }
        let running = self.here(asker).pane.and_then(|id| self.projects.pane_by(id));
        let running = running.and_then(|term| agents::detect(&self.config, &term.foreground_args()));
        agents::resolve(&self.config, None, running.as_deref()).ok_or_else(|| NO_AGENT.to_string())
    }

    fn create_worktree(
        &mut self,
        client: u64,
        at: Worktree,
        then: Then,
        timeout: Option<(Instant, f64)>,
    ) -> Result<(), String> {
        let Worktree { project: p, branch, fresh } = at;
        let project = &self.projects[p];
        if !git::is_repo_root(&project.path) {
            return Err(format!("project {} is not the root of a git repository, so it has no worktrees", project.id));
        }
        let key = self.clients.requests.key();
        let fresh = self.fresh_within(fresh, false);
        self.spawn_worktree(p, NewBranch { name: branch.to_string(), fresh }, None, Some(key));
        let waits = Waits { done: Done::default(), stage: Stage::Worktree(Box::new(then)), timeout };
        self.clients.requests.push(client, key, waits);
        Ok(())
    }

    pub(in crate::app) fn worktree_ready(
        &mut self,
        key: u64,
        project: u64,
        result: error::Result<PathBuf>,
        area: Rect,
    ) {
        let found =
            self.clients.requests.pending.iter().position(|p| p.key == key && matches!(p.stage, Stage::Worktree(_)));
        let Some(i) = found else { return };
        let mut pending = self.clients.requests.pending.remove(i);
        let Stage::Worktree(then) = std::mem::replace(&mut pending.stage, Stage::launch(None)) else {
            return;
        };
        let then = *then;
        let opened =
            self.worktree_place(project, result).and_then(|place| self.open_worktree(place, then, area, &mut pending));
        match opened {
            Ok(true) => self.clients.requests.pending.push(pending),
            Ok(false) => self.answer(pending.client, Ok(json(&pending.done))),
            Err(message) => self.answer(pending.client, Err(message)),
        }
    }

    fn worktree_place(&mut self, project: u64, result: error::Result<PathBuf>) -> Result<WorkspaceAt, String> {
        let path = canonical(result.map_err(|e| e.to_string())?);
        let p = self.projects.project_index(project).ok_or_else(|| format!("project {project} closed"))?;
        Ok(self.worktree_workspace(p, path))
    }

    fn open_worktree(
        &mut self,
        at: WorkspaceAt,
        then: Then,
        area: Rect,
        pending: &mut Pending,
    ) -> Result<bool, String> {
        if let Some(name) = &then.named {
            self.name_workspace(at, name);
        }
        let launch = match then.start {
            Some((spec, name)) => {
                let tab = self.push_setup_tab_in(at, area, name, then.accounts.clone()).map_err(|e| e.to_string())?;
                Some((spec, tab))
            }
            None if self.projects.workspace(at).tabs.is_empty() => {
                self.push_setup_tab_in(at, area, None, then.accounts.clone()).map_err(|e| e.to_string())?;
                None
            }
            None => None,
        };
        let tab = launch.as_ref().map_or_else(|| self.projects.active_tab(at), |(_, tab)| Some(*tab));
        pending.done.ids = self.ids(at.project(), Some(at), tab);
        let pane = pending.done.ids.pane.unwrap_or_default();
        if launch.is_some() {
            self.link(pane, then.parent);
            self.tag_started(pane, then.bot, then.started.clone());
            self.fold_at_start(pane, then.folded);
        }
        if then.focus {
            pending.done.projection = self.focus_in_view(then.view, pane)?;
        }
        let Some((spec, _)) = launch else {
            return Ok(self.settle_worktree(at, pending));
        };
        let launch = Launch::new(pane, spec, Instant::now());
        if then.placed {
            self.add_launch(pending.client, launch, None);
            return Ok(false);
        }
        self.add_launch(pending.client, launch, Some(pending.key));
        pending.stage = Stage::launch(then.wait);
        Ok(true)
    }

    fn settle_worktree(&self, at: WorkspaceAt, pending: &mut Pending) -> bool {
        let workspace = self.projects.workspace(at);
        if workspace.setting_up() {
            pending.stage = Stage::Setup(workspace.id);
        }
        workspace.setting_up()
    }
}
