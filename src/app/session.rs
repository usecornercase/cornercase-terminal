use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::layout::{Position, Rect};

use super::App;
use super::agent_sleep::Dormant;
use super::toast::Toast;
use crate::accounts::Accounts;
use crate::agents::activity::Status;
use crate::agents::launch::Launch;
use crate::agents::parent::{By, Conversation, Parent};
use crate::agents::{AgentState, Known};
use crate::error::Result;
use crate::flows::{Role, folder};
use crate::log::{self};
use crate::os::fs::canonical;
use crate::project::{Hierarchy, Tab, Workspace};
use crate::state::{PaneState, TabState, WorkspaceState};
use crate::term::Term;
use crate::ui;

pub(super) const RESUME_GRACE: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Parents {
    ids: HashMap<u64, u64>,
    wanted: Vec<Wanted>,
    pub(super) outside: Vec<(u64, (usize, usize), u64)>,
}

struct Wanted {
    child: u64,
    old: Option<u64>,
    parent: u64,
    by: Conversation,
}

impl Parents {
    fn want(&mut self, child: u64, pane: &PaneState, member: bool) {
        let Some(parent) = pane.parent else { return };
        match &pane.parent_conversation {
            Some(by) => self.wanted.push(Wanted { child, old: pane.id, parent, by: by.clone() }),
            None if !member => {
                log::debug!(
                    "agents",
                    "a saved parent names no agent, so it was dropped",
                    pane = child,
                    parent = parent
                );
            }
            None => {}
        }
    }

    pub(super) fn new_id(&self, old: u64) -> Option<u64> {
        self.ids.get(&old).copied()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Restoring<'a> {
    pub(super) dir: &'a Path,
    pub(super) area: Rect,
    pub(super) run: Option<&'a Path>,
    pub(super) reopen: bool,
}

const PASTED: &str = "not sent: press Enter to send it with your draft";

const SENDING: &str = "a message from `cornercase send` is going into this pane; wait a moment, so the two do not join";

impl App {
    pub(super) fn restore_workspace(
        &mut self,
        saved: &WorkspaceState,
        area: Rect,
        parents: &mut Parents,
    ) -> Option<(Workspace, usize)> {
        let path = canonical(&saved.path);
        if !path.is_dir() {
            return None;
        }
        let id = self.take_id();
        let run_dir = self.restore_run_dir(saved);
        let mut tabs = Vec::new();
        let mut lost = 0;
        for (t, saved_tab) in saved.tabs.iter().enumerate().filter(|(_, t)| !t.panes.is_empty()) {
            let roles = |pane: usize| saved.run.as_ref().and_then(|run| run.role_at(t, pane));
            match self.restore_tab(
                saved_tab,
                Restoring { dir: &path, area, run: run_dir.as_deref(), reopen: false },
                roles,
                parents,
            ) {
                Ok(tab) => tabs.push((t, tab)),
                Err(e) => {
                    log::error!("server", "could not restore a tab", workspace = path.display(), error = e);
                    lost += 1;
                }
            }
        }
        if let Some(run) = &saved.run {
            self.restore_run(id, run, &mut tabs, run_dir.as_deref());
        }
        if let Some(closed) = &saved.closed {
            self.restore_closed(id, closed, parents);
        }
        self.restore_post(id, saved.discord_post);
        let tabs = tabs.into_iter().map(|(_, tab)| tab).collect();
        let mut workspace = saved.restore(id, path, tabs, self.runs.dir());
        if let Some(dir) = run_dir.filter(|dir| !workspace.run_dirs.contains(dir)) {
            workspace.run_dirs.push(dir);
        }
        Some((workspace, lost))
    }

    fn restore_run_dir(&self, saved: &WorkspaceState) -> Option<PathBuf> {
        let run = saved.run.as_ref()?;
        self.ensure_run_dir(run.dir.as_deref(), &run.task, &run.personas)
    }

