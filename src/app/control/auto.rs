use std::time::{Duration, Instant};

use super::flow::pick;
use super::{Asked, Asker, Handled, NO_PROJECT, Stage, Waits, malformed, none};
use crate::app::App;
use crate::app::machine_memory::REFRESH;
use crate::control::contract::{Code, Refusal};
use crate::control::{Done, FlowRun, Start};
use crate::machines::memory::{Best, Picked, Verdict};
use crate::machines::send::{Send, same_run};
use crate::project::Hierarchy;

const WAIT_AT_MOST: Duration = Duration::from_secs(8);
const BOOT_AND_AUTO: &str = "`machine_boot` names the ids of one machine; `auto` picks one, so it takes the ids here";
const FORCE_AND_AUTO: &str = "`ignore_memory` goes with a machine's name: `auto` already picks by free memory";

pub(in crate::app) enum Wanted {
    Start(Box<Start>),
    StartWith(Box<Start>),
    FlowRun(Box<FlowRun>),
}

impl Wanted {
    fn machine_boot(&self) -> Option<&String> {
        match self {
            Self::Start(start) | Self::StartWith(start) => start.machine_boot.as_ref(),
            Self::FlowRun(run) => run.machine_boot.as_ref(),
        }
    }
}

pub(in crate::app) enum Place {
    Auto(Wanted, u64),
    Named(Box<FlowRun>),
}

impl Place {
    fn machine_boot(&self) -> Option<&String> {
        match self {
            Self::Auto(wanted, _) => wanted.machine_boot(),
            Self::Named(_) => None,
        }
    }

    fn named(&self) -> Option<&str> {
        match self {
            Self::Auto(..) => None,
            Self::Named(run) => run.machine.as_deref(),
        }
    }
}

pub(in crate::app) struct AutoWait {
    key: u64,
    asked: Asked,
    place: Place,
    since: Instant,
}

impl App {
    pub(super) fn auto_start(&mut self, asked: Asked, start: Start, with: bool) -> Handled {
        let project = self.auto_project(asked.asker, start.project, start.workspace)?;
        let wanted = if with { Wanted::StartWith(Box::new(start)) } else { Wanted::Start(Box::new(start)) };
        self.auto_or_wait(asked, wanted, project)
    }

    pub(super) fn auto_flow_run(&mut self, asked: Asked, run: FlowRun) -> Handled {
        if run.ignore_memory {
            return Err(malformed(FORCE_AND_AUTO));
        }
        let project = self.auto_project(asked.asker, run.project, None)?;
        self.auto_or_wait(asked, Wanted::FlowRun(Box::new(run)), project)
    }

    fn auto_project(&self, asker: Asker, project: Option<u64>, workspace: Option<u64>) -> Result<u64, Refusal> {
        if let Some(id) = project {
            return self.projects.project_index(id).map(|_| id).ok_or_else(|| none("project", id));
        }
        if let Some(id) = workspace {
            let at = self.projects.workspace_index(id).ok_or_else(|| none("workspace", id))?;
            return Ok(self.projects[at.project()].id);
        }
        let p = self.here(asker).project.ok_or(NO_PROJECT)?;
        Ok(self.projects[p].id)
    }

    fn auto_or_wait(&mut self, asked: Asked, wanted: Wanted, project: u64) -> Handled {
        self.ready_or_wait(asked, Place::Auto(wanted, project))
    }

    pub(super) fn named_flow_run(&mut self, asked: Asked, run: FlowRun) -> Handled {
        self.ready_or_wait(asked, Place::Named(Box::new(run)))
    }

    fn ready_or_wait(&mut self, asked: Asked, place: Place) -> Handled {
        if place.machine_boot().is_some() {
            return Err(malformed(BOOT_AND_AUTO));
        }
        match place.named() {
            Some(name) => self.refresh_one_memory(name, REFRESH),
            None => {
                self.refresh_memory(REFRESH);
            }
        }
        if !self.reading_memory(&place) {
            return self.memory_go(asked, place);
        }
        let key = self.clients.requests.key();
        let waits = Waits { done: Done::default(), stage: Stage::Reading, timeout: None };
        self.clients.requests.push(asked.client, key, waits);
        let since = Instant::now();
        self.machines.memory.waiting.push(AutoWait { key, asked, place, since });
        Ok(None)
    }

    fn reading_memory(&self, place: &Place) -> bool {
        match place.named() {
            Some(name) => self.memory_asking_of(name),
            None => self.memory_asking(),
        }
    }

    fn memory_go(&mut self, asked: Asked, place: Place) -> Handled {
        match place {
            Place::Auto(wanted, project) => self.auto_go(asked, wanted, project),
            Place::Named(run) => self.named_go(asked, *run),
        }
    }

    pub(in crate::app) fn auto_waiting(&mut self, now: Instant) {
        let waiting = std::mem::take(&mut self.machines.memory.waiting);
        let (ready, still): (Vec<AutoWait>, Vec<AutoWait>) = waiting.into_iter().partition(|wait| {
            !self.reading_memory(&wait.place) || now.saturating_duration_since(wait.since) >= WAIT_AT_MOST
        });
        self.machines.memory.waiting = still;
        for mut wait in ready {
            if self.clients.requests.take(wait.key).is_none() {
                continue;
            }
            wait.asked.now = now;
            let handled = self.memory_go(wait.asked, wait.place);
            self.answer_handled(wait.asked.client, handled);
        }
    }

    pub(in crate::app) fn auto_wake(&self, now: Instant) -> Option<Duration> {
        let since = self.machines.memory.waiting.iter().map(|wait| wait.since).min()?;
        Some((since + WAIT_AT_MOST).saturating_duration_since(now))
    }

