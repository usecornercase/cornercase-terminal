use std::time::{Duration, Instant, SystemTime};

use super::App;
use super::control::auto::AutoWait;
use super::machine_links::Held;
use crate::flows::Flow;
use crate::host::memory::{self as host_memory, Reader};
use crate::machines::State;
use crate::machines::memory::{self, Candidate, Left, MemoryInfo, Picked, Reading, Reservations, Short, Taken};
use crate::pressure::PressureInfo;
use crate::time::Stamp;

pub(super) const REFRESH: Duration = Duration::from_secs(30);
pub(super) const PRESSURE_FOR: Duration = Duration::from_secs(120);

pub(super) struct MemoryState {
    pub(super) read: Reader,
    pub(super) reservations: Reservations,
    pub(super) waiting: Vec<AutoWait>,
}

impl Default for MemoryState {
    fn default() -> Self {
        Self { read: host_memory::read, reservations: Reservations::default(), waiting: Vec::new() }
    }
}

fn age(at: SystemTime) -> Duration {
    SystemTime::now().duration_since(at).unwrap_or_default()
}

impl App {
    pub(super) fn here_memory(&self) -> Option<MemoryInfo> {
        let read = (self.machines.memory.read)().ok()?;
        let taken = self.own_taken(Instant::now());
        let info = MemoryInfo::of(read, Some(Stamp(SystemTime::now()).to_string()));
        Some(MemoryInfo { reserved: Some(taken.reserved), growing: Some(taken.growing), ..info })
    }

    fn own_taken(&self, now: Instant) -> Taken {
        self.own_runs().0.plus(self.machines.memory.reservations.on(None, now, None))
    }

    pub(super) fn own_runs(&self) -> (Taken, usize) {
        let running = self.runs.all().iter().filter(|run| run.ended.is_none());
        let running = running.map(|run| (self.memory_of(&run.flow), Some(run.since.elapsed())));
        let starting = self.clients.requests.starting_flows().map(|flow| (self.memory_of(flow), None));
        let runs: Vec<(u64, Option<Duration>)> = running.chain(starting).collect();
        let count = runs.len();
        (memory::taken_by(runs), count)
    }

    pub(super) fn memory_of(&self, flow: &Flow) -> u64 {
        flow.memory_needed().unwrap_or_else(|| self.config.default_memory())
    }

    pub(super) fn here_candidate(&self, now: Instant) -> Candidate {
        Candidate::here((self.machines.memory.read)().ok(), self.own_taken(now)).under(self.here_pressure())
    }

    pub(super) fn short_here(&self, flow: &Flow, now: Instant) -> Option<Short> {
        self.here_candidate(now).short(self.memory_of(flow))
    }

    pub(super) fn held_memory(held: &Held) -> Option<MemoryInfo> {
        let (info, at) = held.cache.memory.read.as_ref().filter(|_| held.another_computer())?;
        Some(MemoryInfo { read_at: Some(Stamp(*at).to_string()), ..info.clone() })
    }

    pub(super) fn held_pressure(held: &Held) -> Option<PressureInfo> {
        let (info, at) = held.cache.memory.read.as_ref().filter(|_| held.another_computer())?;
        info.pressure.filter(|_| age(*at) < PRESSURE_FOR)
    }

    pub(super) fn memory_answered(&mut self, link: u64, result: Result<MemoryInfo, String>) {
        self.machine_answered::<MemoryInfo>(link, result);
        self.cover_reservations(link);
        self.auto_waiting(Instant::now());
        if self.panels.queued.area().is_some() {
            self.drive_free(Instant::now());
        }
    }

    fn cover_reservations(&mut self, link: u64) {
        let Some(held) = self.machines.by_link(link) else { return };
        let cached = &held.cache.memory;
        let reports = cached.read.as_ref().is_some_and(|(info, _)| info.reports());
        let (Some(asked), true) = (cached.read_asked, reports) else { return };
        let name = held.name.clone();
        self.machines.memory.reservations.covered(&name, asked);
    }

    fn memory_stale(held: &Held, older_than: Duration) -> bool {
        let cached = &held.cache.memory;
        !cached.asking && cached.read.as_ref().is_none_or(|(_, at)| age(*at) >= older_than)
    }

