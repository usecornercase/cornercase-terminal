use crossterm::event::MouseEvent;
use ratatui::layout::{Position, Rect};

use super::App;
use super::close_agent::CloseAgent;
use super::closed_agents::dialog::{CLOSE_AGENTS_SUBMIT, CloseAgents, FORGET_SUBMIT};
use super::context_dialog::REFRESH;
use super::flow_panel::{COPY, FlowAccountNow, RESTART_NOW, Shown};
use super::flows_dialog::flows_view;
use super::issues_dialog::{room, view};
use super::menus::MenuAction;
use super::menus::Target;
use super::merge_check::CHECK_AGAIN;
use super::pull_requests::{COPY_LINK, DONE};
use super::settings_dialog::settings_view;
use super::start_flow_dialog::start_flow_view;
use super::update_dialog::UpdateStep;
use super::worktrees::{Check, removal_submit};
use crate::agents::Known;
use crate::changes::{self, BranchPicker};
use crate::editor::Editor;
use crate::error::Result;
use crate::flows::dialog::Dialog;
use crate::flows::start::Start;
use crate::git::worktree;
use crate::issues::browser::Browser;
use crate::machines::run_on::RunOn;
use crate::messenger::Via;
use crate::project::picker::Picker;
use crate::project::search::Finder;
use crate::settings::Settings;
use crate::shortcuts::Group as KeysGroup;
use crate::time;
use crate::ui;

pub(super) const CREATE_SUBMIT: &str = "create";

pub(super) const RENAME_SUBMIT: &str = "rename";

pub(super) const OPEN_SUBMIT: &str = "open";

pub(super) const REMOVE_SUBMIT: &str = "remove";

pub(super) const DELETE_SUBMIT: &str = "delete";

pub(super) const CLOSE_SUBMIT: &str = "close";

pub(super) const PAUSE_SUBMIT: &str = "pause";

pub(super) const END_RUN_SUBMIT: &str = "end run";

pub(super) const FORCE_REMOVE_SUBMIT: &str = "remove anyway";

pub(super) const DISCARD_SUBMIT: &str = "discard";

pub(super) const UNLOCK_SUBMIT: &str = "unlock and remove";

pub(super) const UPDATE_SUBMIT: &str = "update";

pub(super) const RETRY_UPDATE_SUBMIT: &str = "try again";

pub(super) const RESTART_SUBMIT: &str = "restart now";

pub(super) const LATER: &str = "later";

const COPY_COMMAND_SUBMIT: &str = "copy command";

