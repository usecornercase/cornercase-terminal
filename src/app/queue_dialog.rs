use std::collections::BTreeMap;
use std::path::Path;

use crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use super::App;
use super::overlay::Overlay;
use super::text_fields::FieldArea;
use super::toast::Toast;
use crate::accounts::AgentAccounts;
use crate::agents;
use crate::control::QueueAdd;
use crate::editor::Editor;
use crate::git;
use crate::issues::browser::Place;
use crate::issues::{self, Issue};
use crate::list::{COMBO_ROWS, Combo};
use crate::machines::memory::is_auto;
use crate::project::{Hierarchy, Project, Workspace};
use crate::queue;
use crate::queue::form::{Choice, Choices, Control, Form, Room, Step, When};
use crate::ui;

impl App {
    pub(super) fn new_queue_form(&mut self, id: Option<u64>) {
        let entry = id.and_then(|id| self.panels.queued.queue().entry(id)).cloned();
        let places = self.queue_places_for(entry.as_ref());
        self.open_queue_form(entry.as_ref(), places);
    }

    pub(in crate::app) fn new_bot_routine_form(&mut self, bot: &str) {
        let places = self.bot_choice(bot).into_iter().collect();
        self.open_queue_form(None, places);
        if let Some(Overlay::Queue(form)) = &mut self.overlay {
            form.when = When::Daily.combo();
            form.refit();
        }
    }

    fn open_queue_form(&mut self, entry: Option<&queue::Entry>, places: Vec<Choice>) {
        let id = entry.map(|entry| entry.id);
        let matching = matching_places(&places, entry);
        let place = self.current_place(&places, &matching);
        let confirmed = if entry.is_some() { matching.len() == 1 } else { !places.is_empty() };
        let kinds = self.queue_kinds(entry);
        let agent = entry.and_then(|entry| kinds.iter().position(|kind| *kind == entry.task.agent)).unwrap_or_default();
        let zone = self.queue_zone(entry);
        let at = entry.map_or_else(crate::time::now, |entry| entry.task.at);
        let shown = queue::clock::display(at, &zone);
        let (date, clock) = shown.split_once(' ').unwrap_or((&shown, "09:00"));
        let flows = self.queue_flows(places.get(place).and_then(choice_project));
        let choices = Choices { places, place: confirmed.then_some(place), kinds, agent, flows };
        let mut form = Form::new(choices, zone, date);
        if let Some(entry) = entry {
            fill_from_entry(&mut form, entry, id, clock);
        }
        if let Some(area) = self.panels.queued.area().filter(|_| entry.is_some()) {
            let field = ui::queue_form::text(area, &form, Control::Prompt);
            form.prompt.reveal(usize::from(field.width.max(1)), usize::from(field.height.max(1)));
        }
        self.stash_back();
        self.overlay = Some(Overlay::Queue(Box::new(form)));
        self.queue_modes();
        self.queue_accounts(entry.map(|entry| &entry.task.accounts));
        if let Some(Overlay::Queue(form)) = &mut self.overlay
            && let Some(entry) = entry
        {
            keep_mode(form, entry.task.mode.as_deref().unwrap_or(agents::DEFAULT_MODE));
        }
        self.queue_cleanup_off();
    }

    fn queue_flows(&self, project: Option<&Path>) -> Vec<String> {
        self.flow_listing(project).flows.iter().map(|saved| saved.flow.name.clone()).collect()
    }

    fn current_place(&self, places: &[Choice], matching: &[usize]) -> usize {
        if let Some(&first) = matching.first() {
            return first;
        }
        let Some(project) = self.project() else { return 0 };
        let workspace = project.workspace().map(|workspace| workspace.id);
        places
            .iter()
            .position(|choice| choice.place.project == project.path && choice.place.workspace_id == workspace)
            .unwrap_or_default()
    }

    fn queue_zone(&self, entry: Option<&queue::Entry>) -> String {
        match entry {
            Some(entry) => entry.task.zone.clone(),
            None => self.window_zone(),
        }
    }

