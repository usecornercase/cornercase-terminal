use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::HERE;
use crate::host::memory::shown;
use crate::os::memory::Memory;
use crate::pressure::{self, Level, PressureInfo, Resource};

pub(crate) const AUTO: &str = "auto";
pub(crate) const FRESH: Duration = Duration::from_mins(1);
pub(crate) const RESERVED_FOR: Duration = Duration::from_mins(5);
const RUN_KEPT: Duration = Duration::from_hours(1);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Taken {
    pub(crate) reserved: u64,
    pub(crate) growing: u64,
}

impl Taken {
    pub(crate) fn plus(self, bytes: u64) -> Self {
        Self { reserved: self.reserved.saturating_add(bytes), growing: self.growing.saturating_add(bytes) }
    }
}

pub(crate) fn room(memory: Memory, taken: Taken) -> u64 {
    memory.available.saturating_sub(taken.growing).min(memory.total.saturating_sub(taken.reserved))
}

pub(crate) fn taken_by(runs: impl IntoIterator<Item = (u64, Option<Duration>)>) -> Taken {
    runs.into_iter().fold(Taken::default(), |taken, (bytes, age)| {
        let reserved = Taken { reserved: taken.reserved.saturating_add(bytes), ..taken };
        match age {
            Some(age) if age >= RESERVED_FOR => reserved,
            _ => Taken { growing: reserved.growing.saturating_add(bytes), ..reserved },
        }
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MemoryInfo {
    pub(crate) total: u64,
    pub(crate) available: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) read_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reserved: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) growing: Option<u64>,
    #[serde(skip)]
    pub(crate) pressure: Option<PressureInfo>,
}

impl MemoryInfo {
    pub(crate) fn of(memory: Memory, read_at: Option<String>) -> Self {
        Self {
            total: memory.total,
            available: memory.available,
            read_at,
            reserved: None,
            growing: None,
            pressure: None,
        }
    }

    pub(crate) fn taken(&self) -> Taken {
        Taken { reserved: self.reserved.unwrap_or(0), growing: self.growing.unwrap_or(0) }
    }

    pub(crate) fn reports(&self) -> bool {
        self.reserved.is_some()
    }

    pub(crate) fn memory(&self) -> Option<Memory> {
        (self.total > 0).then_some(Memory { total: self.total, available: self.available.min(self.total) })
    }
}

pub(crate) fn is_auto(machine: &str) -> bool {
    machine.trim().eq_ignore_ascii_case(AUTO)
}

pub(crate) fn is_here(machine: &str) -> bool {
    machine.trim().eq_ignore_ascii_case(HERE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Short {
    pub(crate) needs: u64,
    pub(crate) free: u64,
    pub(crate) reserved: u64,
    pub(crate) total: u64,
}

impl Short {
    pub(crate) fn sentence(&self, label: &str) -> String {
        let runs = match self.reserved {
            0 => String::new(),
            reserved => format!(" ({} of its {} reserved by unfinished runs)", shown(reserved), shown(self.total)),
        };
        format!("{label} has {} free and the flow needs {}{runs}", shown(self.free), shown(self.needs))
    }

    pub(crate) fn here(&self, (reserved, runs): (u64, usize)) -> String {
        let by = match runs {
            0 => String::new(),
            1 => format!(" ({} reserved by 1 run)", shown(reserved)),
            runs => format!(" ({} reserved by {runs} runs)", shown(reserved)),
        };
        format!("needs {}, {} free here{by}", shown(self.needs), shown(self.free))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Left {
    Unreachable,
    Connecting,
    NoProject,
    Unknown,
    Stale,
    Critical(Resource),
}

impl Left {
    fn why(&self, name: &str, project: &str) -> String {
        match self {
            Self::Unreachable => format!("{name} unreachable"),
            Self::Connecting => format!("{name} connecting"),
            Self::NoProject => format!("{name} has no {project}"),
            Self::Unknown => format!("{name}'s memory unknown"),
            Self::Stale => format!("{name}'s memory not read lately"),
            Self::Critical(resource) => format!("{name} {}", pressure::label(*resource, Level::Critical)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) name: Option<String>,
    pub(crate) memory: Option<Memory>,
    pub(crate) age: Option<Duration>,
    pub(crate) left: Option<Left>,
    pub(crate) taken: Taken,
    pub(crate) pressure: PressureInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Fits,
    Short(String),
    Unchecked,
}

impl Candidate {
    pub(crate) fn here(memory: Option<Memory>, taken: Taken) -> Self {
        Self { name: None, memory, age: Some(Duration::ZERO), left: None, taken, pressure: PressureInfo::default() }
    }

    pub(crate) fn under(self, pressure: PressureInfo) -> Self {
        Self { pressure, ..self }
    }

    pub(crate) fn critical(&self) -> Option<Resource> {
        pressure::worst(self.pressure).filter(|(_, level)| *level == Level::Critical).map(|(resource, _)| resource)
    }

    pub(crate) fn warning(&self) -> Option<String> {
        let resource = self.critical()?;
        Some(format!("{}'s {} is critical; the flow starts there anyway", self.label(), resource.name()))
    }

    pub(crate) fn verdict(&self, needs: u64) -> Verdict {
        match self.short(needs) {
            Some(short) => {
                Verdict::Short(format!("{}; --ignore-memory starts it anyway", short.sentence(self.label())))
            }
            None if self.reason().is_none() => Verdict::Fits,
            None => Verdict::Unchecked,
        }
    }

    pub(crate) fn short(&self, needs: u64) -> Option<Short> {
        let memory = self.memory.filter(|_| self.reason().is_none())?;
        let free = room(memory, self.taken);
        let reserved = self.taken.reserved.min(memory.total);
        (free < needs).then_some(Short { needs, free, reserved, total: memory.total })
    }

    pub(crate) fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(HERE)
    }

    fn reason(&self) -> Option<Left> {
        if let Some(left) = &self.left {
            return Some(left.clone());
        }
        match (self.memory, self.age) {
            (None, _) => Some(Left::Unknown),
            (Some(_), Some(age)) if age < FRESH => None,
            (Some(_), _) => Some(Left::Stale),
        }
    }

    fn out(&self) -> Option<Left> {
        match (self.reason(), self.critical()) {
            (None | Some(Left::Unknown), Some(resource)) => Some(Left::Critical(resource)),
            (reason, _) => reason,
        }
    }

    fn free(&self) -> Option<u64> {
        self.memory.map(|memory| room(memory, self.taken))
    }
}

fn levels(pressure: PressureInfo) -> Vec<String> {
    let memory = pressure.memory.raised().then(|| pressure::label(Resource::Memory, pressure.memory));
    let cpu = (pressure.cpu != Level::Unknown).then(|| pressure::label(Resource::Cpu, pressure.cpu));
    memory.into_iter().chain(cpu).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Best {
    pub(crate) name: Option<String>,
    pub(crate) free: u64,
    pub(crate) pressure: PressureInfo,
}

impl Best {
    pub(crate) fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(HERE)
    }

    pub(crate) fn chose(&self, needs: u64) -> String {
        self.saying(&[format!("needs {}", shown(needs))])
    }

    fn saying(&self, more: &[String]) -> String {
        let mut parts = vec![format!("{} free", shown(self.free))];
        parts.extend_from_slice(more);
        parts.extend(levels(self.pressure));
        format!("auto → {} ({})", self.label(), parts.join(", "))
    }

    fn room_first(&self) -> (std::cmp::Reverse<u64>, bool) {
        (std::cmp::Reverse(self.free), self.name.is_some())
    }

    fn calm_first(&self) -> (bool, bool, std::cmp::Reverse<u64>, bool) {
        let (room, there) = self.room_first();
        (self.pressure.memory.raised(), self.pressure.cpu.raised(), room, there)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Picked {
    Fits(Best),
    Nowhere { needs: u64, best: Option<Best>, left: Vec<(String, Left)> },
}

impl Picked {
    pub(crate) fn why(&self, project: &str) -> String {
        match self {
            Self::Fits(best) => best.saying(&[]),
            Self::Nowhere { needs, best, left } => {
                let mut parts = vec![format!("needs {}", shown(*needs))];
                if let Some(best) = best {
                    parts.push(format!("best: {} {}", best.label(), shown(best.free)));
                }
                parts.extend(left.iter().map(|(name, left)| left.why(name, project)));
                parts.join(" · ")
            }
        }
    }

    pub(crate) fn refusal(&self, project: &str) -> String {
        match self {
            Self::Fits(_) => self.why(project),
            Self::Nowhere { needs, best: Some(best), left } => {
                let pressed = left.iter().filter(|(_, left)| matches!(left, Left::Critical(_)));
                let best = format!("best: {}, {}", best.label(), shown(best.free));
                let said = std::iter::once(format!("no machine has {} free ({best})", shown(*needs)));
                let said: Vec<String> = said.chain(pressed.map(|(name, left)| left.why(name, project))).collect();
                said.join(" · ")
            }
            Self::Nowhere { needs, best: None, .. } => {
                format!("no machine has {} free: {}", shown(*needs), self.why(project))
            }
        }
    }

    pub(crate) fn unread(&self) -> bool {
        match self {
            Self::Nowhere { best: None, left, .. } => {
                !left.is_empty() && left.iter().all(|(_, left)| *left == Left::Unknown)
            }
            _ => false,
        }
    }

    pub(crate) fn pressed(&self) -> Vec<(String, Resource)> {
        let Self::Nowhere { left, .. } = self else { return Vec::new() };
        let critical = |(name, left): &(String, Left)| match left {
            Left::Critical(resource) => Some((name.clone(), *resource)),
            _ => None,
        };
        left.iter().filter_map(critical).collect()
    }
}

pub(crate) fn pick(needs: u64, candidates: &[Candidate]) -> Picked {
    let mut open = Vec::new();
    let mut left = Vec::new();
    for candidate in candidates {
        match (candidate.out(), candidate.free()) {
            (Some(reason), _) => left.push((candidate.label().to_string(), reason)),
            (None, Some(free)) => open.push(Best { name: candidate.name.clone(), free, pressure: candidate.pressure }),
            (None, None) => {}
        }
    }
    let fits = open.iter().filter(|best| best.free >= needs).min_by_key(|best| best.calm_first());
    if let Some(best) = fits {
        return Picked::Fits(best.clone());
    }
    let best = open.into_iter().min_by_key(Best::room_first);
    Picked::Nowhere { needs, best, left }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Agent,
    Run { key: u64 },
}

#[derive(Debug)]
struct Held {
    target: Option<String>,
    bytes: u64,
    at: Instant,
    kind: Kind,
    answered: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Reading {
    pub(crate) asked: Option<Instant>,
    pub(crate) reports: bool,
}

impl Held {
    fn counts(&self, now: Instant, reading: Option<Reading>) -> bool {
        let recent = now.saturating_duration_since(self.at) < RESERVED_FOR;
        match (self.kind, reading) {
            (Kind::Run { .. }, Some(reading)) if reading.reports => !self.covered_by(reading.asked),
            _ => recent,
        }
    }

    fn covered_by(&self, asked: Option<Instant>) -> bool {
        matches!((self.answered, asked), (Some(answered), Some(asked)) if asked > answered)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Reservations {
    held: Vec<Held>,
}

impl Reservations {
    pub(crate) fn reserve_agent(&mut self, target: Option<&str>, bytes: u64, now: Instant) {
        self.push(target, bytes, now, Kind::Agent);
    }

    pub(crate) fn reserve_run(&mut self, machine: &str, bytes: u64, key: u64, now: Instant) {
        self.push(Some(machine), bytes, now, Kind::Run { key });
    }

    fn push(&mut self, target: Option<&str>, bytes: u64, now: Instant, kind: Kind) {
        self.drop_old(now);
        self.held.push(Held { target: target.map(str::to_ascii_lowercase), bytes, at: now, kind, answered: None });
    }

    pub(crate) fn answered(&mut self, key: u64, ok: bool, now: Instant) {
        if !ok {
            self.held.retain(|held| held.kind != Kind::Run { key });
            return;
        }
        for held in self.held.iter_mut().filter(|held| held.kind == (Kind::Run { key })) {
            held.answered = Some(now);
        }
    }

    pub(crate) fn covered(&mut self, machine: &str, asked: Instant) {
        let target = Some(machine.to_ascii_lowercase());
        self.held.retain(|held| held.target != target || !held.covered_by(Some(asked)));
    }

    pub(crate) fn on(&self, target: Option<&str>, now: Instant, reading: Option<Reading>) -> u64 {
        let target = target.map(str::to_ascii_lowercase);
        let live = |held: &&Held| held.target == target && held.counts(now, reading);
        self.held.iter().filter(live).fold(0, |sum, held| sum.saturating_add(held.bytes))
    }

    fn drop_old(&mut self, now: Instant) {
        let old = |held: &Held| {
            let age = now.saturating_duration_since(held.at);
            match held.kind {
                Kind::Agent => age >= RESERVED_FOR,
                Kind::Run { .. } => held.answered.is_some() && age >= RUN_KEPT,
            }
        };
        self.held.retain(|held| !old(held));
    }
}

#[cfg(test)]
mod tests;