    fn memory_needed(&self, wanted: &Wanted, project: u64) -> Result<u64, Refusal> {
        let Wanted::FlowRun(run) = wanted else { return Ok(self.config.default_memory()) };
        Ok(self.flow_needs(project, &run.name)?)
    }

    pub(in crate::app) fn flow_needs(&self, project: u64, name: &str) -> Result<u64, String> {
        let p = self.projects.project_index(project).ok_or_else(|| none("project", project).message)?;
        let (flow, _) = pick(&self.flow_listing(Some(&self.projects[p].path)), name)?;
        Ok(self.memory_of(&flow))
    }

    fn auto_go(&mut self, asked: Asked, wanted: Wanted, project: u64) -> Handled {
        let needs = self.memory_needed(&wanted, project)?;
        let picked = self.pick_machine(project, needs, asked.now);
        let label = self.project_name(project);
        match &picked {
            Picked::Fits(best) => {
                self.clients.requests.picked.insert(asked.client, picked.why(&label));
                self.auto_fits(asked, wanted, project, (best, needs))
            }
            Picked::Nowhere { .. } => Err(Refusal::new(Code::NoRoom, picked.refusal(&label))),
        }
    }

    pub(in crate::app) fn project_name(&self, project: u64) -> String {
        let p = self.projects.project_index(project);
        p.map(|p| self.project_label(&self.projects[p])).unwrap_or_default()
    }

    fn auto_fits(&mut self, asked: Asked, wanted: Wanted, project: u64, (best, needs): (&Best, u64)) -> Handled {
        match best.name.clone() {
            None => self.auto_here(asked, wanted, needs),
            Some(name) => self.auto_there(asked, wanted, (project, &name), needs),
        }
    }

    fn auto_here(&mut self, asked: Asked, wanted: Wanted, needs: u64) -> Handled {
        match wanted {
            Wanted::Start(start) | Wanted::StartWith(start) => {
                self.reserve_agent(None, needs, asked.now);
                self.start_request(asked, Start { machine: None, ..*start })
            }
            Wanted::FlowRun(run) => self.flow_run_request(asked, FlowRun { machine: None, ..*run }),
        }
    }

    fn auto_there(&mut self, asked: Asked, wanted: Wanted, (project, name): (u64, &str), needs: u64) -> Handled {
        let link = self.machine_link(name)?;
        let there = self.project_there(link, project).map(|there| there.id).ok_or_else(|| {
            Refusal::new(Code::Unavailable, format!("the project is no longer on {name}; nothing was started"))
        })?;
        let placed = |start: Box<Start>| Start {
            machine: Some(name.to_string()),
            project: Some(there),
            workspace: None,
            ..*start
        };
        let send = match wanted {
            Wanted::Start(start) => Send::Start(placed(start)),
            Wanted::StartWith(start) => Send::StartWith(placed(start)),
            Wanted::FlowRun(run) => {
                let run = FlowRun { machine: Some(name.to_string()), project: Some(there), ..*run };
                return self.relay_reserving(asked.client, name, Send::FlowRun(run), (needs, asked.now));
            }
        };
        let handled = self.relay_request(asked.client, name, send)?;
        self.reserve_agent(Some(name), needs, asked.now);
        Ok(handled)
    }

    pub(super) fn forced_flow_run(&mut self, asked: Asked, run: FlowRun) -> Handled {
        let name = run.machine.clone().unwrap_or_default();
        let needs = self.named_needs(&name, &run);
        self.relay_reserving(asked.client, &name, Send::FlowRun(run), (needs, asked.now))
    }

    fn named_go(&mut self, asked: Asked, run: FlowRun) -> Handled {
        let name = run.machine.clone().unwrap_or_default();
        if self.awaiting_snapshot(&name) {
            let why = format!("{name} has not reported yet; try again");
            return Err(Refusal::new(Code::Unavailable, why));
        }
        let needs = self.named_needs(&name, &run);
        let Some(candidate) = self.named_candidate(&name, asked.now) else {
            return self.relay_reserving(asked.client, &name, Send::FlowRun(run), (needs, asked.now));
        };
        let send = Send::FlowRun(run);
        match candidate.verdict(needs) {
            Verdict::Fits => {
                let handled = self.relay_reserving(asked.client, &name, send, (needs, asked.now))?;
                self.warn(asked.client, Ok(handled), candidate.warning())
            }
            Verdict::Short(text) => {
                self.same_boot(&name, &send)?;
                Err(Refusal::new(Code::NoRoom, text))
            }
            Verdict::Unchecked => {
                let handled = self.relay_reserving(asked.client, &name, send, (needs, asked.now))?;
                let warning = format!("{name}'s memory is unknown, so its room was not checked");
                self.warn(asked.client, Ok(handled), Some(warning))
            }
        }
    }

    fn same_boot(&self, name: &str, send: &Send) -> Result<(), Refusal> {
        let held = self.machines_in_order().find(|held| held.name.eq_ignore_ascii_case(name));
        let boot = held.and_then(|held| held.seen.as_ref()).map(|seen| seen.boot.as_str());
        same_run(name, send.machine_boot(), boot)
    }

    fn named_needs(&self, name: &str, run: &FlowRun) -> u64 {
        let local = self.machine_link(name).ok().zip(run.project).and_then(|(link, there)| {
            self.projects.iter().find(|p| self.project_there(link, p.id).is_some_and(|pair| pair.id == there))
        });
        let listing = self.flow_listing(local.map(|project| project.path.as_path()));
        let found = pick(&listing, &run.name).ok().and_then(|(flow, _)| flow.memory_needed());
        found.unwrap_or_else(|| self.config.default_memory())
    }
}