    pub(super) fn stash_back(&mut self) {
        let back = match self.overlay.take() {
            Some(back @ (Overlay::Issues(_) | Overlay::BotRoutines(_) | Overlay::QueueList(_))) => Some(Box::new(back)),
            other => {
                self.overlay = other;
                None
            }
        };
        self.panels.queued.keep_back(back);
    }

    fn queue_kinds(&self, entry: Option<&queue::Entry>) -> Vec<String> {
        let mut kinds: Vec<_> = std::iter::once(agents::AUTO.to_string()).chain(agents::kinds(&self.config)).collect();
        if let Some(entry) = entry
            && !kinds.contains(&entry.task.agent)
        {
            kinds.push(entry.task.agent.clone());
        }
        kinds
    }

    fn queue_places_for(&self, entry: Option<&queue::Entry>) -> Vec<Choice> {
        match entry.and_then(queue::Entry::bot) {
            Some(bot) => self.bot_choice(bot).into_iter().collect(),
            None => self.queue_places(),
        }
    }

    fn bot_choice(&self, bot: &str) -> Option<Choice> {
        let live = self.panels.bots.live.iter().find(|live| live.bot.id == bot)?;
        Some(Choice {
            label: format!("bot: {}", live.bot.name),
            place: queue::Place { bot: Some(live.bot.id.clone()), ..queue::Place::default() },
            worktree: false,
        })
    }

    fn queue_places(&self) -> Vec<Choice> {
        let mut places = Vec::new();
        for project in self.projects.iter().filter(|project| !project.closing) {
            places.push(Choice {
                label: format!("{} · root", self.project_label(project)),
                place: queue::Place {
                    project: project.path.clone(),
                    workspace: None,
                    workspace_name: None,
                    workspace_id: None,
                    server: String::new(),
                    branch: None,
                    bot: None,
                },
                worktree: git::is_repo_root(&project.path),
            });
            let open = project.workspaces.iter().filter(|workspace| workspace.open());
            places.extend(open.map(|workspace| self.workspace_choice(project, workspace)));
        }
        places
    }

    fn workspace_choice(&self, project: &Project, workspace: &Workspace) -> Choice {
        let twins =
            project.workspaces.iter().filter(|other| other.open() && other.label() == workspace.label()).count();
        let label = if twins > 1 {
            format!("{} › {} (workspace {})", self.project_label(project), workspace.label(), workspace.id)
        } else {
            format!("{} › {}", self.project_label(project), workspace.label())
        };
        Choice {
            label,
            place: queue::Place {
                project: project.path.clone(),
                workspace: Some(workspace.path.clone()),
                workspace_name: workspace.name.clone(),
                workspace_id: Some(workspace.id),
                server: crate::control::server_token().into(),
                branch: None,
                bot: None,
            },
            worktree: false,
        }
    }

    pub(super) fn schedule_issue(&mut self, issue: &Issue, agent: &str, place: Option<Place>) {
        let project = place.as_ref().map(|place| place.project).or(match &self.overlay {
            Some(Overlay::Issues(browser)) => Some(browser.project),
            _ => None,
        });
        let branch = project.map_or_else(|| issues::branch(issue), |project| self.issue_branch(issue, project));
        let prompt = issues::prompt(&self.config.prompt, issue, &branch);
        let chosen = self.chosen_accounts();
        self.new_queue_form(None);
        if let Some(Overlay::Queue(form)) = &mut self.overlay {
            form.label = Some(format!("{} {}", issue.key, issue.title));
            form.prompt = Editor::new(&prompt);
            form.branch = Editor::new(&branch);
            form.focus = Control::When;
            if let Some(i) = form.agent.options().iter().position(|kind| kind == agent) {
                form.agent.choose(i);
            }
            let path = project.and_then(|id| self.projects.project_index(id)).map(|p| &self.projects[p].path);
            let workspace =
                place.as_ref().and_then(|place| place.workspace).and_then(|id| self.projects.workspace_by(id));
            let found = form.places.iter().position(|choice| {
                Some(&choice.place.project) == path
                    && choice.place.workspace_id == workspace.map(|workspace| workspace.id)
            });
            form.place = Combo::new(form.place.options().to_vec(), found);
            let worktree =
                place.map_or_else(|| path.is_some_and(|path| git::is_repo_root(path)), |place| place.worktree);
            form.open_in.choose(usize::from(worktree));
        }
        self.queue_modes();
        self.queue_accounts(Some(&chosen));
    }