    pub(super) fn ensure_run_dir(
        &self,
        name: Option<&str>,
        task: &str,
        personas: &BTreeMap<String, String>,
    ) -> Option<PathBuf> {
        let name = name.filter(|name| folder::valid(name))?;
        let dir = self.runs.dir().join(name);
        match folder::ensure(&dir) {
            Ok(true) => log::info!("flow", "run folder made again", path = dir.display()),
            Ok(false) => {}
            Err(e) => {
                log::warning!("flow", "cannot use the run's folder", path = dir.display(), error = e);
                return None;
            }
        }
        ensure_task(&dir, task);
        ensure_personas(&dir, personas);
        Some(dir)
    }

    pub(super) fn restore_tab<'a>(
        &mut self,
        saved: &TabState,
        at: Restoring,
        roles: impl Fn(usize) -> Option<&'a Role>,
        parents: &mut Parents,
    ) -> Result<Tab> {
        let Restoring { dir, area, run, reopen } = at;
        let mut panes = Vec::new();
        for (i, pane) in saved.panes.iter().enumerate() {
            let cwd = pane.cwd.clone().filter(|cwd| cwd.is_dir()).unwrap_or_else(|| dir.to_path_buf());
            let role = roles(i);
            let apart = role.is_some_and(Role::own_worktree) && pane.cwd.as_ref().is_none_or(|cwd| !cwd.is_dir());
            let run = role.and(run);
            let (accounts, gone) = self.saved_accounts(pane);
            let dormant = Dormant { pane, role, run, gone: &gone, apart };
            let mut term = self.restored_term(area, cwd, &dormant, accounts)?;
            term.bot = pane.bot.clone().filter(|id| self.panels.bots.by_id(id).is_some());
            term.fold =
                pane.agent.as_ref().filter(|_| pane.collapsed).map(|agent| By::Conversation(Conversation::of(agent)));
            let consumed = reopen && pane.closed.is_some();
            let exited = consumed
                .then_some(pane.exited_agent.as_ref())
                .flatten()
                .filter(|agent| role.is_some_and(|role| role.agent == agent.kind));
            let agent = pane.agent.as_ref().or(exited);
            let lost = self.account_gone(term.id, agent, &gone);
            if apart {
                log::warning!("server", "a role's worktree is gone, so its agent does not resume", pane = term.id);
                let name = role.map(|role| role.name.as_str()).unwrap_or_default();
                let message = format!("the worktree of {name} is gone: it works in the run's worktree now");
                self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Bug));
            } else if !lost && !term.asleep() && self.resume(&mut term, agent, role, (run, reopen)) {
                term.agent.restore(pane.done, pane.pending);
            }
            if !apart && !consumed {
                term.exited_agent.clone_from(&pane.exited_agent);
            }
            if let Some(old) = pane.id {
                parents.ids.insert(old, term.id);
            }
            parents.want(term.id, pane, role.is_some());
            panes.push(term);
        }
        Ok(saved.restore(self.take_id(), panes))
    }

    fn saved_accounts(&self, pane: &PaneState) -> (Accounts, Vec<(String, String)>) {
        let mut wanted = pane.accounts.clone();
        if let Some(agent) = &pane.agent
            && let Some(name) = &agent.account
            && Known::of(&agent.kind).is_some_and(|kind| kind.account().is_some())
        {
            wanted.entry(agent.kind.clone()).or_insert_with(|| name.clone());
        }
        let accounts = self.accounts.picked(&wanted);
        let gone = wanted
            .into_iter()
            .filter(|(provider, name)| Known::of(provider).and_then(|kind| accounts.name(kind)) != Some(name.as_str()))
            .collect();
        (accounts, gone)
    }

    fn account_gone(&mut self, pane: u64, agent: Option<&AgentState>, gone: &[(String, String)]) -> bool {
        let missing = agent.and_then(|agent| {
            gone.iter().find(|(provider, name)| *provider == agent.kind && agent.account.as_ref() == Some(name))
        });
        let lost = missing.is_some();
        let Some((provider, name)) = missing.or_else(|| gone.first()) else { return false };
        log::warning!("accounts", "a saved account is gone", pane = pane, provider = provider, account = name);
        let what = if lost { "its conversation does not resume" } else { "the pane opens without it" };
        let message = format!("the {provider} account `{name}` is gone: {what}");
        self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Bug));
        lost
    }

    pub(super) fn adopt_reopened(&mut self, parents: Parents) {
        for Wanted { child, parent, by, .. } in parents.wanted {
            let found = parents.ids.get(&parent).copied().unwrap_or(parent);
            let live = found != child && self.projects.pane_by(found).is_some();
            match (live, self.projects.pane_by_mut(child)) {
                (true, Some(term)) => term.parent = Some(Parent { pane: found, by: By::Conversation(by) }),
                _ => log::debug!("agents", "a closed pane's parent is gone", pane = child, parent = parent),
            }
        }
    }

    pub(super) fn adopt_saved(&mut self, parents: Parents) {
        for Wanted { child, old, parent, by } in parents.wanted {
            let found = parents.ids.get(&parent).copied().filter(|_| old.is_none_or(|old| parent < old));
            let found = found.filter(|&new| new != child && self.projects.pane_by(new).is_some());
            match (found, self.projects.pane_by_mut(child)) {
                (Some(new), Some(term)) => term.parent = Some(Parent { pane: new, by: By::Conversation(by) }),
                _ => log::debug!("server", "a saved parent was dropped", pane = child, parent = parent),
            }
        }
    }

    fn resume(
        &mut self,
        term: &mut Term,
        agent: Option<&AgentState>,
        role: Option<&Role>,
        (run, reopen): (Option<&Path>, bool),
    ) -> bool {
        let Some(agent) = agent.filter(|_| reopen || self.config.resume_agents) else { return false };
        let Some(line) = self.resume_line(role, agent, run) else { return false };
        log::info!("app", "resuming a conversation", pane = term.id, agent = agent.kind);
        let now = Instant::now();
        let trusted = role.is_some_and(|role| role.agent == agent.kind);
        self.agents.launches.add(Launch::resume(term.id, line, trusted, now, now + RESUME_GRACE));
        term.resume = Some(agent.clone());
        term.resuming = Some(now + RESUME_GRACE);
        true
    }

    pub(super) fn resume_holds(&self, pane: u64) -> bool {
        self.resume_notice(pane).is_some()
    }

    fn resume_notice(&self, pane: u64) -> Option<String> {
        if let Some(notice) = self.moving_notice(pane) {
            return Some(notice.to_string());
        }
        let now = Instant::now();
        let launch = self.agents.launches.of_pane(pane).find(|launch| launch.holds(now))?;
        let term = self.projects.pane_by(pane)?;
        Some(launch.restart.clone().unwrap_or_else(|| format!("resuming {}", resumed(term))))
    }

    pub(super) fn pane_bands(&self) -> HashMap<u64, ui::PaneBand> {
        let now = Instant::now();
        let mut bands: HashMap<u64, ui::PaneBand> = self
            .held_labels()
            .into_iter()
            .map(|(pane, (text, queued))| (pane, ui::PaneBand::Held { text, queued }))
            .collect();
        for pane in self.agents.launches.holding(now).chain(self.agents.restarts.moving_panes()) {
            if let Some(text) = self.resume_notice(pane) {
                bands.insert(pane, ui::PaneBand::Resuming(text));
            }
        }
        for pane in self.agents.restarts.waiting_panes() {
            if let Some(text) = self.waiting_notice(pane) {
                bands.entry(pane).or_insert(ui::PaneBand::Restarts(text));
            }
        }
        self.sleep_bands(&mut bands);
        bands
    }

    pub(super) fn holds_input(&mut self) -> bool {
        let Some(term) = self.term() else { return false };
        let message = if let Some(notice) = self.resume_notice(term.id) {
            match notice.strip_prefix("resuming ") {
                Some(agent) => {
                    format!("{agent} is resuming its conversation in this pane; wait for it, or press cancel")
                }
                None => format!("{notice} in this pane; wait for it, or press cancel"),
            }
        } else if self.sending(term.id) {
            SENDING.to_string()
        } else {
            return false;
        };
        self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Agent(Status::Working)));
        true
    }

    pub(super) fn press_held_notice(&mut self, area: Rect, pos: Position) -> bool {
        let Some(tab) = self.tab() else { return false };
        let pressed = self.terminals(area).into_iter().find_map(|(id, rect)| {
            let (_, queued) = self.held_label(id).filter(|_| !self.resume_holds(id))?;
            let bar = ui::held_notice(rect, tab.pane_by(id)?.emulator.below(), queued)?;
            match (bar.send.contains(pos), bar.wait.is_some_and(|wait| wait.contains(pos))) {
                (true, _) => Some((id, true)),
                (_, true) => Some((id, false)),
                _ => None,
            }
        });
        match pressed {
            Some((pane, true)) => self.press_send_now(pane),
            Some((pane, false)) => self.queue_held(pane),
            None => return false,
        }
        true
    }

    fn press_send_now(&mut self, pane: u64) {
        if self.send_held_now(pane) {
            if let Some(tab) = self.tab_mut() {
                tab.focus(pane);
            }
            self.messages.toast = Some(Toast::new(PASTED, ui::ToastIcon::Agent(Status::Waiting)));
        }
    }

    pub(super) fn press_resume_notice(&mut self, area: Rect, pos: Position) -> bool {
        let pressed = self.terminals(area).into_iter().find_map(|(id, rect)| {
            let notice = match self.resume_notice(id) {
                Some(notice) => ui::resume_notice(rect, &notice),
                None if self.held_label(id).is_none() => ui::restart_notice(rect, &self.waiting_notice(id)?),
                None => return None,
            };
            notice.filter(|(_, button)| button.contains(pos)).map(|_| id)
        });
        let Some(pane) = pressed else { return false };
        if self.resume_holds(pane) {
            self.cancel_resume(pane);
        } else {
            self.cancel_restart(pane);
        }
        true
    }

    fn cancel_resume(&mut self, pane: u64) {
        if self.cancel_move(pane) {
            return;
        }
        let Some(launch) = self.agents.launches.take_resume(pane) else { return };
        let typed = launch.typed();
        if !typed && let Some(term) = self.projects.pane_by_mut(pane) {
            term.resuming = None;
            term.resume = None;
            term.agent.give_up();
        }
        log::info!("app", "resume cancelled", pane = pane, typed = typed);
    }
}

