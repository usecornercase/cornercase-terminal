use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::agents::AgentState;
use crate::agents::parent::Conversation;
use crate::changes::{Mode, Scope};
use crate::flows::run::{RoleWorktree, Run};
use crate::flows::{Flow, folder};
use crate::issues::People;
use crate::os::fs::simplified;
use crate::project::group::GroupEntry;
use crate::project::split::Node;
use crate::project::{Hierarchy, Project, Tab, Workspace};
use crate::term::Term;

pub(crate) const VERSION: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Section {
    Projects,
    Workspaces,
    Agents,
}

impl Section {
    pub(crate) const ALL: [Self; 3] = [Self::Projects, Self::Workspaces, Self::Agents];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Projects => "projects",
            Self::Workspaces => "workspaces",
            Self::Agents => "agents",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Sections {
    pub(crate) projects: bool,
    pub(crate) workspaces: bool,
    pub(crate) agents: bool,
}

impl Sections {
    pub(crate) fn folded(self, section: Section) -> bool {
        match section {
            Section::Projects => self.projects,
            Section::Workspaces => self.workspaces,
            Section::Agents => self.agents,
        }
    }

    pub(crate) fn set(&mut self, section: Section, folded: bool) {
        match section {
            Section::Projects => self.projects = folded,
            Section::Workspaces => self.workspaces = folded,
            Section::Agents => self.agents = folded,
        }
    }

    pub(crate) fn listed(self) -> Vec<Section> {
        Section::ALL.into_iter().filter(|section| self.folded(*section)).collect()
    }

    pub(crate) fn of(folded: &[Section]) -> Self {
        let mut sections = Self::default();
        for section in folded {
            sections.set(*section, true);
        }
        sections
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Widths {
    pub(crate) projects: u16,
    pub(crate) workspaces: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) changes: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stack: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) agents: Option<u16>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct State {
    pub(crate) version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) groups: Vec<GroupEntry>,
    pub(crate) projects: Vec<ProjectState>,
    pub(crate) active: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) widths: Option<Widths>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) issues: Option<IssuesState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) changes: Option<ChangesState>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) todo: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) files: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) flow: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) collapsed_sections: Vec<Section>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChangesState {
    #[serde(default)]
    pub(crate) open: bool,
    #[serde(default)]
    pub(crate) mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scope: Option<Scope>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct IssuesState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tab: Option<String>,
    #[serde(default)]
    pub(crate) closed: bool,
    #[serde(default)]
    pub(crate) people: People,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ProjectState {
    pub(crate) path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<usize>,
    pub(crate) workspaces: Vec<WorkspaceState>,
    #[serde(default)]
    pub(crate) active: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) collapsed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct WorkspaceState {
    pub(crate) path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) worktree: bool,
    pub(crate) tabs: Vec<TabState>,
    #[serde(default)]
    pub(crate) active: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) base: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) collapsed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) run: Option<RunState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) role_worktrees: Vec<RoleWorktree>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) run_dirs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) closed: Option<ClosedState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) discord_post: Option<DiscordPost>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DiscordPost {
    pub(crate) channel: i64,
    pub(crate) thread: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ClosedState {
    pub(crate) tabs: Vec<TabState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) run: Option<RunState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ClosedAgent {
    pub(crate) kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) cut: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunState {
    pub(crate) flow: Flow,
    pub(crate) task: String,
    #[serde(default)]
    pub(crate) members: Vec<SeatState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stage: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rounds: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ended: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) close_when_merged: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exits_told: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) personas: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SeatState {
    pub(crate) role: String,
    pub(crate) tab: usize,
    #[serde(default)]
    pub(crate) pane: usize,
}

fn folder_name(dir: &Path) -> Option<String> {
    dir.file_name().and_then(|name| name.to_str()).map(str::to_string)
}