    pub(super) fn refresh_memory(&mut self, older_than: Duration) -> Vec<u64> {
        let stale: Vec<String> = self
            .machines_in_order()
            .filter(|held| held.status.state == State::Linked && Self::memory_stale(held, older_than))
            .map(|held| held.name.clone())
            .collect();
        stale.iter().filter_map(|name| self.ask_machine::<MemoryInfo>(name)).collect()
    }

    pub(super) fn refresh_one_memory(&mut self, name: &str, older_than: Duration) {
        let held = self.machines_in_order().find(|held| held.name.eq_ignore_ascii_case(name));
        let stale = held.filter(|held| held.status.state == State::Linked && Self::memory_stale(held, older_than));
        if let Some(name) = stale.map(|held| held.name.clone()) {
            self.ask_machine::<MemoryInfo>(&name);
        }
    }

    pub(super) fn memory_asking(&self) -> bool {
        self.machines_in_order().any(|held| held.cache.memory.asking)
    }

    pub(super) fn memory_asking_of(&self, name: &str) -> bool {
        self.machines_in_order().any(|held| held.name.eq_ignore_ascii_case(name) && held.cache.memory.asking)
    }

    fn candidate(&self, held: &Held, project: u64, now: Instant) -> Candidate {
        let left = match held.status.state {
            State::Linked if held.seen.is_none() => Some(Left::Connecting),
            State::Linked if self.project_there(held.link.id(), project).is_none() => Some(Left::NoProject),
            State::Linked => None,
            State::Connecting => Some(Left::Connecting),
            State::Unreachable | State::Older => Some(Left::Unreachable),
        };
        self.candidate_of(held, left, now)
    }

    pub(super) fn awaiting_snapshot(&self, name: &str) -> bool {
        let held = self.machines_in_order().find(|held| held.name.eq_ignore_ascii_case(name));
        held.is_some_and(|held| held.status.state == State::Linked && held.seen.is_none())
    }

    pub(super) fn named_candidate(&self, name: &str, now: Instant) -> Option<Candidate> {
        let held = self.machines_in_order().find(|held| held.name.eq_ignore_ascii_case(name))?;
        (held.status.state == State::Linked).then(|| self.candidate_of(held, None, now))
    }

    fn candidate_of(&self, held: &Held, left: Option<Left>, now: Instant) -> Candidate {
        let read = held.cache.memory.read.as_ref().filter(|_| held.another_computer());
        let taken = self.machine_taken(held, now);
        Candidate {
            name: Some(held.name.clone()),
            memory: read.and_then(|(info, _)| info.memory()),
            age: read.map(|(_, at)| age(*at)),
            left,
            taken,
            pressure: read.and_then(|(info, _)| info.pressure).unwrap_or_default(),
        }
    }

    fn machine_taken(&self, held: &Held, now: Instant) -> Taken {
        let cached = &held.cache.memory;
        let read = cached.read.as_ref().filter(|_| held.another_computer());
        let reading = read.map(|(info, _)| Reading { asked: cached.read_asked, reports: info.reports() });
        let reported = read.map(|(info, _)| info.taken()).unwrap_or_default();
        reported.plus(self.machines.memory.reservations.on(Some(&held.name), now, reading))
    }

    pub(super) fn memory_candidates(&self, project: u64, now: Instant) -> Vec<Candidate> {
        let mut candidates = vec![self.here_candidate(now)];
        candidates.extend(self.machines_in_order().map(|held| self.candidate(held, project, now)));
        candidates
    }

    pub(super) fn pick_machine(&self, project: u64, needs: u64, now: Instant) -> Picked {
        memory::pick(needs, &self.memory_candidates(project, now))
    }

    pub(super) fn reserve_agent(&mut self, target: Option<&str>, needs: u64, now: Instant) {
        self.machines.memory.reservations.reserve_agent(target, needs, now);
    }

    pub(super) fn reserve_run(&mut self, machine: &str, needs: u64, key: u64, now: Instant) {
        self.machines.memory.reservations.reserve_run(machine, needs, key, now);
    }
}