    fn queue_kind(&self) -> String {
        let Some(Overlay::Queue(form)) = &self.overlay else { return String::new() };
        if form.flow().is_some() {
            return String::new();
        }
        let selected = form.agent.label().filter(|kind| *kind != agents::AUTO).map(str::to_string);
        self.agent_kind(None, selected).unwrap_or_default()
    }

    fn queue_accounts(&mut self, saved: Option<&BTreeMap<String, String>>) {
        let kind = self.queue_kind();
        let account = self.account_choices().and_then(|choices| {
            let agent = choices.of(&kind)?;
            let saved = saved.and_then(|saved| saved.get(&kind)).map(String::as_str);
            Some(AgentAccounts::new(kind.clone(), &agent.names, agent.labels.clone(), &agent.active).keeping(saved))
        });
        if let Some(Overlay::Queue(form)) = &mut self.overlay {
            if let Some(gone) = account.as_ref().and_then(AgentAccounts::missing) {
                form.error = Some(format!("the {kind} account `{gone}` is gone: pick another account"));
            }
            form.account = account;
        }
    }

    fn queue_modes(&mut self) {
        let kind = self.queue_kind();
        let table = agents::modes(&self.config, &kind);
        let chosen = agents::mode_of(&kind, &agents::args(&self.config, &kind), &table);
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return };
        let modes: Vec<String> =
            std::iter::once(agents::DEFAULT_MODE.into()).chain(table.into_iter().map(|(name, _)| name)).collect();
        let at = chosen.and_then(|chosen| modes.iter().position(|name| *name == chosen)).unwrap_or(0);
        form.mode = Combo::new(modes, Some(at));
    }

    pub(super) fn queue_key(&mut self, key: KeyEvent, area: Rect) {
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return };
        if form.busy {
            return;
        }
        let room = Room {
            width: usize::from(ui::queue_form::text(area, form, form.focus).width.max(1)),
            list: ui::queue_form::list(area, form).map_or(COMBO_ROWS, ui::combo::rows),
            prompt: usize::from(ui::queue_form::text(area, form, Control::Prompt).height.max(1)),
        };
        match form.key(key, room) {
            Step::Submit => self.submit_queue(),
            Step::Cancel => self.close_queue_form(None),
            Step::Chose(control) => self.queue_chose(control),
            Step::None => {}
        }
    }

    fn queue_chose(&mut self, control: Control) {
        match control {
            Control::When | Control::Place => self.queue_refit(),
            Control::Agent => {
                self.queue_modes();
                self.queue_accounts(None);
                self.queue_cleanup_off();
            }
            _ => {}
        }
    }

    fn queue_refit(&mut self) {
        let (project, kept) = match &self.overlay {
            Some(Overlay::Queue(form)) => {
                (form.choice().and_then(choice_project).map(Path::to_path_buf), form.flow().map(str::to_string))
            }
            _ => return,
        };
        let before = self.queue_kind();
        let mut flows = self.queue_flows(project.as_deref());
        flows.extend(kept.filter(|kept| !flows.contains(kept)));
        if let Some(Overlay::Queue(form)) = &mut self.overlay {
            form.flows = flows;
            form.refit();
        }
        if self.queue_kind() != before {
            self.queue_modes();
            self.queue_accounts(None);
        }
        self.queue_cleanup_off();
    }

    fn queue_cleanup_off(&mut self) {
        let kind = self.queue_kind();
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return };
        let unknown = form.flow().is_none() && !kind.is_empty() && !agents::reads_status(&kind);
        form.cleanup_off = unknown.then(|| format!("cornercase cannot tell when {kind} finishes"));
        if form.cleanup_off.is_some() {
            form.cleanup = false;
            if form.focus == Control::Cleanup {
                form.focus = Control::Agent;
            }
        }
    }

    pub(super) fn queue_text(&mut self, area: Rect, control: Control) -> Option<(FieldArea, &mut Editor)> {
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return None };
        let text = ui::queue_form::text(area, form, control);
        let prompt = control == Control::Prompt;
        let shown = prompt.then(|| ui::queue_form::top(area, form));
        let editor = form.editor(control)?;
        let top = shown.unwrap_or_else(|| ui::first_line(editor, text));
        Some((FieldArea { text, width: usize::from(text.width.max(1)), top, scrolls: prompt }, editor))
    }

    pub(super) fn queue_form_mouse(&mut self, event: MouseEvent, pos: Position, area: Rect) {
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return };
        if form.busy {
            return;
        }
        if let Some(delta) = super::input::wheel(event.kind) {
            wheel_form(form, delta, area, pos);
            return;
        }
        if event.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        match ui::queue_form::hit(area, form, pos) {
            Some(ui::queue_form::Hit::Cancel) => self.close_queue_form(None),
            Some(ui::queue_form::Hit::Submit) => self.submit_queue(),
            Some(ui::queue_form::Hit::Close) | None => form.close_lists(),
            Some(ui::queue_form::Hit::Choose(i)) => {
                if let Some(open) = choose_in_list(form, i) {
                    self.queue_chose(open);
                }
            }
            Some(ui::queue_form::Hit::Control(control, row, col)) => press_control(form, area, (control, row, col)),
        }
    }

    fn submit_queue(&mut self) {
        let Some(Overlay::Queue(form)) = &self.overlay else { return };
        if form.busy {
            return;
        }
        let id = form.id;
        if let Some(bot) = form.bot() {
            let add = bot_add(form, bot);
            return self.finish_submit(id, &add);
        }
        let add = match self.form_target(form) {
            Ok((project, workspace)) => self.queue_add(form, project, workspace),
            Err(reason) => {
                self.queue_form_done(Err(reason.into()));
                return;
            }
        };
        self.finish_submit(id, &add);
    }

    fn finish_submit(&mut self, id: Option<u64>, add: &QueueAdd) {
        match self.add_queue_request(None, None, id, add) {
            Ok(Some(value)) => {
                self.queue_form_done(value["id"].as_u64().ok_or_else(|| "the queue returned no id".into()));
            }
            Ok(None) => {
                if let Some(Overlay::Queue(form)) = &mut self.overlay {
                    form.busy = true;
                }
            }
            Err(reason) => self.queue_form_done(Err(reason.into())),
        }
    }

    fn form_target(&self, form: &Form) -> Result<(u64, Option<u64>), &'static str> {
        let Some(place) = form.choice() else {
            return Err(if form.places.is_empty() {
                "open a project before scheduling an agent"
            } else {
                "choose an open place before scheduling"
            });
        };
        let Some(project) =
            self.projects.iter().find(|project| !project.closing && project.path == place.place.project)
        else {
            return Err("the selected project closed; choose an open place");
        };
        let workspace = place.place.workspace.as_ref().and_then(|path| {
            let at = self.projects.workspace_in(project.id, place.place.workspace_id?)?;
            Some(self.projects.workspace(at)).filter(|workspace| workspace.open() && workspace.path == *path)
        });
        if place.place.workspace.is_some() && workspace.is_none() {
            return Err("the selected workspace closed; choose an open place");
        }
        Ok((project.id, workspace.map(|workspace| workspace.id)))
    }

    fn queue_add(&self, form: &Form, project: u64, workspace: Option<u64>) -> QueueAdd {
        if form.kind().repeats() {
            return self.routine_add(form, project);
        }
        if form.kind() == When::Free {
            let flow = form.flow().map(str::to_string);
            let agent = flow.is_none().then(|| form.agent.label().map(str::to_string)).flatten();
            let mode = flow.is_none().then(|| self.chosen_mode(form, agent.as_ref())).flatten();
            return QueueAdd {
                when: Some("free".into()),
                agent,
                mode,
                flow,
                accounts: self.queue_chosen_accounts(form),
                ..place_add(form, project, workspace)
            };
        }
        let agent = form.agent.label().map(str::to_string);
        let mode = self.chosen_mode(form, agent.as_ref());
        QueueAdd {
            at: form.at(),
            agent,
            mode,
            accounts: self.queue_chosen_accounts(form),
            ..place_add(form, project, workspace)
        }
    }

    fn chosen_mode(&self, form: &Form, agent: Option<&String>) -> Option<String> {
        let mode = form.mode.label().unwrap_or(agents::DEFAULT_MODE).to_string();
        let captured_default = mode == agents::DEFAULT_MODE
            && form
                .id
                .and_then(|id| self.panels.queued.queue().entry(id))
                .is_some_and(|entry| agent == Some(&entry.task.agent) && entry.task.mode.is_none());
        (!captured_default).then_some(mode)
    }

    fn routine_add(&self, form: &Form, project: u64) -> QueueAdd {
        let flow = form.flow().map(str::to_string);
        QueueAdd {
            zone: form.zone.clone(),
            agent: flow.is_none().then(|| form.agent.label().map(str::to_string)).flatten(),
            mode: if flow.is_none() {
                self.chosen_mode(form, form.agent.label().map(str::to_string).as_ref())
            } else {
                None
            },
            project: Some(project),
            prompt: Some(form.prompt.text()),
            label: form.label.clone(),
            accounts: self.queue_chosen_accounts(form),
            repeat: form.repeat(),
            cleanup: Some(form.cleanup),
            flow,
            ..QueueAdd::default()
        }
    }

    fn queue_chosen_accounts(&self, form: &Form) -> BTreeMap<String, String> {
        let Some((kind, name)) = form.chosen_account() else { return BTreeMap::new() };
        let entry = form.id.and_then(|id| self.panels.queued.queue().entry(id));
        if entry.is_some_and(|entry| !entry.task.accounts.contains_key(kind)) {
            let active = self.account_choices().and_then(|choices| Some(choices.of(kind)?.active.clone()));
            if active.as_deref() == Some(name) {
                return BTreeMap::new();
            }
        }
        BTreeMap::from([(kind.to_string(), name.to_string())])
    }

    pub(super) fn queue_form_done(&mut self, reply: Result<u64, String>) {
        let form = match &mut self.overlay {
            Some(Overlay::Queue(form)) => Some(form),
            _ => None,
        };
        match (reply, form) {
            (Ok(id), form) => {
                if form.is_some() {
                    self.close_queue_form(Some(id));
                }
                let text = self.scheduled_text(id);
                self.messages.toast = Some(Toast::new(text, ui::ToastIcon::Check));
            }
            (Err(reason), Some(form)) => {
                form.busy = false;
                form.error = Some(reason);
            }
            (Err(reason), None) => {
                self.messages.toast = Some(Toast::new(format!("could not schedule: {reason}"), ui::ToastIcon::Bug));
            }
        }
    }

    fn scheduled_text(&self, id: u64) -> String {
        match self.panels.queued.queue().entry(id).filter(|entry| entry.is_routine()) {
            Some(entry) => {
                let next = queue::clock::display(entry.task.at, &entry.task.zone);
                format!("scheduled routine {id}, next at {next}")
            }
            None => format!("scheduled queue entry {id}"),
        }
    }

    pub(super) fn close_queue_form(&mut self, saved: Option<u64>) {
        let back = self.panels.queued.take_back().map(|back| *back);
        match (back, saved) {
            (Some(Overlay::Issues(_)), Some(id)) => return self.open_queue(Some(id)),
            (Some(Overlay::Issues(mut browser)), None) => {
                browser.scheduling = false;
                self.overlay = Some(Overlay::Issues(browser));
            }
            (Some(Overlay::QueueList(dialog)), saved) => {
                self.overlay = Some(Overlay::QueueList(dialog));
                self.sync_queued();
                if let (Some(id), Some(Overlay::QueueList(dialog))) = (saved, &mut self.overlay) {
                    dialog.select(id);
                }
            }
            (back, _) => self.overlay = back,
        }
        self.sync_queued();
    }

    pub(super) fn queue_form_paste(&mut self, text: &str, area: Rect) {
        let Some(Overlay::Queue(form)) = &mut self.overlay else { return };
        if form.busy || form.opened().is_some() {
            return;
        }
        let field = ui::queue_form::text(area, form, form.focus);
        let (width, rows) = (usize::from(field.width.max(1)), usize::from(field.height.max(1)));
        let prompt = form.focus == Control::Prompt;
        let Some(editor) = form.editor(form.focus) else { return };
        if prompt {
            editor.insert_lines(text);
            editor.reveal(width, rows);
        } else {
            editor.insert(text);
        }
    }

    pub(super) fn queue_form_view(form: &Form) -> Box<Form> {
        Box::new(form.clone())
    }
}