#[derive(Debug)]
pub(super) enum Overlay {
    Menu {
        at: Position,
        actions: Vec<MenuAction>,
    },
    NewGroup {
        input: Editor,
    },
    GroupStyle {
        group: u64,
    },
    DeleteGroup {
        group: u64,
    },
    CloseProject {
        project: u64,
    },
    CloseWorkspace {
        project: u64,
        workspace: u64,
    },
    CloseTab {
        project: u64,
        workspace: u64,
        tab: u64,
    },
    ClosePane {
        pane: u64,
    },
    NewWorkspace {
        project: u64,
        input: Editor,
        worktree: Option<bool>,
        error: Option<String>,
        creating: bool,
        run_on: Option<RunOn>,
    },
    Settings(Box<Settings>),
    ShareSettings(Box<crate::settings::share::dialog::Dialog>),
    Machine(Box<crate::machines::form::Form>),
    CloneOnMachine(Box<super::clone_on_machine::Cloning>),
    RemoveAccount {
        kind: Known,
        name: String,
    },
    DiscardChanges(changes::discard::Target),
    Flows {
        dialog: Box<Dialog>,
        back: Option<Box<Overlay>>,
    },
    StartFlow {
        start: Box<Start>,
        back: Option<Box<Overlay>>,
    },
    ProjectSettings(Box<crate::project::settings::Form>),
    Rename {
        target: Target,
        input: Editor,
    },
    RemoveWorkspace {
        project: u64,
        workspace: u64,
        check: Check,
        lock: Option<worktree::Lock>,
    },
    Picker {
        picker: Picker,
        group: Option<u64>,
    },
    Issues(Box<Browser>),
    Queue(Box<crate::queue::form::Form>),
    QueueList(Box<crate::queue::dialog::Dialog>),
    BotForm(Box<crate::bots::form::Form>),
    RenameBot {
        bot: u64,
        input: Editor,
        error: Option<String>,
    },
    RemoveBot {
        bot: u64,
    },
    OpenLink {
        bot: u64,
        url: String,
    },
    Search(Finder),
    Update(UpdateStep),
    Restart,
    Usage,
    Remote,
    PhoneAppCode,
    Pairing(Via),
    Forum(Via),
    Branches(BranchPicker),
    PullRequest {
        workspace: u64,
        scroll: usize,
    },
    MergeCheck {
        workspace: u64,
        scroll: usize,
    },
    Context {
        pane: u64,
        scroll: usize,
    },
    FlowMessage {
        workspace: u64,
        shown: Shown,
        scroll: usize,
    },
    QueueResult(Box<super::queue_result_dialog::Dialog>),
    Keys(Option<KeysGroup>),
    Worktrees(Box<crate::worktrees::Dialog>),
    Ports(Box<crate::ports::dialog::Dialog>),
    BotRoutines(Box<crate::bots::routines::Dialog>),
    BotSecrets(Box<super::bots::Secrets>),
    BotAsk(Box<crate::bots::asks::Form>),
    BotMemory(Box<crate::bots::memory::Dialog>),
    Processes(Box<crate::processes::dialog::Dialog>),
    CloseAgent(Box<CloseAgent>),
    CloseAgents(Box<CloseAgents>),
    FlowAccountNow(Box<FlowAccountNow>),
    ForgetAgents {
        project: u64,
        workspace: u64,
    },
    Popup(Box<super::plugin_popup::Popup>),
    MachineWorkspace(Box<super::machine_links::acting::dialog::Dialog>),
    Star,
}

