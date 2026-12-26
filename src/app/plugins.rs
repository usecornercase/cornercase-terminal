use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ratatui::layout::{Position, Rect};

use super::App;
use super::event::AppEvent;
use super::menus::MenuAction;
use super::overlay::Overlay;
use super::plugin_popup::Opening;
use crate::control;
use crate::control::plugins::{ActionInfo, ActionRan, ActionsInfo, Invoked, PluginInfo, PluginsInfo, ServiceInfo};
use crate::error::Error;
use crate::log::{self, Job, Level};
use crate::plugins::manifest::{Action, Face, Manifest, Placement};
use crate::plugins::registry::missing;
use crate::plugins::{Context, Kind, Places, Plugin, Registry, Supervisor, Watch, run};
use crate::project::Hierarchy;
use crate::protocol;
use crate::settings::PluginRow;
use crate::term::shell;
use crate::ui;

const CHECK_EVERY: Duration = Duration::from_secs(1);
const HOOK_WITHIN: Duration = Duration::from_secs(60);
const ACTION_WITHIN: Duration = Duration::from_secs(300);
const MAX_HOOKS: usize = 16;
pub(crate) const PROJECT_ENV: &str = "CORNERCASE_PROJECT";
pub(crate) const WORKSPACE_ENV: &str = "CORNERCASE_WORKSPACE";
pub(crate) const TAB_ENV: &str = "CORNERCASE_TAB";
pub(crate) const ACTION_ENV: &str = "CORNERCASE_PLUGIN_ACTION";
pub(crate) const CONTEXT_ENV: &str = "CORNERCASE_CONTEXT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    Project(u64),
    Workspace(u64, u64),
    Tab(u64, u64, u64),
    Pane(u64),
    Shown,
    ShownIn(u64),
}

impl Spot {
    pub(super) fn context(self) -> Context {
        match self {
            Self::Project(_) => Context::Project,
            Self::Workspace(..) => Context::Workspace,
            Self::Tab(..) => Context::Tab,
            Self::Pane(_) => Context::Pane,
            Self::Shown | Self::ShownIn(_) => Context::Button,
        }
    }
}

type At = (control::Ids, PathBuf, Context);

#[derive(Debug, Clone, Copy)]
pub(super) struct Requested {
    pub(super) key: u64,
    pub(super) view: Option<u64>,
}

#[derive(Debug)]
pub(crate) enum PluginEvent {
    Failed { plugin: String, title: String, reason: String },
    Ran { request: u64, ran: Box<Result<ActionRan, String>> },
}

impl PluginEvent {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Failed { .. } | Self::Ran { .. } => "plugin action",
        }
    }
}

pub(super) struct Plugins {
    places: Places,
    watch: Watch,
    loaded: Vec<Plugin>,
    revision: u32,
    checked: Option<Instant>,
    services: Option<Supervisor>,
    hooks: Arc<AtomicUsize>,
    pub(super) popups: super::plugin_popup::Stopping,
}

impl Plugins {
    pub(super) fn new(places: Places) -> Self {
        Self {
            watch: Watch::new(places.registry.clone()),
            places,
            loaded: Vec::new(),
            revision: 0,
            checked: None,
            services: None,
            hooks: Arc::default(),
            popups: super::plugin_popup::Stopping::default(),
        }
    }

    pub(super) fn hooked(&self) -> bool {
        hooked(&self.loaded)
    }

    pub(super) fn actions(&self) -> impl Iterator<Item = (&Plugin, &Action)> {
        self.loaded
            .iter()
            .filter_map(|p| p.runs().map(|m| (p, m)))
            .flat_map(|(p, m)| m.actions.iter().map(move |a| (p, a)))
    }

    fn changed(&mut self) -> Option<Vec<Plugin>> {
        self.watch.changed().filter(|loaded| *loaded != self.loaded)
    }
}

fn hooked(plugins: &[Plugin]) -> bool {
    plugins.iter().filter_map(Plugin::runs).any(|manifest| !manifest.events.is_empty())
}

