use std::time::Instant;

use super::App;
use super::event::AppEvent;
use super::processes_dialog::{BASELINE, ProcessesEvent};
use super::toast::Toast;
use crate::control::What;
use crate::error::Result;
use crate::host::notify::{self, Notification};
use crate::host::pressure::{self as host_pressure, Reader, Readings};
use crate::log::{self, Job};
use crate::os::pressure::Probe;
use crate::pressure::{self, Episode, Gauge, Level, PressureInfo, Resource, SAMPLE};
use crate::processes::dialog::Sort;
use crate::processes::{self, PaneTree, Sample, sum_cpu, sum_memory};
use crate::project::Hierarchy;
use crate::text::size;
use crate::ui;

const KIND: &str = "pressure";

type Change = (Resource, Level, Level);

fn critical(resource: Resource) -> String {
    pressure::sentence(resource, Level::High, Level::Critical)
}

pub(super) struct PressureState {
    pub(super) read: Reader,
    probe: Probe,
    memory: Gauge,
    cpu: Gauge,
    memory_episode: Episode,
    cpu_episode: Episode,
    next: Option<Instant>,
}

impl Default for PressureState {
    fn default() -> Self {
        Self {
            read: host_pressure::read,
            probe: Probe::new(),
            memory: Gauge::memory(),
            cpu: Gauge::cpu(),
            memory_episode: Episode::default(),
            cpu_episode: Episode::default(),
            next: None,
        }
    }
}

impl PressureState {
    fn sample(&mut self, now: Instant) -> Vec<Change> {
        let before = (self.memory.shown(), self.cpu.shown());
        let (memory, cpu) = match (self.read)(&mut self.probe, now) {
            Readings::Given(info) => (self.memory.set(info.memory), self.cpu.set(info.cpu)),
            Readings::Measured(signals) => {
                let memory = signals.memory.map_or(Level::Unknown, |signal| pressure::classify_memory(&signal));
                let cpu = signals.cpu.map_or(Level::Unknown, |signal| pressure::classify_cpu(&signal));
                (self.memory.step(memory, now), self.cpu.step(cpu, now))
            }
        };
        [(Resource::Memory, before.0, memory), (Resource::Cpu, before.1, cpu)]
            .into_iter()
            .filter_map(|(resource, from, to)| Some((resource, from, to?)))
            .collect()
    }

    fn episode(&mut self, resource: Resource) -> &mut Episode {
        match resource {
            Resource::Memory => &mut self.memory_episode,
            Resource::Cpu => &mut self.cpu_episode,
        }
    }

    fn still_critical(&self, resource: Resource, episode: u64) -> bool {
        let (gauge, current) = match resource {
            Resource::Memory => (&self.memory, &self.memory_episode),
            Resource::Cpu => (&self.cpu, &self.cpu_episode),
        };
        gauge.shown() == Level::Critical && current.number() == episode
    }
}

impl App {
    pub(super) fn watch_pressure(&mut self, now: Instant) {
        let state = &mut self.machines.pressure;
        if state.next.is_some_and(|next| now < next) {
            return;
        }
        state.next = Some(now + SAMPLE);
        for (resource, from, to) in state.sample(now) {
            self.pressure_changed(resource, from, to);
        }
    }

    fn pressure_changed(&mut self, resource: Resource, from: Level, to: Level) {
        log::info!("pressure", "level", resource = resource.name(), from = from.name(), to = to.name());
        if from == Level::Critical && self.machines.pressure.episode(resource).supersede() {
            self.publish_pressure(resource, Level::Critical, &critical(resource), Vec::new());
        }
        if self.machines.pressure.episode(resource).tell(to) {
            self.find_heaviest(resource);
        } else if pressure::told(from, to) {
            self.publish_pressure(resource, to, &pressure::sentence(resource, from, to), Vec::new());
        }
    }

    fn find_heaviest(&mut self, resource: Resource) {
        let places = self.process_places();
        let episode = self.machines.pressure.episode(resource).number();
        let job = Job::new(log::Level::Debug, "pressure", "heaviest").with("resource", resource.name());
        self.spawn_job(
            job,
            move || processes::sample(&places, None, BASELINE),
            move |result, _| Some(AppEvent::Processes(ProcessesEvent::Heaviest { resource, episode, result })),
        );
    }

    pub(super) fn heaviest_answered(&mut self, resource: Resource, episode: u64, result: Result<Sample>) {
        if !self.machines.pressure.still_critical(resource, episode) {
            log::debug!("pressure", "heaviest too late", resource = resource.name());
            return;
        }
        self.machines.pressure.episode(resource).deliver();
        let heaviest = result.ok().and_then(|sample| self.heaviest(resource, &sample));
        let critical = critical(resource);
        let (text, panes) = match heaviest {
            Some((pane, amount)) => (format!("{critical}: {} uses {amount}", self.process_place(pane)), vec![pane]),
            None => (critical, Vec::new()),
        };
        self.publish_pressure(resource, Level::Critical, &text, panes);
        if self.config.pressure_notice {
            self.outbox.notify(Notification::new(&notify::clean(&text), &self.config.desktop_notifications));
            self.messages.toast = Some(Toast::new(text, ui::ToastIcon::Warning));
        }
    }

    fn heaviest(&self, resource: Resource, sample: &Sample) -> Option<(u64, String)> {
        let known = sample.panes.iter().filter(|tree| self.projects.tab_of_pane(tree.pane.id).is_some());
        let cpu = |tree: &&PaneTree| sum_cpu(&tree.procs);
        match resource {
            Resource::Memory => {
                let total = (self.machines.memory.read)().ok()?.total;
                let memory =
                    known.map(|tree| (tree.pane.id, sum_memory(&tree.procs))).max_by_key(|(_, memory)| *memory);
                memory
                    .filter(|(_, memory)| pressure::names_memory(*memory, total))
                    .map(|(pane, memory)| (pane, size(memory)))
            }
            Resource::Cpu => known
                .max_by(|a, b| cpu(a).total_cmp(&cpu(b)))
                .map(|tree| (tree.pane.id, sum_cpu(&tree.procs)))
                .filter(|(_, cpu)| pressure::names_cpu(*cpu))
                .map(|(pane, cpu)| (pane, format!("{} CPU", ui::cpu_text(cpu)))),
        }
    }

    fn publish_pressure(&mut self, resource: Resource, level: Level, text: &str, panes: Vec<u64>) {
        let ids = self.message_ids(None, &panes);
        let what = What::Message {
            kind: KIND.into(),
            message: notify::clean(text),
            panes,
            failed: false,
            run: None,
            role: None,
            resource: Some(resource),
            level: Some(level),
        };
        self.publish_what(what, ids);
    }

    pub(super) fn here_pressure(&self) -> PressureInfo {
        PressureInfo { memory: self.machines.pressure.memory.shown(), cpu: self.machines.pressure.cpu.shown() }
    }

    pub(super) fn pressure_shown(&self) -> Option<(Resource, Level)> {
        pressure::worst(self.here_pressure())
    }

    pub(super) fn open_pressure(&mut self, resource: Resource) {
        self.panels.processes.sort = match resource {
            Resource::Memory => Sort::Memory,
            Resource::Cpu => Sort::Cpu,
        };
        self.open_processes();
    }
}