impl Overlay {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Menu { .. } => "menu",
            Self::NewGroup { .. } => "new group",
            Self::GroupStyle { .. } => "group style",
            Self::DeleteGroup { .. } => "delete group",
            Self::CloseProject { .. } => "close project",
            Self::CloseWorkspace { .. } => "close workspace",
            Self::CloseTab { .. } => "close tab",
            Self::ClosePane { .. } => "close pane",
            Self::NewWorkspace { .. } => "new workspace",
            Self::Settings(_) | Self::ShareSettings(_) => self.settings_name(),
            Self::Machine(_) | Self::CloneOnMachine(_) | Self::MachineWorkspace(_) => self.machine_name(),
            Self::RemoveAccount { .. } => "remove account",
            Self::DiscardChanges(_) => "discard changes",
            Self::Flows { .. } => "flows",
            Self::StartFlow { .. } => "start flow",
            Self::ProjectSettings(_) => "project settings",
            Self::Rename { .. } => "rename",
            Self::BotForm(_) | Self::RenameBot { .. } | Self::RemoveBot { .. } | Self::BotMemory(_) => self.bot_name(),
            Self::OpenLink { .. } => "open link",
            Self::RemoveWorkspace { .. } => "remove workspace",
            Self::Picker { .. } => "folder picker",
            Self::Issues(_) => "issues",
            Self::Queue(_) | Self::QueueList(_) | Self::QueueResult(_) => self.queue_name(),
            Self::Search(_) => "search",
            Self::Update(_) => "update",
            Self::Usage | Self::Remote | Self::PhoneAppCode => self.access_name(),
            Self::Pairing(via) => via.target(),
            Self::Forum(_) => "forum",
            Self::Branches(_) => "branches",
            Self::Restart => "restart",
            Self::PullRequest { .. } | Self::MergeCheck { .. } | Self::FlowMessage { .. } | Self::Context { .. } => {
                self.notes_name()
            }
            Self::Worktrees(_) | Self::Ports(_) | Self::Processes(_) | Self::BotRoutines(_) => self.listing_name(),
            Self::CloseAgent(_) | Self::CloseAgents(_) | Self::ForgetAgents { .. } | Self::FlowAccountNow(_) => {
                self.agents_name()
            }
            Self::Popup(_) | Self::Star | Self::Keys(_) | Self::BotSecrets(_) | Self::BotAsk(_) => self.misc_name(),
        }
    }

    fn misc_name(&self) -> &'static str {
        match self {
            Self::Popup(_) => "plugin popup",
            Self::Star => "star",
            Self::Keys(_) => "keys",
            Self::BotAsk(_) => "bot ask",
            _ => "bot secrets",
        }
    }

    fn bot_name(&self) -> &'static str {
        match self {
            Self::BotForm(form) if form.editing.is_some() => "edit bot",
            Self::BotForm(_) => "new bot",
            Self::RenameBot { .. } => "rename bot",
            Self::BotMemory(_) => "bot memory",
            _ => "remove bot",
        }
    }

    fn access_name(&self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::Remote => "remote",
            _ => "phone app",
        }
    }

    fn agents_name(&self) -> &'static str {
        match self {
            Self::CloseAgent(_) => "close agent",
            Self::CloseAgents(_) => "close agents",
            Self::FlowAccountNow(_) => "restart the team now",
            _ => "forget agents",
        }
    }

    pub(super) fn is_form_dialog(&self) -> bool {
        matches!(
            self,
            Self::Queue(_)
                | Self::BotForm(_)
                | Self::Settings(_)
                | Self::ShareSettings(_)
                | Self::Machine(_)
                | Self::CloneOnMachine(_)
                | Self::ProjectSettings(_)
                | Self::BotAsk(_)
                | Self::BotMemory(_)
        )
    }

    fn is_listing(&self) -> bool {
        matches!(
            self,
            Self::Worktrees(_) | Self::Ports(_) | Self::Processes(_) | Self::BotRoutines(_) | Self::QueueList(_)
        )
    }

    pub(super) fn closes_from_outside(&self) -> bool {
        !matches!(self, Self::Popup(_) | Self::Star)
    }

    fn listing_name(&self) -> &'static str {
        match self {
            Self::Worktrees(_) => "worktrees",
            Self::Ports(_) => "ports",
            Self::BotRoutines(_) => "bot routines",
            _ => "processes",
        }
    }

    fn machine_name(&self) -> &'static str {
        match self {
            Self::MachineWorkspace(dialog) => dialog.name(),
            Self::CloneOnMachine(_) => "clone on machine",
            _ => "machine",
        }
    }

    fn settings_name(&self) -> &'static str {
        match self {
            Self::ShareSettings(_) => "share settings",
            _ => "settings",
        }
    }

    fn queue_name(&self) -> &'static str {
        match self {
            Self::QueueResult(_) => "queue result",
            Self::Queue(_) => "queue form",
            _ => "queue",
        }
    }

    fn notes_name(&self) -> &'static str {
        match self {
            Self::PullRequest { .. } => "pull request",
            Self::MergeCheck { .. } => "merge check",
            Self::Context { .. } => "context",
            _ => "flow message",
        }
    }

    pub(super) fn names_group(&self, id: u64) -> bool {
        match self {
            Self::GroupStyle { group } | Self::DeleteGroup { group } => *group == id,
            Self::Rename { target, .. } => *target == Target::Group(id),
            Self::Picker { group, .. } => *group == Some(id),
            Self::Menu { actions, .. } => actions.iter().any(|action| match action {
                MenuAction::GroupStyle(group) | MenuAction::DeleteGroup(group) | MenuAction::AddProject(group) => {
                    *group == id
                }
                MenuAction::SetGroup(_, group) => *group == Some(id),
                MenuAction::Rename(target) => *target == Target::Group(id),
                _ => false,
            }),
            _ => false,
        }
    }

    fn is_form(&self) -> bool {
        matches!(
            self,
            Overlay::NewGroup { .. }
                | Overlay::NewWorkspace { .. }
                | Overlay::Rename { .. }
                | Overlay::RemoveWorkspace { .. }
                | Overlay::RemoveAccount { .. }
                | Overlay::DiscardChanges(_)
                | Overlay::DeleteGroup { .. }
                | Overlay::CloseProject { .. }
                | Overlay::CloseWorkspace { .. }
                | Overlay::CloseTab { .. }
                | Overlay::ClosePane { .. }
                | Overlay::ForgetAgents { .. }
                | Overlay::MachineWorkspace(_)
                | Overlay::RenameBot { .. }
                | Overlay::RemoveBot { .. }
                | Overlay::OpenLink { .. }
        ) || matches!(self, Overlay::BotSecrets(secrets) if secrets.is_form())
    }

    pub(super) fn submit_label(&self) -> &'static str {
        match self {
            Self::Rename { .. } | Self::RenameBot { .. } => RENAME_SUBMIT,
            Self::RemoveWorkspace { check, lock, .. } => removal_submit(*check, lock.is_some()),
            Self::MachineWorkspace(dialog) => dialog.submit_label(),
            Self::RemoveAccount { .. } | Self::RemoveBot { .. } => REMOVE_SUBMIT,
            Self::BotSecrets(secrets) => secrets.submit_label(),
            Self::DiscardChanges(_) => DISCARD_SUBMIT,
            Self::DeleteGroup { .. } => DELETE_SUBMIT,
            Self::CloseAgents(_) => CLOSE_AGENTS_SUBMIT,
            Self::FlowAccountNow(_) => RESTART_NOW,
            Self::ForgetAgents { .. } => FORGET_SUBMIT,
            Self::CloseAgent(dialog) if dialog.pause.is_some() => PAUSE_SUBMIT,
            Self::CloseProject { .. }
            | Self::CloseWorkspace { .. }
            | Self::CloseTab { .. }
            | Self::ClosePane { .. }
            | Self::CloseAgent(_) => CLOSE_SUBMIT,
            Self::Update(UpdateStep::Failed(_)) => RETRY_UPDATE_SUBMIT,
            Self::Update(UpdateStep::Installed) | Self::Restart => RESTART_SUBMIT,
            Self::Update(UpdateStep::Manual(_)) => COPY_COMMAND_SUBMIT,
            Self::Update(_) => UPDATE_SUBMIT,
            Self::PullRequest { .. } => COPY_LINK,
            Self::MergeCheck { .. } => CHECK_AGAIN,
            Self::Context { .. } => REFRESH,
            Self::FlowMessage { .. } | Self::QueueResult(_) => COPY,
            Self::OpenLink { .. } => OPEN_SUBMIT,
            _ => CREATE_SUBMIT,
        }
    }

    pub(super) fn cancel_label(&self) -> &'static str {
        match self {
            Self::Update(UpdateStep::Installed) => LATER,
            Self::PullRequest { .. }
            | Self::MergeCheck { .. }
            | Self::FlowMessage { .. }
            | Self::Context { .. }
            | Self::QueueResult(_) => DONE,
            _ => ui::CANCEL_LABEL,
        }
    }

    pub(super) fn input(&mut self) -> Option<&mut Editor> {
        match self {
            Self::NewWorkspace { input, creating: false, .. }
            | Self::Rename { input, .. }
            | Self::NewGroup { input }
            | Self::RenameBot { input, .. } => Some(input),
            Self::BotSecrets(secrets) => secrets.input(),
            Self::MachineWorkspace(dialog) => dialog.input(),
            _ => None,
        }
    }

    pub(super) fn clear_error(&mut self) {
        if let Self::NewWorkspace { error, .. } | Self::RenameBot { error, .. } = self {
            *error = None;
        }
        if let Self::BotSecrets(secrets) = self {
            secrets.clear_error();
        }
    }

    pub(super) fn takes_input(&self) -> bool {
        matches!(
            self,
            Self::NewWorkspace { creating: false, .. }
                | Self::Rename { .. }
                | Self::NewGroup { .. }
                | Self::RenameBot { .. }
        ) || matches!(self, Self::MachineWorkspace(dialog) if dialog.takes_input())
            || matches!(self, Self::BotSecrets(secrets) if secrets.takes_input())
    }

    pub(super) fn lists_running(&self) -> bool {
        matches!(self, Self::Update(UpdateStep::Installed) | Self::Restart)
    }

    pub(super) fn busy(&self) -> bool {
        match self {
            Self::Queue(form) => form.busy,
            Self::NewWorkspace { creating, .. } => *creating,
            Self::Issues(b) => b.starting,
            Self::Settings(s) => s.busy(),
            Self::Update(step) => matches!(step, UpdateStep::Updating),
            Self::StartFlow { start, .. } => start.waiting,
            Self::CloneOnMachine(cloning) => cloning.form().cloning,
            Self::Popup(_) => true,
            _ => false,
        }
    }
}