fn home_folder() -> PathBuf {
    std::env::var_os(crate::paths::HOME_VAR).map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn server_env() -> Vec<(String, String)> {
    let mut env = vec![(protocol::NESTED_ENV.to_string(), "1".to_string())];
    env.extend(shell::pane_locale());
    env
}

fn action_env(ids: &control::Ids, action: &Action, context: Context) -> Vec<(String, String)> {
    let mut env = server_env();
    let pairs = [(PROJECT_ENV, ids.project), (WORKSPACE_ENV, ids.workspace), (TAB_ENV, ids.tab)];
    env.extend(pairs.into_iter().filter_map(|(key, id)| id.map(|id| (key.to_string(), id.to_string()))));
    if let Some(pane) = ids.pane {
        env.push((control::PANE_ENV.to_string(), pane.to_string()));
        env.push((control::SERVER_ENV.to_string(), control::server_token().to_string()));
    }
    env.push((ACTION_ENV.into(), action.id.clone()));
    env.push((CONTEXT_ENV.into(), context.name().into()));
    env
}

impl App {
    pub(crate) fn set_plugin_places(&mut self, places: Places) {
        self.plugins = Plugins::new(places);
    }

    pub(crate) fn start_plugins(&mut self) {
        if self.plugins.services.is_none() {
            let places = self.plugins.places.clone();
            self.plugins.services = Some(Supervisor::start(Kind::Service, places, server_env()));
        }
    }

    pub(super) fn stop_plugins(&mut self) {
        self.close_plugin_popup();
        self.plugins.popups.finish();
        self.plugins.services = None;
    }

    pub(super) fn following(&self) -> bool {
        self.clients.events.listening() || self.plugins.hooked()
    }

    pub(super) fn watch_plugins(&mut self, now: Instant) {
        if self.plugins.checked.is_some_and(|at| now.saturating_duration_since(at) < CHECK_EVERY) {
            return;
        }
        self.plugins.checked = Some(now);
        self.reload_plugins();
    }

    pub(super) fn reload_plugins(&mut self) {
        let Some(loaded) = self.plugins.changed() else { return };
        if hooked(&loaded) && !self.following() {
            self.publish(log::enabled(Level::Info));
        }
        let on = loaded.iter().filter(|p| p.runs().is_some()).count();
        log::info!("plugins", "loaded", plugins = loaded.len(), enabled = on);
        self.plugins.loaded = loaded;
        self.plugins.revision = self.plugins.revision.wrapping_add(1);
    }

    pub(super) fn plugin_menu(&self, spot: Spot) -> Vec<MenuAction> {
        self.plugin_entries(spot, |_| true)
    }

    fn plugin_entries(&self, spot: Spot, keep: impl Fn(&Plugin) -> bool) -> Vec<MenuAction> {
        let revision = self.plugins.revision;
        self.plugins
            .actions()
            .enumerate()
            .filter(|(_, (plugin, action))| action.contexts.contains(&spot.context()) && keep(plugin))
            .filter_map(|(i, _)| u16::try_from(i).ok())
            .map(|index| MenuAction::Plugin { spot, index, revision })
            .collect()
    }

    pub(super) fn buttoned_plugins(&self) -> impl Iterator<Item = &Plugin> {
        self.plugins.loaded.iter().filter(|plugin| plugin.runs().is_some_and(|m| m.face().is_some()))
    }

    pub(super) fn plugin_faces(&self) -> Vec<Face> {
        self.buttoned_plugins().filter_map(|plugin| plugin.runs()?.face()).collect()
    }

    pub(super) fn has_plugin_buttons(&self) -> bool {
        self.buttoned_plugins().next().is_some()
    }

    pub(super) fn plugin_row_mouse(&mut self, row: Rect, pos: Position, left: bool) -> bool {
        if !row.contains(pos) {
            return false;
        }
        if left {
            self.screen.nav = None;
            self.click_plugin_row(row, pos);
        }
        true
    }

    fn click_plugin_row(&mut self, row: Rect, pos: Position) {
        let faces = self.plugin_faces();
        let placed = ui::plugin_buttons(row, faces.iter().map(|face| face.title.as_str()));
        let revision = self.plugins.revision;
        if let Some(plugin) = placed.buttons.iter().position(|b| b.contains(pos)) {
            self.click_plugin_button(u16::try_from(plugin).unwrap_or(u16::MAX), pos);
        } else if placed.more.contains(pos) {
            let hidden = (placed.buttons.len()..faces.len()).filter_map(|plugin| u16::try_from(plugin).ok());
            let actions = hidden.map(|plugin| MenuAction::PluginButton { plugin, revision }).collect();
            self.overlay = Some(Overlay::Menu { at: pos, actions });
        }
    }

    pub(super) fn click_plugin_button(&mut self, plugin: u16, at: Position) {
        self.press_plugin_button(plugin, self.plugins.revision, at);
    }

    pub(super) fn plugin_button_label(&self, plugin: u16) -> String {
        let face = self.buttoned_plugins().nth(usize::from(plugin)).and_then(Plugin::runs).and_then(Manifest::face);
        face.map(|face| face.title).unwrap_or_default()
    }

    pub(super) fn press_plugin_button(&mut self, plugin: u16, revision: u32, at: Position) {
        if revision != self.plugins.revision {
            return;
        }
        let Some(id) = self.buttoned_plugins().nth(usize::from(plugin)).map(|p| p.entry.id.clone()) else { return };
        let actions = self.plugin_entries(Spot::Shown, |p| p.entry.id == id);
        match actions[..] {
            [] => {}
            [MenuAction::Plugin { spot, index, revision }] => self.run_plugin_action(spot, index, revision),
            _ => self.overlay = Some(Overlay::Menu { at, actions }),
        }
    }

    pub(super) fn plugin_label(&self, index: u16) -> String {
        self.plugins.actions().nth(usize::from(index)).map(|(_, action)| action.title.clone()).unwrap_or_default()
    }

    pub(super) fn spot_env(&self, spot: Spot) -> Option<(control::Ids, PathBuf)> {
        let (at, tab, pane) = match spot {
            Spot::Shown => return Some(self.shown_env()),
            Spot::ShownIn(view) => return self.view_env(view),
            Spot::Project(project) => {
                let p = self.projects.project_index(project)?;
                return Some((
                    control::Ids { project: Some(project), ..control::Ids::default() },
                    self.projects[p].path.clone(),
                ));
            }
            Spot::Workspace(project, workspace) => (self.projects.workspace_in(project, workspace)?, None, None),
            Spot::Tab(project, workspace, tab) => {
                let at = self.projects.tab_in(project, workspace, tab)?;
                (at.workspace(), Some(at), None)
            }
            Spot::Pane(pane) => {
                let at = self.projects.tab_of_pane(pane)?;
                (at.workspace(), Some(at), Some(pane))
            }
        };
        let workspace = self.projects.workspace(at);
        let ids = control::Ids {
            project: Some(self.projects[at.project()].id),
            workspace: Some(workspace.id),
            tab: tab.map(|t| self.projects.tab(t).id),
            pane,
        };
        Some((ids, workspace.path.clone()))
    }

    fn shown_env(&self) -> (control::Ids, PathBuf) {
        let Some(project) = self.project() else { return (control::Ids::default(), home_folder()) };
        let cwd = project.workspace().map_or(&project.path, |workspace| &workspace.path);
        (self.shown_ids(self.active), cwd.clone())
    }

    fn view_env(&self, view: u64) -> Option<(control::Ids, PathBuf)> {
        self.clients.views.get(view)?;
        let ids = self.view_ids(view);
        let workspace = ids.workspace.and_then(|id| self.projects.workspace_index(id));
        let project = ids.project.and_then(|id| self.projects.project_index(id));
        let cwd = match (workspace, project) {
            (Some(at), _) => self.projects.workspace(at).path.clone(),
            (None, Some(p)) => self.projects[p].path.clone(),
            (None, None) => home_folder(),
        };
        Some((ids, cwd))
    }

    pub(super) fn run_plugin_action(&mut self, spot: Spot, index: u16, revision: u32) {
        if revision != self.plugins.revision {
            return;
        }
        let Some((plugin, action)) = self.plugins.actions().nth(usize::from(index)) else { return };
        let (plugin, action) = (plugin.clone(), action.clone());
        self.start_plugin_action(spot, plugin, action, None);
    }

    pub(super) fn start_plugin_action(
        &mut self,
        spot: Spot,
        plugin: Plugin,
        action: Action,
        requested: Option<Requested>,
    ) -> bool {
        let Some((ids, cwd)) = self.spot_env(spot) else { return false };
        let context = spot.context();
        if action.placement == Placement::Popup {
            self.open_popup_action(plugin, action, (ids, cwd, context), requested);
        } else {
            self.run_action_job(plugin, action, (ids, cwd, context), requested.map(|asked| asked.key));
        }
        true
    }

    fn open_popup_action(&mut self, plugin: Plugin, action: Action, at: At, requested: Option<Requested>) {
        let (request, view) = (requested.map(|asked| asked.key), requested.and_then(|asked| asked.view));
        let (ids, cwd, context) = at;
        let env = action_env(&ids, &action, context);
        let places = self.plugins.places.clone();
        let (name, title) = (plugin.name(), action.title.clone());
        let on = (ids, context);
        let Err(reason) = self.open_plugin_popup(Opening { plugin, action, places, cwd, env, on, request, view })
        else {
            return;
        };
        let event = match request {
            Some(request) => PluginEvent::Ran { request, ran: Box::new(Err(reason)) },
            None => PluginEvent::Failed { plugin: name, title, reason },
        };
        let _ = self.tx.send(AppEvent::Plugin(event));
    }

    fn run_action_job(&self, plugin: Plugin, action: Action, at: At, request: Option<u64>) {
        let (ids, cwd, context) = at;
        let env = action_env(&ids, &action, context);
        let places = self.plugins.places.clone();
        let job =
            Job::new(Level::Info, "plugins", "action").with("plugin", &plugin.entry.id).with("action", &action.id);
        let (name, title, id) = (plugin.name(), action.title.clone(), plugin.entry.id.clone());
        self.spawn_job(
            job,
            move || {
                places.note(&plugin.entry.id, "action started", &[("action", &action.id)]);
                let invocation = run::Invocation { argv: &action.command, env: &env, cwd: Some(&cwd) };
                let ran = run::run_to_end(&places, &plugin, invocation, ACTION_WITHIN);
                if let Some(e) = ran.failure() {
                    places.note(&plugin.entry.id, "action failed", &[("action", &action.id), ("error", &e)]);
                }
                let log = places.log(&plugin.entry.id);
                Ok((
                    ActionRan::of(Invoked { plugin: &plugin.entry.id, action: &action.id, context, ids }, &ran, log),
                    ran.failure(),
                ))
            },
            move |result, job| {
                let failure = result.as_ref().ok().and_then(|(_, failure)| failure.clone());
                if let Some(e) = &failure {
                    job.fail(e);
                }
                if let Some(request) = request {
                    let ran = result.map(|(ran, _)| ran).map_err(|e| e.to_string());
                    return Some(AppEvent::Plugin(PluginEvent::Ran { request, ran: Box::new(ran) }));
                }
                let reason = match result {
                    Ok((_, Some(e))) => format!("{e}; `cornercase plugin logs {id}` says more"),
                    Ok((_, None)) => return None,
                    Err(e) => e.to_string(),
                };
                Some(AppEvent::Plugin(PluginEvent::Failed { plugin: name, title, reason }))
            },
        );
    }

    pub(super) fn plugin_answered(&mut self, event: PluginEvent) {
        match event {
            PluginEvent::Ran { request, ran } => self.plugin_ran(request, *ran),
            PluginEvent::Failed { plugin, title, reason } => {
                let message = format!("{plugin}: {title} failed: {reason}");
                self.messages.toast = Some(super::Toast::new(message, ui::ToastIcon::Bug));
            }
        }
    }

    pub(super) fn run_hooks(&self, events: &[control::Event]) {
        for event in events {
            let Some(on) = hook_name(event) else { continue };
            let Ok(json) = serde_json::to_string(event) else { continue };
            for (plugin, command) in self.hooks_on(on) {
                self.run_hook(plugin, command, on, &json);
            }
        }
    }

    fn hooks_on(&self, on: &'static str) -> impl Iterator<Item = (&Plugin, &[String])> {
        let runs = self.plugins.loaded.iter().filter_map(|plugin| Some((plugin, plugin.runs()?)));
        runs.flat_map(move |(plugin, manifest)| {
            let hooks = manifest.events.iter().filter(move |hook| hook.on.name() == on);
            hooks.map(move |hook| (plugin, hook.command.as_slice()))
        })
    }

    fn run_hook(&self, plugin: &Plugin, command: &[String], on: &'static str, json: &str) {
        let running = self.plugins.hooks.clone();
        if running.fetch_add(1, Ordering::SeqCst) >= MAX_HOOKS {
            running.fetch_sub(1, Ordering::SeqCst);
            log::warning!("plugins", "hook dropped", plugin = plugin.entry.id, on = on, reason = "too many running");
            return;
        }
        let (places, plugin, command) = (self.plugins.places.clone(), plugin.clone(), command.to_vec());
        let mut env = server_env();
        env.push((run::EVENT_ENV.into(), json.to_string()));
        let job = Job::new(Level::Info, "plugins", "hook").with("plugin", &plugin.entry.id).with("on", on);
        self.spawn_job(
            job,
            move || {
                let invocation = run::Invocation { argv: &command, env: &env, cwd: None };
                let ran = run::run_to_end(&places, &plugin, invocation, HOOK_WITHIN);
                let failure = ran.failure();
                if let Some(e) = &failure {
                    places.note(&plugin.entry.id, "hook failed", &[("on", &on), ("error", e)]);
                }
                running.fetch_sub(1, Ordering::SeqCst);
                failure.map_or(Ok(()), |e| Err(Error::Plugin(e)))
            },
            |_, _| None,
        );
    }

    pub(in crate::app) fn plugin_revision(&self) -> u32 {
        self.plugins.revision
    }

    pub(in crate::app) fn plugin_infos(&self, now: Instant) -> PluginsInfo {
        let places = &self.plugins.places;
        let plugins = self
            .plugins
            .loaded
            .iter()
            .map(|plugin| {
                let id = &plugin.entry.id;
                let running = self.plugins.services.as_ref().and_then(|s| s.note(id));
                let services = plugin.runs().map_or_else(Vec::new, |manifest| {
                    let seen = self.plugins.services.as_ref().map(|s| s.seen(id)).unwrap_or_default();
                    ServiceInfo::of(&manifest.service, &seen, now)
                });
                PluginInfo::of(plugin, places, running.as_deref(), services)
            })
            .collect();
        PluginsInfo { revision: Some(self.plugins.revision), problem: Registry::open(&places.registry).err(), plugins }
    }

    pub(in crate::app) fn plugin_action_infos(&self, context: Option<Context>) -> ActionsInfo {
        let actions = self
            .plugins
            .actions()
            .filter(|(_, action)| context.is_none_or(|c| action.contexts.contains(&c)))
            .map(|(plugin, action)| ActionInfo::of(plugin, action))
            .collect();
        ActionsInfo { revision: self.plugins.revision, actions }
    }

    pub(in crate::app) fn plugin_action(&self, plugin: &str, action: &str) -> Result<(Plugin, Action), String> {
        let found = self.plugins.loaded.iter().find(|p| p.entry.id == plugin).ok_or_else(|| missing(plugin))?;
        let manifest = match (&found.manifest, found.entry.enabled) {
            (Err(e), _) => return Err(format!("`{plugin}` cannot run: {e}")),
            (Ok(_), false) => {
                return Err(format!("`{plugin}` is off; `cornercase plugin enable {plugin}` turns it on"));
            }
            (Ok(manifest), true) => manifest,
        };
        let found_action =
            manifest.actions.iter().find(|a| a.id == action).ok_or_else(|| {
                format!("`{plugin}` has no action `{action}`; `cornercase plugin actions` lists them")
            })?;
        Ok((found.clone(), found_action.clone()))
    }

    pub(super) fn plugin_rows(&self) -> Vec<PluginRow> {
        let registry = Registry::load(&self.plugins.places.registry);
        registry
            .plugins()
            .into_iter()
            .map(|plugin| {
                let running = self.plugins.services.as_ref().and_then(|s| s.note(&plugin.entry.id));
                plugin_row(&plugin, running.as_deref())
            })
            .collect()
    }

    pub(super) fn switch_plugin(&mut self, id: &str, on: bool) {
        let notice = match Registry::open(&self.plugins.places.registry).and_then(|mut registry| {
            let plugin = registry.set_enabled(id, on)?;
            Ok((registry, plugin))
        }) {
            Ok((registry, plugin)) => match registry.save() {
                Ok(()) => {
                    log::info!("plugins", if on { "enabled" } else { "disabled" }, plugin = id);
                    self.reload_plugins();
                    if on {
                        format!("{} is on: it runs as you", plugin.name())
                    } else {
                        format!("{} is off", plugin.name())
                    }
                }
                Err(e) => format!("failed to save the plugins: {e}"),
            },
            Err(e) => e,
        };
        let rows = self.plugin_rows();
        if let Some(Overlay::Settings(s)) = &mut self.overlay {
            s.plugins = rows;
            s.notice = Some(notice);
        }
    }
}

fn hook_name(event: &control::Event) -> Option<&'static str> {
    match event.what {
        control::What::Opened { .. } => Some("opened"),
        control::What::Closed { .. } => Some("closed"),
        control::What::Status { .. } => Some("status"),
        control::What::Exited { .. } => Some("exited"),
        control::What::Dropped { .. }
        | control::What::Clipboard { .. }
        | control::What::Bell { .. }
        | control::What::Notice { .. }
        | control::What::Message { .. }
        | control::What::Recap { .. }
        | control::What::Bot { .. }
        | control::What::Tunnel { .. }
        | control::What::Heavy { .. }
        | control::What::LastMessage { .. } => None,
    }
}

fn plugin_row(plugin: &Plugin, running: Option<&str>) -> PluginRow {
    PluginRow {
        id: plugin.entry.id.clone(),
        label: plugin.label(),
        on: plugin.runs().is_some(),
        note: plugin.note(running),
        broken: plugin.manifest.is_err(),
    }
}