impl RunState {
    pub(crate) fn of(run: &Run, workspace: &Workspace) -> Self {
        let place =
            |id: u64| workspace.tabs.iter().enumerate().find_map(|(t, tab)| tab.index_of(id).map(|pane| (t, pane)));
        let members = run
            .members
            .iter()
            .filter_map(|m| place(m.pane).map(|(tab, pane)| SeatState { role: m.role.clone(), tab, pane }))
            .collect();
        Self::seated(run, members)
    }

    pub(crate) fn seated(run: &Run, members: Vec<SeatState>) -> Self {
        Self {
            flow: run.flow.clone(),
            task: run.task.clone(),
            members,
            stage: run.progress.active,
            rounds: run.progress.all_rounds().to_vec(),
            dir: run.dir.as_deref().and_then(folder_name),
            ended: run.ended.clone(),
            close_when_merged: run.close_when_merged,
            free_builds: run.free_builds,
            exits_told: run.exits_told.clone(),
            personas: run.personas.clone(),
        }
    }

    pub(crate) fn apply_to(&self, run: &mut Run) {
        run.ended.clone_from(&self.ended);
        run.close_when_merged = self.close_when_merged;
        run.free_builds = self.free_builds;
        run.exits_told.clone_from(&self.exits_told);
        run.personas.clone_from(&self.personas);
    }

    pub(crate) fn role_at(&self, tab: usize, pane: usize) -> Option<&crate::flows::Role> {
        let seat = self.members.iter().find(|seat| (seat.tab, seat.pane) == (tab, pane))?;
        self.flow.role(&seat.role)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TabState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    pub(crate) panes: Vec<PaneState>,
    #[serde(default)]
    pub(crate) active: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) layout: Option<Node<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "each flag is its own key in the saved session")]
pub(crate) struct PaneState {
    pub(crate) cwd: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) right_clicks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) agent: Option<AgentState>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) done: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parent_conversation: Option<Conversation>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) collapsed: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) accounts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) closed: Option<ClosedAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) exited_agent: Option<AgentState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) bot: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) asleep: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) conversation_files: Vec<(PathBuf, PathBuf)>,
}

impl WorkspaceState {
    pub(crate) fn plain(path: PathBuf, cwds: Vec<Option<PathBuf>>, active: usize) -> Self {
        let tabs = cwds.into_iter().map(|cwd| TabState {
            name: None,
            panes: vec![PaneState::at(cwd)],
            active: 0,
            layout: None,
        });
        Self {
            path,
            name: None,
            worktree: false,
            tabs: tabs.collect(),
            active,
            base: None,
            collapsed: false,
            run: None,
            role_worktrees: Vec::new(),
            run_dirs: Vec::new(),
            closed: None,
            discord_post: None,
        }
    }
}

impl PaneState {
    pub(crate) fn at(cwd: Option<PathBuf>) -> Self {
        Self {
            cwd,
            right_clicks: false,
            agent: None,
            done: false,
            pending: false,
            id: None,
            parent: None,
            parent_conversation: None,
            collapsed: false,
            accounts: BTreeMap::new(),
            closed: None,
            exited_agent: None,
            bot: None,
            asleep: false,
            conversation_files: Vec::new(),
        }
    }
}

pub(crate) fn named_parents<'a>(projects: &[Project], closed: impl Iterator<Item = &'a TabState>) -> HashSet<u64> {
    let ids: HashSet<u64> = projects.terms().map(|term| term.id).collect();
    let kept = closed.flat_map(|tab| &tab.panes).filter_map(|pane| pane.parent);
    projects
        .terms()
        .filter_map(|term| term.parent.as_ref().filter(|parent| parent.by.lasts()).map(|parent| parent.pane))
        .chain(kept)
        .filter(|parent| ids.contains(parent))
        .collect()
}

impl ProjectState {
    pub(crate) fn of(project: &Project, group: Option<usize>, runs: &[Run], parents: &HashSet<u64>) -> Self {
        let run = |id: u64| runs.iter().find(|run| run.workspace == id);
        Self {
            path: project.path.clone(),
            name: project.name.clone(),
            group,
            workspaces: project.workspaces.iter().map(|w| WorkspaceState::of(w, run(w.id), parents)).collect(),
            active: project.active,
            collapsed: project.collapsed,
        }
    }
}