impl App {
    pub(super) fn overlay_mouse(&mut self, ev: MouseEvent, pos: Position, area: Rect) -> Result<()> {
        if self.closed_from_outside(ev, pos, area) {
            return Ok(());
        }
        match &self.overlay {
            Some(Overlay::Menu { .. }) => return self.menu_mouse(ev, pos, area),
            Some(Overlay::Picker { .. }) => return self.picker_mouse(ev, pos, area),
            Some(Overlay::Search(_)) => self.search_mouse(ev, pos, area),
            Some(Overlay::Branches(_)) => self.branches_mouse(ev, pos, area),
            Some(Overlay::Issues(_)) => return self.issues_mouse(ev, pos, area),
            Some(overlay) if overlay.is_form_dialog() => self.form_dialog_mouse(ev, pos, area),
            Some(Overlay::Star) => self.star_mouse(ev, pos, area),
            Some(Overlay::Flows { .. }) => self.flows_mouse(ev, pos, area),
            Some(Overlay::StartFlow { .. }) => self.start_flow_mouse(ev, pos, area),
            Some(Overlay::Update(_) | Overlay::Restart) => return self.update_mouse(ev, pos, area),
            Some(Overlay::Usage) => self.usage_mouse(ev, pos, area),
            Some(Overlay::PullRequest { .. }) => self.pull_request_mouse(ev, pos, area),
            Some(Overlay::MergeCheck { .. }) => self.merge_check_mouse(ev, pos, area),
            Some(Overlay::Context { .. }) => self.context_mouse(ev, pos, area),
            Some(Overlay::FlowMessage { .. }) => self.flow_message_mouse(ev, pos, area),
            Some(Overlay::QueueResult(_)) => self.queue_result_mouse(ev, pos, area),
            Some(Overlay::QueueList(_)) => self.queue_list_mouse(ev, pos, area),
            Some(Overlay::Remote | Overlay::PhoneAppCode) => self.access_mouse(ev, pos, area),
            Some(Overlay::Pairing(via)) => self.pairing_mouse(*via, ev, pos, area),
            Some(Overlay::Forum(via)) => self.forum_mouse(*via, ev, pos, area),
            Some(Overlay::GroupStyle { group }) => self.group_style_mouse(*group, ev, pos, area),
            Some(Overlay::Keys(group)) => return self.keys_mouse(*group, ev, pos, area),
            Some(Overlay::Worktrees(_)) => self.worktrees_mouse(ev, pos, area),
            Some(Overlay::Ports(_)) => self.ports_mouse(ev, pos, area),
            Some(Overlay::BotRoutines(_)) => self.bot_list_mouse(ev, pos, area),
            Some(Overlay::BotSecrets(secrets)) if secrets.list().is_some() => self.bot_list_mouse(ev, pos, area),
            Some(Overlay::Processes(_)) => self.processes_mouse(ev, pos, area),
            Some(Overlay::CloseAgent(_)) => self.close_agent_mouse(ev, pos, area),
            Some(Overlay::CloseAgents(_)) => self.close_agents_mouse(ev, pos, area),
            Some(Overlay::FlowAccountNow(_)) => self.flow_account_now_mouse(ev, pos, area),
            Some(Overlay::Popup(_)) => self.popup_mouse(ev, pos, area),
            Some(overlay) if overlay.is_form() => return self.form_mouse(ev, pos, area),
            _ => (),
        }
        Ok(())
    }

