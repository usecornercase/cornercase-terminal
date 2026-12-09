mod bot;
mod free;
mod prepare;
mod room;
mod routine;
mod run;
mod show;

use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use serde_json::json;

use super::{Asked, Asker, Handled, Stage, Waits};
use crate::agents;
use crate::agents::usage;
use crate::app::App;
use crate::app::queue_panel::QueueEvent;
use crate::control::contract::{Code, Refusal};
use crate::control::{self, QueueAdd};
use crate::error::Error;
use crate::issues;
use crate::issues::Client;
use crate::issues::locate::Locator;
use crate::log::{Job, Level};
use crate::project::{Hierarchy, WorkspaceAt};
use crate::queue::{self, Place, State};

impl App {
    pub(super) fn queue_request(&mut self, asked: Asked, command: control::Queue) -> Handled {
        let Asked { client, asker, area, now } = asked;
        match command {
            control::Queue::List => Ok(Some(json!({ "entries": self.panels.queued.listed() }))),
            control::Queue::Remove(id) => self.remove_queue_request(id),
            control::Queue::Run(id) => self.run_queue_request(id, area, now),
            control::Queue::Add(add) => self.add_queue_request(Some(client), asker.caller, None, &add),
            control::Queue::Edit { id, add } => self.add_queue_request(Some(client), asker.caller, Some(id), &add),
            control::Queue::ClearStarted => {
                let entries = self.panels.queued.clear_started();
                Ok(Some(self.queue_removal(entries)))
            }
            control::Queue::Restore(undo) => self.restore_queue_request(undo),
            control::Queue::Pause(id) => self.pause_queue_request(id, true),
            control::Queue::Resume(id) => self.pause_queue_request(id, false),
            control::Queue::First(id) => self.first_queue_request(id),
        }
    }

    fn remove_queue_request(&mut self, id: u64) -> Handled {
        let entries = self.panels.queued.remove(id)?;
        Ok(Some(self.queue_removal(entries)))
    }

    pub(super) fn queue_removal(&mut self, entries: Vec<queue::Entry>) -> serde_json::Value {
        let mut value = json!({ "entries": answered(&entries) });
        if let Some(undo) = self.panels.queued.keep_removed(entries) {
            value["undo"] = json!(undo);
        }
        value
    }

    fn restore_queue_request(&mut self, undo: u64) -> Handled {
        let entries = self.panels.queued.take_removed(undo).ok_or_else(|| {
            Refusal::new(
                Code::NotFound,
                format!(
                    "there is no queue removal {undo} to undo: it was undone already, or is older than the last {}",
                    queue::UNDOS
                ),
            )
        })?;
        let value = json!({ "entries": answered(&entries) });
        self.panels.queued.restore(entries);
        Ok(Some(value))
    }

    fn run_queue_request(&mut self, id: u64, area: Option<Rect>, now: Instant) -> Handled {
        self.set_queue_area(super::sized(area)?);
        if self.panels.queued.queue().entry(id).is_some_and(queue::Entry::is_routine) {
            let run = self.start_routine_now(id, now)?;
            return Ok(Some(json!({ "id": id, "run": run })));
        }
        if let Err(reason) = self.run_queued(id, now) {
            let unfinished = |entry: &queue::Entry| {
                !matches!(entry.state, State::Starting | State::Started { .. } | State::Answered { .. })
            };
            if self.panels.queued.queue().entry(id).is_some_and(unfinished) {
                self.fail_queued(id, &reason);
            }
            return Err(reason.into());
        }
        Ok(Some(json!({ "id": id })))
    }

    pub(in crate::app) fn add_queue_request(
        &mut self,
        client: Option<u64>,
        caller: Option<u64>,
        edit: Option<u64>,
        add: &QueueAdd,
    ) -> Handled {
        if edit.is_some_and(|id| self.panels.queued.starting(id)) {
            return Err("this entry is already starting".into());
        }
        let old = edit
            .map(|id| self.panels.queued.queue().entry(id).cloned().ok_or_else(|| queue::missing(id)))
            .transpose()?;
        if !free::is_free_request(add, old.as_ref()) {
            free::refuse_workspace_name(add)?;
        }
        if add.bot.is_some() || old.as_ref().is_some_and(queue::Entry::is_bot) {
            if add.when.is_some() || add.machine.is_some() {
                return Err("a bot's entry runs in its own folder: it cannot wait for a machine".into());
            }
            return self.bot_queue_request(client, edit, add, old.as_ref());
        }
        if free::is_free_request(add, old.as_ref()) {
            free::refuse_free_mix(add, old.as_ref())?;
        } else if routine::is_routine_request(add, old.as_ref()) {
            return self.routine_request(caller, edit, add, old.as_ref());
        }
        let prepared = self.prepare_queue(caller, add, old.as_ref())?;
        self.schedule_prepared(client, edit, prepared)
    }

