use ratatui::layout::Rect;

use super::App;
use crate::config;
use crate::project::{Project, Workspace};
use crate::ui::{self, WorkspaceRow};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Focus {
    pub(super) project: Option<u64>,
    pub(super) workspace: Option<u64>,
    pub(super) tab: Option<u64>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct BarShown {
    pub(super) workspace: Option<(Option<u64>, u64)>,
    pub(super) tab: Option<u64>,
}

#[derive(Default)]
pub(super) struct Scrolls {
    projects: usize,
    workspaces: usize,
    agents: usize,
    bots: usize,
    tab_bar: usize,
    followed: Focus,
    followed_bar: BarShown,
    followed_lead: Vec<u16>,
    followed_pane: Option<u64>,
    pane_followed: bool,
    again: bool,
}

#[derive(Clone, Copy)]
pub(super) enum List {
    Projects,
    Workspaces,
    Agents,
    Bots,
    TabBar,
}

impl Scrolls {
    pub(super) fn of(&self, list: List) -> usize {
        match list {
            List::Projects => self.projects,
            List::Workspaces => self.workspaces,
            List::Agents => self.agents,
            List::Bots => self.bots,
            List::TabBar => self.tab_bar,
        }
    }

    pub(super) fn set(&mut self, list: List, offset: usize) {
        match list {
            List::Projects => self.projects = offset,
            List::Workspaces => self.workspaces = offset,
            List::Agents => self.agents = offset,
            List::Bots => self.bots = offset,
            List::TabBar => self.tab_bar = offset,
        }
    }

    pub(super) fn follow_again(&mut self) {
        self.followed = Focus::default();
    }

    pub(super) fn reveal_again(&mut self) {
        self.again = true;
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn forget_followed_pane(&mut self) {
        self.followed_pane = None;
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn before_first_follow(&mut self) {
        self.pane_followed = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Changes,
    Todo,
    Files,
    Flow,
    Recap,
}

impl App {
    pub(crate) fn scrolling(&self, area: Rect) -> Vec<Rect> {
        let areas = self.layout(area).shown(self.screen.nav);
        let mut columns = self.shown_panes(areas.pane);
        columns.extend([areas.changes, areas.list, areas.workspaces_list, areas.agents_list]);
        columns
    }

    fn shown_panes(&self, area: Rect) -> Vec<Rect> {
        if let Some(screen) = self.watched().and_then(|watched| watched.screen.as_ref()) {
            return screen.panes.iter().filter_map(|pane| ui::remote_rect(pane.rect, area)).collect();
        }
        let tab = self.tab().filter(|_| self.shown_remote().is_none() && !self.bots_page());
        let split = tab.and_then(|tab| Some(tab.layout_by_index()?.visible(area, tab.active)));
        split.map_or_else(|| vec![area], |panes| panes.into_iter().map(|(_, rect)| rect).collect())
    }

    pub(super) fn sidebar(&self) -> config::Sidebar {
        config::Sidebar::from_setting(&self.config.sidebar)
    }

    fn bots_shape(&self) -> ui::BotsShape {
        let unread = self.panels.bots.live.iter().map(|live| live.unread).sum();
        ui::BotsShape {
            offered: self.bots_offered(),
            marks: ui::marks_width(self.bots_thinking(), unread),
            page: self.bots_page(),
        }
    }

    pub(super) fn screen_flags(&self) -> ui::Screen {
        ui::Screen {
            changes: self.panel_shown(),
            sidebar: self.sidebar(),
            agents: self.config.agents_section,
            icon_bar: self.config.icon_bar,
            plugins: self.has_plugin_buttons(),
            machine: self.machine_label().is_some(),
            bots: self.bots_shape(),
            folded: self.screen.sections,
        }
    }

    pub(super) fn layout(&self, area: Rect) -> ui::Areas {
        ui::full_layout(area, self.screen.widths, self.screen_flags())
            .with_tab_bar(config::Tabs::from_setting(&self.config.tabs) == config::Tabs::Top)
            .with_full_screen(self.file_full_screen(), area)
    }

    pub(super) fn panel_shown(&self) -> bool {
        match self.screen.side {
            Some(Side::Changes) => self.changes_shown(),
            Some(Side::Todo | Side::Recap) => true,
            Some(Side::Files) => self.files_shown(),
            Some(Side::Flow) => self.has_run(),
            None => false,
        }
    }

    pub(super) fn show_side(&mut self, side: Option<Side>) {
        if self.screen.side == side {
            return;
        }
        match self.screen.side {
            Some(Side::Changes) => self.panels.changes.close(),
            Some(Side::Todo) => self.close_todo(),
            Some(Side::Files) => self.panels.files.close(),
            Some(Side::Flow | Side::Recap) | None => {}
        }
        self.screen.side = side;
    }

    pub(super) fn close_panel(&mut self) {
        self.panels.todo.cancel();
        self.show_side(None);
    }

    pub(super) fn pane_size(&self, area: Rect) -> (u16, u16) {
        let (pane, _) = ui::split_footer(self.layout(area).pane, self.pane_footer());
        (pane.height.max(1), pane.width.max(1))
    }

    pub(super) fn pane_footer(&self) -> bool {
        self.config.account_switcher && self.has_accounts()
    }

    pub(super) fn visible_tab(&self) -> Option<u64> {
        self.focus().tab.filter(|_| {
            self.screen.nav.is_none() && !self.file_full_screen() && self.shown_remote().is_none() && !self.bots_page()
        })
    }

    pub(super) fn focus(&self) -> Focus {
        let project = self.project();
        let workspace = project.and_then(Project::workspace);
        Focus {
            project: project.map(|p| p.id),
            workspace: workspace.map(|w| w.id),
            tab: workspace.and_then(Workspace::tab).map(|t| t.id),
        }
    }

    fn follow_pane(&mut self) {
        let pane = self.term().map(|term| term.id);
        let before = std::mem::replace(&mut self.scroll.followed_pane, pane);
        let seen = std::mem::replace(&mut self.scroll.pane_followed, true);
        if seen && before != pane && pane.is_some_and(|pane| self.reveal_agent(pane)) {
            self.clients.events.snapshots.mark_changed();
        }
    }

    pub(super) fn follow(&mut self, area: Rect) {
        self.set_queue_area(area);
        if self.focus() != self.scroll.followed {
            self.set_file_full_screen(false);
        }
        let areas = self.layout(area);
        let relayout = std::mem::take(&mut self.scroll.again)
            || areas.tree != self.screen.drawn.tree
            || areas.tab_bar.is_empty() != self.screen.drawn.tab_bar.is_empty();
        self.screen.drawn = areas;
        self.follow_pane();
        self.follow_bar(&areas, relayout);
        let focus = self.focus();
        let before = std::mem::replace(&mut self.scroll.followed, focus);
        if focus == before && !relayout {
            return;
        }
        if before.project.is_some() && (focus.project, focus.workspace) != (before.project, before.workspace) {
            self.unfold_focus();
        }
        if areas.tree {
            self.reveal_in_tree(areas.list);
            return;
        }
        if focus.project != before.project || relayout {
            self.reveal_project_row(&areas);
        }
        self.reveal_workspace_rows(&areas);
    }

    fn follow_bar(&mut self, areas: &ui::Areas, relayout: bool) {
        let now = self.bar_shown();
        let before = std::mem::replace(&mut self.scroll.followed_bar, now);
        let lead = self.bar_lead();
        let shifted = lead != self.scroll.followed_lead;
        self.scroll.followed_lead = lead;
        if now != before || shifted || relayout {
            self.reveal_in_tab_bar(areas, now.workspace != before.workspace);
        }
    }

    fn reveal_project_row(&mut self, areas: &ui::Areas) {
        let sidebar = self.sidebar_rows();
        let rows = ui::project_rows(areas.list, areas.pitch, &sidebar, self.scroll.projects);
        if let Some(i) = self.active_row(&sidebar) {
            self.scroll.projects = rows.reveal(i);
        }
    }

    fn reveal_workspace_rows(&mut self, areas: &ui::Areas) {
        let Some(project) = self.project() else { return };
        let w = project.active;
        let mut shown = vec![WorkspaceRow::Workspace(w)];
        if let Some(workspace) = project.workspace().filter(|w| !w.tabs.is_empty()) {
            shown.push(WorkspaceRow::Tab(w, workspace.active));
        }
        let tabs = self.tab_lines();
        let rows = ui::workspace_rows(&tabs);
        for row in shown {
            if let Some(i) = rows.iter().position(|r| *r == row) {
                let layout = ui::workspace_layout(areas.workspaces_list, areas.pitch, &tabs, self.scroll.workspaces);
                self.scroll.workspaces = layout.reveal(i);
            }
        }
    }

    pub(super) fn unfold_focus(&mut self) {
        let tree = self.screen.drawn.tree;
        let Some(project) = self.projects.get_mut(self.active) else { return };
        project.collapsed = false;
        if let Some(workspace) = project.workspace_mut() {
            workspace.collapsed = false;
        }
        let group = project.group;
        if tree && let Some(entry) = group.and_then(|id| self.group_mut(id)) {
            entry.collapsed = false;
        }
    }
}