    fn close_confirm_view(&self, overlay: &Overlay) -> Option<ui::Overlay> {
        match overlay {
            Overlay::DeleteGroup { group } => self.delete_group_view(*group),
            Overlay::CloseProject { project } => self.close_project_view(*project),
            Overlay::CloseWorkspace { project, workspace } => self.close_workspace_view(*project, *workspace),
            Overlay::CloseTab { project, workspace, tab } => self.close_tab_view(*project, *workspace, *tab),
            Overlay::ClosePane { pane } => self.close_pane_view(*pane),
            _ => None,
        }
    }

    fn flow_dialog_view(overlay: &Overlay, area: Rect) -> Option<ui::Overlay> {
        match overlay {
            Overlay::Flows { dialog, .. } => Some(flows_view(dialog, area)),
            Overlay::StartFlow { start, .. } => Some(start_flow_view(start, area)),
            _ => None,
        }
    }

    fn update_dialog_view(&self, overlay: &Overlay, area: Rect) -> Option<ui::Overlay> {
        match overlay {
            Overlay::Update(step) => Some(self.update_view(step, area)),
            Overlay::Restart => Some(self.restart_view(area)),
            _ => None,
        }
    }

    pub(super) fn overlay_view(&self, overlay: &Overlay, area: Rect) -> Option<ui::Overlay> {
        Some(match overlay {
            Overlay::Menu { at, actions } => self.menu_view(*at, actions),
            Overlay::GroupStyle { group } => self.group_style_view(*group)?,
            Overlay::NewGroup { .. } => Self::name_view(overlay)?,
            Overlay::NewWorkspace { .. } => self.new_workspace_view(overlay)?,
            Overlay::Settings(s) => ui::Overlay::Settings(settings_view(s)),
            Overlay::ShareSettings(dialog) => ui::Overlay::ShareSettings(Box::new(ui::ShareSettings::of(dialog, area))),
            Overlay::RemoveAccount { kind, name } => Self::remove_account_view(*kind, name),
            Overlay::DiscardChanges(target) => Self::discard_view(target),
            Overlay::Flows { .. } | Overlay::StartFlow { .. } => Self::flow_dialog_view(overlay, area)?,
            Overlay::ProjectSettings(form) => super::project_settings_dialog::project_settings_overlay(form),
            Overlay::Rename { target, input } => Self::rename_view(*target, input),
            Overlay::RemoveWorkspace { .. } | Overlay::MachineWorkspace(_) => self.workspace_view(overlay)?,
            Overlay::DeleteGroup { .. }
            | Overlay::CloseProject { .. }
            | Overlay::CloseWorkspace { .. }
            | Overlay::CloseTab { .. }
            | Overlay::ClosePane { .. } => self.close_confirm_view(overlay)?,
            Overlay::Keys(group) => ui::Overlay::Keys(self.keys_view(*group)),
            overlay if overlay.is_listing() => self.listing_view(overlay, area)?,
            Overlay::CloseAgent(dialog) => self.close_agent_view(dialog, area),
            Overlay::CloseAgents(_) | Overlay::ForgetAgents { .. } => self.closed_agents_view(overlay, area)?,
            Overlay::FlowAccountNow(dialog) => self.flow_account_now_view(dialog, area),
            Overlay::Picker { picker, group } => Self::picker_view(picker, group.is_some(), self.home.as_deref()),
            Overlay::Queue(form) => ui::Overlay::Queue(Self::queue_form_view(form)),
            Overlay::Issues(b) => view(b, room(area), time::now()),
            Overlay::Search(search) => self.search_view(search),
            Overlay::Update(_) | Overlay::Restart => self.update_dialog_view(overlay, area)?,
            Overlay::Usage | Overlay::Remote | Overlay::PhoneAppCode => self.access_view(overlay),
            Overlay::Pairing(_) | Overlay::Forum(_) => self.messenger_view(overlay)?,
            Overlay::PullRequest { .. }
            | Overlay::MergeCheck { .. }
            | Overlay::FlowMessage { .. }
            | Overlay::Context { .. }
            | Overlay::QueueResult(_) => self.notes_view(overlay, area)?,
            Overlay::Popup(_) | Overlay::Star | Overlay::Branches(_) => Self::own_view(overlay)?,
            Overlay::BotForm(_) | Overlay::RenameBot { .. } | Overlay::RemoveBot { .. } => self.bot_view(overlay)?,
            _ => self.aside(overlay, area)?,
        })
    }
}