fn choice_project(choice: &Choice) -> Option<&Path> {
    choice.place.bot.is_none().then_some(choice.place.project.as_path())
}

fn bot_add(form: &Form, bot: &str) -> QueueAdd {
    QueueAdd {
        at: if form.kind().repeats() { String::new() } else { form.at() },
        zone: form.zone.clone(),
        prompt: Some(form.prompt.text()),
        label: form.label.clone(),
        repeat: form.repeat(),
        bot: Some(bot.to_string()),
        ..QueueAdd::default()
    }
}

fn matches_place(choice: &Choice, entry: &queue::Entry) -> bool {
    let place = &entry.task.place;
    if choice.place.bot.is_some() || place.bot.is_some() {
        return choice.place.bot == place.bot;
    }
    if place.server == crate::control::server_token() && place.workspace_id.is_some() {
        choice.place.workspace_id == place.workspace_id
    } else {
        choice.place.project == place.project
            && choice.place.workspace == place.workspace
            && choice.place.workspace_name == place.workspace_name
    }
}

fn matching_places(places: &[Choice], entry: Option<&queue::Entry>) -> Vec<usize> {
    let Some(entry) = entry else { return Vec::new() };
    places.iter().enumerate().filter(|(_, choice)| matches_place(choice, entry)).map(|(i, _)| i).collect()
}