pub(super) fn resumed(term: &Term) -> String {
    term.resume.as_ref().map_or_else(|| "the agent".to_string(), |agent| agent.kind.clone())
}

pub(super) fn not_restored(missed: &[(String, usize)]) -> String {
    let tabs = match missed.iter().map(|(_, n)| n).sum::<usize>() {
        1 => "1 tab".to_string(),
        n => format!("{n} tabs"),
    };
    let projects: Vec<&str> = missed.iter().map(|(name, _)| name.as_str()).collect();
    format!("could not restore {tabs} ({}), see server.log", projects.join(", "))
}

fn ensure_personas(dir: &Path, personas: &BTreeMap<String, String>) {
    match folder::ensure_personas(dir, personas) {
        Ok(0) => {}
        Ok(count) => log::info!("flow", "run personas written again", path = dir.display(), count = count),
        Err(e) => log::warning!("flow", "cannot write the run's personas", path = dir.display(), error = e),
    }
}

fn ensure_task(dir: &Path, task: &str) {
    match folder::ensure_task(dir, task) {
        Ok(true) => log::info!("flow", "run task written again", path = dir.display(), task_bytes = task.len()),
        Ok(false) => {}
        Err(e) => log::warning!("flow", "cannot write the run's task", path = dir.display(), error = e),
    }
}