impl App {
    fn aside(&self, overlay: &Overlay, area: Rect) -> Option<ui::Overlay> {
        match overlay {
            Overlay::BotSecrets(secrets) => self.secrets_view(secrets, area),
            Overlay::BotAsk(form) => self.ask_view(form),
            Overlay::BotMemory(dialog) => Some(Self::bot_memory_view(dialog)),
            Overlay::OpenLink { bot, url } => self.open_link_view(*bot, url, area),
            _ => Self::machine_dialog_view(overlay),
        }
    }

    fn own_view(overlay: &Overlay) -> Option<ui::Overlay> {
        match overlay {
            Overlay::Popup(popup) => Some(super::plugin_popup::popup_view(popup)),
            Overlay::Star => Some(ui::Overlay::Star),
            Overlay::Branches(picker) => Some(Self::branches_view(picker)),
            _ => None,
        }
    }

    fn machine_dialog_view(overlay: &Overlay) -> Option<ui::Overlay> {
        match overlay {
            Overlay::Machine(form) => Some(ui::Overlay::Machine(form.clone())),
            Overlay::CloneOnMachine(cloning) => Some(ui::Overlay::CloneOnMachine(Box::new(cloning.form().clone()))),
            _ => None,
        }
    }

    fn workspace_view(&self, overlay: &Overlay) -> Option<ui::Overlay> {
        match overlay {
            Overlay::MachineWorkspace(dialog) => self.machine_workspace_view(dialog),
            _ => self.remove_view(overlay),
        }
    }