impl ProjectState {
    pub(crate) fn restore(&self, id: u64, path: PathBuf, group: Option<u64>, workspaces: Vec<Workspace>) -> Project {
        let mut project = Project::new(id, path, self.name.clone());
        project.group = group;
        project.collapsed = self.collapsed;
        project.active = self.active.min(workspaces.len().saturating_sub(1));
        project.workspaces = workspaces;
        project
    }
}

impl WorkspaceState {
    pub(crate) fn restore(&self, id: u64, path: PathBuf, tabs: Vec<Tab>, runs: &Path) -> Workspace {
        let mut workspace = Workspace::new(id, path, self.name.clone(), self.worktree);
        workspace.base.clone_from(&self.base);
        workspace.collapsed = self.collapsed;
        workspace.role_worktrees.clone_from(&self.role_worktrees);
        workspace.active = self.active.min(tabs.len().saturating_sub(1));
        workspace.tabs = tabs;
        workspace.run_dirs =
            self.run_dirs.iter().filter(|name| folder::valid(name)).map(|name| runs.join(name)).collect();
        workspace
    }
}

impl TabState {
    pub(crate) fn restore(&self, id: u64, panes: Vec<Term>) -> Tab {
        let mut tab = Tab::restored(id, self.name.clone(), panes, self.layout.as_ref());
        tab.active = self.active.min(tab.panes.len() - 1);
        tab.right_clicks =
            self.panes.iter().zip(&tab.panes).filter(|(s, _)| s.right_clicks).map(|(_, t)| t.id).collect();
        tab
    }
}

impl WorkspaceState {
    pub(crate) fn of(workspace: &Workspace, run: Option<&Run>, parents: &HashSet<u64>) -> Self {
        Self {
            path: workspace.path.clone(),
            name: workspace.name.clone(),
            worktree: workspace.worktree,
            base: workspace.base.clone(),
            tabs: workspace.tabs.iter().map(|tab| TabState::of(tab, parents)).collect(),
            active: workspace.active,
            collapsed: workspace.collapsed,
            run: run.map(|run| RunState::of(run, workspace)),
            role_worktrees: workspace.role_worktrees.clone(),
            run_dirs: workspace.run_dirs.iter().filter_map(|dir| folder_name(dir)).collect(),
            closed: None,
            discord_post: None,
        }
    }
}

impl TabState {
    pub(crate) fn of(tab: &Tab, parents: &HashSet<u64>) -> Self {
        Self {
            name: tab.name.clone(),
            panes: tab
                .panes
                .iter()
                .map(|term| {
                    let saved = term.parent.as_ref().filter(|p| p.by.lasts() && parents.contains(&p.pane));
                    PaneState {
                        cwd: term.cwd(),
                        right_clicks: tab.right_clicks_to_pane(term.id),
                        agent: term.resume.clone(),
                        done: term.resume.is_some() && term.agent.unseen(),
                        pending: term.resume.is_some() && term.agent.pending(),
                        id: parents.contains(&term.id).then_some(term.id),
                        parent: saved.map(|p| p.pane),
                        parent_conversation: saved.and_then(|p| p.by.conversation()).cloned(),
                        collapsed: term.kept_fold(),
                        accounts: term.accounts().chosen(),
                        closed: None,
                        exited_agent: term.exited_agent.clone(),
                        bot: term.bot.clone(),
                        asleep: term.asleep() && term.resume.is_some(),
                        conversation_files: term
                            .resume
                            .as_ref()
                            .filter(|_| term.asleep())
                            .and_then(|_| term.conversation_files())
                            .unwrap_or_default(),
                    }
                })
                .collect(),
            active: tab.active,
            layout: (tab.panes.len() > 1).then(|| tab.layout_by_index()).flatten(),
        }
    }
}