fn place_add(form: &Form, project: u64, workspace: Option<u64>) -> QueueAdd {
    QueueAdd {
        zone: form.zone.clone(),
        project: Some(project),
        workspace,
        worktree: form.worktree().then(|| form.branch.text()),
        prompt: Some(form.prompt.text()),
        label: form.label.clone(),
        submit: form.id.is_none().then_some(true),
        ..QueueAdd::default()
    }
}

fn fill_routine(form: &mut Form, entry: &queue::Entry) {
    let Some(repeat) = entry.task.repeat else { return };
    let text = repeat.to_string();
    let (head, clock) = text.split_once(' ').map_or((text.as_str(), None), |(head, clock)| (head, Some(clock)));
    let day = queue::form::DAYS.iter().position(|day| *day == head);
    let (kind, amount) = match (head, day) {
        ("day", _) => (When::Daily, None),
        ("weekday", _) => (When::Weekdays, None),
        (_, Some(_)) => (When::Weekly, None),
        _ => (When::Every, Some(head)),
    };
    form.when = kind.combo();
    if let Some(clock) = clock {
        form.clock = Editor::new(clock);
    }
    if let Some(day) = day {
        form.day.choose(day);
    }
    if let Some(amount) = amount {
        let split = amount.len().saturating_sub(1);
        let unit = amount.get(split..).and_then(|letter| letter.chars().next());
        form.amount = Editor::new(amount.get(..split).unwrap_or_default());
        if let Some(at) = queue::form::UNITS.iter().position(|(_, letter)| Some(*letter) == unit) {
            form.unit.choose(at);
        }
    }
    form.cleanup = entry.task.cleanup;
    fill_flow(form, entry);
}