    fn access_mouse(&mut self, ev: MouseEvent, pos: Position, area: Rect) {
        match &self.overlay {
            Some(Overlay::PhoneAppCode) => self.phone_app_mouse(ev, pos, area),
            _ => self.remote_mouse(ev, pos, area),
        }
    }

    fn access_view(&self, overlay: &Overlay) -> ui::Overlay {
        match overlay {
            Overlay::Usage => ui::Overlay::Usage(self.usage_view()),
            Overlay::PhoneAppCode => ui::Overlay::Remote(self.phone_app_view()),
            _ => ui::Overlay::Remote(self.remote_view()),
        }
    }

    fn notes_view(&self, overlay: &Overlay, area: Rect) -> Option<ui::Overlay> {
        Some(match overlay {
            Overlay::PullRequest { workspace, scroll } => self.pull_request_view(*workspace, *scroll, area)?,
            Overlay::MergeCheck { workspace, scroll } => self.merge_check_view(*workspace, *scroll, area)?,
            Overlay::Context { pane, scroll } => self.context_view(*pane, *scroll, area)?,
            Overlay::FlowMessage { workspace, shown, scroll } => {
                self.flow_message_view(*workspace, shown, *scroll, area)?
            }
            Overlay::QueueResult(detail) => self.queue_result_view(detail, area)?,
            _ => return None,
        })
    }
}