impl State {
    fn folded(self) -> Self {
        let active = self.active;
        let projects = self.projects.into_iter().enumerate().map(|(i, p)| ProjectState { collapsed: i != active, ..p });
        Self { version: VERSION, projects: projects.collect(), ..self }
    }

    fn plain_paths(self) -> Self {
        let projects = self.projects.into_iter().map(ProjectState::plain_paths).collect();
        Self { projects, ..self }
    }
}

impl ProjectState {
    fn plain_paths(self) -> Self {
        let workspaces = self.workspaces.into_iter().map(WorkspaceState::plain_paths).collect();
        Self { path: simplified(self.path), workspaces, ..self }
    }
}

impl WorkspaceState {
    fn plain_paths(self) -> Self {
        let trees = self.role_worktrees.into_iter().map(|tree| RoleWorktree { path: simplified(tree.path), ..tree });
        let closed = self.closed.map(|closed| ClosedState { tabs: plain_cwds(closed.tabs), ..closed });
        let tabs = plain_cwds(self.tabs);
        Self { path: simplified(self.path), tabs, role_worktrees: trees.collect(), closed, ..self }
    }
}

fn plain_cwds(tabs: Vec<TabState>) -> Vec<TabState> {
    let plain = |pane: PaneState| PaneState { cwd: pane.cwd.map(simplified), ..pane };
    tabs.into_iter().map(|tab| TabState { panes: tab.panes.into_iter().map(plain).collect(), ..tab }).collect()
}

#[derive(Deserialize)]
struct Versioned {
    version: u32,
}

#[derive(Deserialize)]
struct V2State {
    workspaces: Vec<V2Workspace>,
    active: usize,
}

#[derive(Deserialize)]
struct V2Workspace {
    path: PathBuf,
    #[serde(default)]
    name: Option<String>,
    terminals: Vec<PaneState>,
    #[serde(default)]
    active: usize,
}

impl From<V2State> for State {
    fn from(old: V2State) -> Self {
        let projects = old
            .workspaces
            .into_iter()
            .map(|w| {
                let cwds = w.terminals.into_iter().map(|t| t.cwd).collect();
                let workspace = WorkspaceState::plain(w.path.clone(), cwds, w.active);
                ProjectState {
                    path: w.path,
                    name: w.name,
                    group: None,
                    workspaces: vec![workspace],
                    active: 0,
                    collapsed: false,
                }
            })
            .collect();
        Self {
            version: VERSION,
            groups: Vec::new(),
            projects,
            active: old.active,
            widths: None,
            issues: None,
            changes: None,
            todo: false,
            files: false,
            flow: false,
            collapsed_sections: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct V1State {
    terminals: Vec<V1Term>,
    active: usize,
}

#[derive(Deserialize)]
struct V1Term {
    cwd: Option<PathBuf>,
    #[serde(default)]
    name: Option<String>,
}

impl From<V1State> for V2State {
    fn from(old: V1State) -> Self {
        let mut active = 0;
        let mut workspaces = Vec::new();
        for (i, term) in old.terminals.into_iter().enumerate() {
            let Some(cwd) = term.cwd else { continue };
            if i <= old.active {
                active = workspaces.len();
            }
            let terminals = vec![PaneState::at(Some(cwd.clone()))];
            workspaces.push(V2Workspace { path: cwd, name: term.name, terminals, active: 0 });
        }
        Self { workspaces, active }
    }
}

pub(crate) fn load(path: &Path) -> Option<State> {
    let text = std::fs::read_to_string(path).ok()?;
    parsed(&text).map(State::plain_paths)
}

fn parsed(text: &str) -> Option<State> {
    match serde_json::from_str::<Versioned>(text).ok()?.version {
        VERSION => serde_json::from_str(text).ok(),
        3 | 4 => serde_json::from_str::<State>(text).ok().map(State::folded),
        2 => serde_json::from_str::<V2State>(text).ok().map(|v2| State::from(v2).folded()),
        1 => serde_json::from_str::<V1State>(text).ok().map(|v1| State::from(V2State::from(v1)).folded()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