fn fill_flow(form: &mut Form, entry: &queue::Entry) {
    if let Some(flow) = &entry.task.flow
        && !form.flows.contains(flow)
    {
        form.flows.push(flow.clone());
    }
    form.refit();
    let flow = entry.task.flow.as_ref().map(|flow| format!("{flow} (flow)"));
    if let Some(at) = flow.and_then(|flow| form.agent.options().iter().position(|option| *option == flow)) {
        form.agent.choose(at);
    }
}

fn fill_from_entry(form: &mut Form, entry: &queue::Entry, id: Option<u64>, clock: &str) {
    form.id = id;
    form.label = (entry.task.label != queue::prompt_name(&entry.task.prompt)).then(|| entry.task.label.clone());
    form.prompt = Editor::new(&entry.task.prompt);
    form.when = When::On.combo();
    form.clock = Editor::new(clock);
    fill_routine(form, entry);
    if entry.is_free() {
        form.when = When::Free.combo();
        form.machine = entry.task.machine.clone().filter(|machine| !is_auto(machine));
        fill_flow(form, entry);
    }
    form.open_in.choose(usize::from(entry.task.place.branch.is_some()));
    form.branch = Editor::new(entry.task.place.branch.as_deref().unwrap_or_default());
}

fn keep_mode(form: &mut Form, mode: &str) {
    let mut modes = form.mode.options().to_vec();
    let chosen = modes.iter().position(|name| name == mode).unwrap_or_else(|| {
        modes.push(mode.to_string());
        modes.len() - 1
    });
    form.mode = Combo::new(modes, Some(chosen));
}