    fn schedule_prepared(&mut self, client: Option<u64>, edit: Option<u64>, mut prepared: Prepared) -> Handled {
        if prepared.issue.is_none() && prepared.probe.is_none() {
            return self.add_queue_now(edit, &mut prepared);
        }
        if let Some(client) = client {
            let key = self.clients.requests.key();
            self.clients.requests.push(
                client,
                key,
                Waits { done: control::Done::default(), stage: Stage::Reading, timeout: None },
            );
        }
        let job = Job::new(Level::Info, "queue", "prepare");
        self.spawn_job(
            job,
            move || prepared.finish(),
            move |result, _| {
                let result = result.map_err(|error| error.to_string());
                Some(crate::app::AppEvent::Queue(Box::new(QueueEvent { client, edit, result })))
            },
        );
        Ok(None)
    }

    fn prepare_queue(
        &mut self,
        caller: Option<u64>,
        add: &QueueAdd,
        old: Option<&queue::Entry>,
    ) -> Result<Prepared, Refusal> {
        let mut task = self.queue_task(caller, add, old)?;
        if free::is_free_request(add, old) {
            self.make_free(&mut task, add, old)?;
        }
        self.requested_accounts(None, &task.accounts)?;
        let (at, kept_at) = queue_time(add, old, &task.zone);
        let project = self
            .projects
            .iter()
            .find(|project| !project.closing && project.path == task.place.project)
            .ok_or("the queued project is closed")?
            .id;
        let issue = self.queue_issue(project, add)?;
        if issue.is_none() && task.prompt.trim().is_empty() {
            return Err("a queue entry needs --prompt or --issue".into());
        }
        let probe = self.queue_probe(&at)?;
        let repo_root = crate::git::is_repo_root(&task.place.project);
        let (named, follow) = (add.label.is_some(), add.worktree.is_none());
        let template = self.config.prompt.clone();
        let naming = (self.config.issue_branch.clone(), self.branch_user(Some(&task.place.project)));
        let clock = crate::time::now();
        Ok(Prepared { task, at, kept_at, issue, probe, clock, template, naming, named, follow, repo_root })
    }

    pub(super) fn queue_probe(&self, at: &str) -> Result<Option<(agents::Known, String, Duration)>, String> {
        let reset = reset_agent(at)?;
        Ok(reset.map(|agent| (agent, agents::command(&self.config, agent.name()), self.usages.timeout())))
    }

    fn add_queue_now(&mut self, edit: Option<u64>, prepared: &mut Prepared) -> Handled {
        let Prepared { task, at, kept_at, clock, .. } = prepared;
        if task.wait.is_some() {
            task.at = kept_at.unwrap_or(*clock);
        } else {
            task.at = kept_at.map_or_else(|| queue::clock::parse(at, &task.zone, *clock), Ok)?;
            if task.at <= *clock {
                return Err("choose a time in the future".into());
            }
        }
        let task = task.clone();
        let id = self.panels.queued.schedule(edit, task)?;
        Ok(Some(json!({ "id": id })))
    }

    pub(in crate::app) fn queue_reply(&mut self, client: u64, reply: Result<u64, String>) {
        self.clients.requests.pending.retain(|pending| pending.client != Some(client));
        self.answer(Some(client), reply.map(|id| json!({ "id": id })));
    }

    pub(super) fn queue_place(&self, place: &Place) -> Result<(usize, Option<WorkspaceAt>), String> {
        let p = self
            .projects
            .iter()
            .position(|project| !project.closing && project.path == place.project)
            .ok_or_else(|| format!("the queued project {} is closed", place.project.display()))?;
        let at = match (&place.workspace, place.workspace_id) {
            (Some(path), Some(id)) if place.server == control::server_token() => {
                let at = self.usable_workspace(id)?;
                if at.project() != p || self.projects.workspace(at).path != *path {
                    return Err("the queued workspace moved to another folder".into());
                }
                Some(at)
            }
            (Some(path), _) => {
                let mut matching = self.projects[p].workspaces.iter().filter(|workspace| {
                    workspace.open() && workspace.path == *path && workspace.name == place.workspace_name
                });
                let workspace = matching
                    .next()
                    .ok_or_else(|| format!("the queued workspace {} is closed or renamed", path.display()))?;
                let id = workspace.id;
                if matching.next().is_some() {
                    return Err(
                        "the queued workspace has an ambiguous name after restart; edit its place before starting"
                            .into(),
                    );
                }
                Some(self.projects.workspace_in(self.projects[p].id, id).ok_or("the queued workspace is closed")?)
            }
            (None, _) => None,
        };
        Ok((p, at))
    }

    pub(in crate::app) fn run_queued(&mut self, id: u64, now: Instant) -> Result<(), String> {
        let entry = self.panels.queued.queue().entry(id).ok_or_else(|| queue::missing(id))?.clone();
        if entry.is_routine() {
            return self.start_routine_now(id, now).map(drop);
        }
        let begun = matches!(entry.state, State::Starting | State::Started { .. } | State::Answered { .. });
        if begun || self.panels.queued.starting(id) {
            return Err("this queue entry has already started".into());
        }
        if entry.is_bot() {
            return self.run_bot_entry(&entry, now);
        }
        if entry.is_free() {
            return self.run_free_now(id, now);
        }
        if entry.is_run() {
            return self.run_routine(&entry, now);
        }
        let (p, at) = self.queue_place(&entry.task.place)?;
        if !agents::installed(&entry.task.program) {
            return Err(format!("{} is not installed", entry.task.agent));
        }
        let workspace = at.map(|at| self.projects.workspace(at).id);
        let start = queued_start(&entry, (self.projects[p].id, workspace), entry.task.place.branch.clone());
        self.launch_start(id, now, start)
    }

    pub(super) fn launch_start(&mut self, id: u64, now: Instant, start: control::Start) -> Result<(), String> {
        let client = self.mark_starting(id, now)?;
        let asked = Asked { client, asker: Asker::default(), area: self.panels.queued.area(), now };
        let answer = self.start_request(asked, start);
        self.routine_started(client, id, answer)
    }

    pub(in crate::app) fn mark_starting(&mut self, id: u64, now: Instant) -> Result<u64, String> {
        let client = self.panels.queued.start(id, now);
        if let Err(error) = self.panels.queued.save() {
            let reason = format!("cannot save the queue before starting: {error}");
            return Err(self.fail_starting(client, id, reason));
        }
        Ok(client)
    }

    pub(super) fn fail_starting(&mut self, client: u64, id: u64, reason: String) -> String {
        self.panels.queued.finish(client);
        self.panels.queued.fail(id, &reason);
        reason
    }

    pub(in crate::app) fn focus_queued(&mut self, pane: u64, area: Rect) {
        if self.show(control::Item::Pane(pane)).is_ok() {
            self.resize(area);
        }
    }
}

pub(super) fn queued_start(
    entry: &queue::Entry,
    place: (u64, Option<u64>),
    worktree: Option<String>,
) -> control::Start {
    control::Start {
        agent: Some(entry.task.agent.clone()),
        project: Some(place.0),
        workspace: place.1,
        worktree,
        name: Some(entry.task.label.clone()),
        accounts: entry.task.accounts.clone(),
        fresh: entry.task.fresh,
        ..control::Start::default()
    }
}

struct Prepared {
    task: queue::Task,
    at: String,
    kept_at: Option<i64>,
    issue: Option<(Client, Locator)>,
    probe: Option<(agents::Known, String, Duration)>,
    clock: i64,
    template: String,
    naming: (String, String),
    named: bool,
    follow: bool,
    repo_root: bool,
}

impl Prepared {
    fn finish(self) -> Result<queue::Task, Error> {
        let Self { mut task, at, kept_at, issue, probe, clock, template, naming, named, follow, repo_root } = self;
        if let Some((api, locator)) = issue {
            let issue = issues::locate::find(&api, &locator)?;
            let branch = issues::naming::branch(&issue, &naming.0, &naming.1);
            task.prompt = issues::prompt(&template, &issue, &branch);
            if !named {
                task.label = format!("{} {}", issue.key, issue.title);
            }
            if repo_root && task.place.workspace.is_none() && (follow || task.place.branch.is_none()) {
                task.place.branch = Some(branch);
            }
        }
        task.at = match probe {
            _ if task.wait.is_some() => kept_at.unwrap_or(clock),
            Some((agent, command, timeout)) => {
                let report = usage::probe(agent, &command, None, timeout)?;
                reset_time(&report, clock).map_err(Error::Api)?
            }
            None => kept_at.map_or_else(|| queue::clock::parse(&at, &task.zone, clock), Ok).map_err(Error::Api)?,
        };
        Ok(task)
    }
}

fn queue_time(add: &QueueAdd, old: Option<&queue::Entry>, zone: &str) -> (String, Option<i64>) {
    let at = if add.at.is_empty() {
        old.map(|entry| queue::clock::display(entry.task.at, zone)).unwrap_or_default()
    } else {
        add.at.clone()
    };
    let kept_at = old
        .filter(|entry| add.at.is_empty() || add.at == queue::clock::display(entry.task.at, zone))
        .map(|entry| entry.task.at);
    (at, kept_at)
}

fn reset_agent(at: &str) -> Result<Option<agents::Known>, String> {
    match at.trim() {
        "claude reset" => Ok(Some(agents::Known::Claude)),
        "codex reset" => Ok(Some(agents::Known::Codex)),
        at if at.ends_with(" reset") => Err("plan resets are available for claude and codex".into()),
        _ => Ok(None),
    }
}

pub(super) fn reset_time(report: &usage::Report, now: i64) -> Result<i64, String> {
    report
        .windows
        .iter()
        .find(|window| window.label == "session (5h)")
        .and_then(|window| window.resets_at)
        .filter(|at| *at > now)
        .ok_or_else(|| {
            "the plan probe returned no future reset for its 5-hour window; choose a clock time instead".into()
        })
}

fn answered(entries: &[queue::Entry]) -> Vec<queue::Entry> {
    let strip = |entry: &queue::Entry| queue::Entry {
        started: entry.started,
        result: entry.result.as_ref().map(queue::outcome::Outcome::without_record),
        ..queue::Entry::new(entry.id, entry.task.clone(), entry.state.clone())
    };
    entries.iter().map(strip).collect()
}

#[cfg(test)]
mod tests;