fn wheel_form(form: &mut Form, delta: isize, area: Rect, pos: Position) {
    let prompt = ui::queue_form::text(area, form, Control::Prompt);
    if form.opened().is_none() && prompt.contains(pos) {
        form.scroll_prompt(delta, usize::from(prompt.width.max(1)), usize::from(prompt.height.max(1)));
    } else {
        wheel_lists(form, delta, area);
    }
}

fn wheel_lists(form: &mut Form, delta: isize, area: Rect) {
    let rows = ui::queue_form::list(area, form).map(ui::combo::rows);
    if let (Some(open), Some(rows)) = (form.opened(), rows) {
        form.combo(open).into_iter().for_each(|combo| combo.scroll_by(delta, rows));
    }
}

fn choose_in_list(form: &mut Form, i: usize) -> Option<Control> {
    let open = form.opened()?;
    let changed = form.combo(open).is_some_and(|combo| combo.pick(i));
    if !changed {
        return None;
    }
    form.chose(open);
    Some(open)
}

fn press_control(form: &mut Form, area: Rect, (control, row, col): (Control, usize, usize)) {
    let r = ui::queue_form::text(area, form, control);
    let opening = form.combo_of(control).is_some_and(|combo| !combo.is_open());
    form.focus_on(control);
    if control == Control::Cleanup {
        form.cleanup = !form.cleanup;
        return;
    }
    let top = (control == Control::Prompt).then(|| ui::queue_form::top(area, form));
    if let Some(editor) = form.editor(control) {
        let line = top.unwrap_or_else(|| ui::first_line(editor, r)) + row;
        editor.place(usize::from(r.width.max(1)), line, col);
    } else if opening {
        form.combo(control).into_iter().for_each(Combo::open);
    }
}
