use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};

use crate::os::pressure::{CpuSignal, KernelLevel, MemorySignal, Room};

const MIB: f64 = 1_048_576.0;

const MEMORY_SOME_HIGH: f64 = 10.0;
const MEMORY_FULL_CRITICAL: f64 = 10.0;
const CPU_SOME_HIGH: f64 = 50.0;
const CPU_SOME_CRITICAL: f64 = 90.0;
const BUSY_HIGH: f64 = 0.90;
const BUSY_CRITICAL: f64 = 0.95;
const WAITING_HIGH: f64 = 1.0;
const WAITING_CRITICAL: f64 = 2.0;
const AVAILABLE_HIGH: f64 = 0.10;
const AVAILABLE_CRITICAL: f64 = 0.05;
const COMMIT_HIGH: f64 = 0.90;
const COMMIT_CRITICAL: f64 = 0.95;
const MAC_SWAPINS_HIGH: f64 = 8.0 * MIB;
const MAC_SWAPINS_CRITICAL: f64 = 32.0 * MIB;
const MAC_DECOMPRESSIONS_HIGH: f64 = 256.0 * MIB;
const PAGING_HIGH: f64 = 8.0 * MIB;
const PAGING_AVAILABLE: f64 = 0.25;

pub(crate) const SAMPLE: Duration = Duration::from_secs(5);
const MEMORY_RISE: Duration = Duration::from_secs(20);
const CPU_RISE: Duration = Duration::from_secs(60);
const FALL: Duration = Duration::from_secs(60);
const GAP: Duration = Duration::from_secs(15);
const NAMED_CPU: f64 = 100.0;
const NAMED_MEMORY_SHARE: u64 = 10;

const HERE: &str = "on this computer";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Level {
    #[default]
    Unknown,
    Normal,
    High,
    Critical,
}

impl Level {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Normal => "normal",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    pub(crate) fn named(name: &str) -> Self {
        [Self::Normal, Self::High, Self::Critical]
            .into_iter()
            .find(|level| name.trim().eq_ignore_ascii_case(level.name()))
            .unwrap_or(Self::Unknown)
    }

    pub(crate) fn raised(self) -> bool {
        self >= Self::High
    }
}

impl<'de> Deserialize<'de> for Level {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Option::<String>::deserialize(deserializer)?.map_or(Self::Unknown, |name| Self::named(&name)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Resource {
    Memory,
    Cpu,
}

impl Resource {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Cpu => "cpu",
        }
    }

    pub(crate) fn short(self) -> &'static str {
        match self {
            Self::Memory => "mem",
            Self::Cpu => "cpu",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct PressureInfo {
    pub(crate) memory: Level,
    pub(crate) cpu: Level,
}

impl PressureInfo {
    pub(crate) fn note(self) -> Option<String> {
        let raised: Vec<String> = [(Resource::Memory, self.memory), (Resource::Cpu, self.cpu)]
            .into_iter()
            .filter(|(_, level)| level.raised())
            .map(|(resource, level)| label(resource, level))
            .collect();
        (!raised.is_empty()).then(|| raised.join(" · "))
    }
}

pub(crate) fn classify_memory(signal: &MemorySignal) -> Level {
    match *signal {
        MemorySignal::Stall { some10, full10 } => memory_stall(some10, full10),
        MemorySignal::Kernel { level, swapins, decompressions } => kernel(level, swapins, decompressions),
        MemorySignal::Room(room) => room_level(&room),
    }
}

pub(crate) fn classify_cpu(signal: &CpuSignal) -> Level {
    match *signal {
        CpuSignal::Stall { some10 } => at_least(some10, CPU_SOME_HIGH, CPU_SOME_CRITICAL),
        CpuSignal::Queue { busy, waiting } => cpu_queue(busy, waiting),
    }
}

fn at_least(value: f64, high: f64, critical: f64) -> Level {
    if value >= critical {
        Level::Critical
    } else if value >= high {
        Level::High
    } else {
        Level::Normal
    }
}

fn memory_stall(some10: f64, full10: f64) -> Level {
    if full10 >= MEMORY_FULL_CRITICAL { Level::Critical } else { at_least(some10, MEMORY_SOME_HIGH, f64::INFINITY) }
}

fn kernel(level: KernelLevel, swapins: f64, decompressions: f64) -> Level {
    let warned = level >= KernelLevel::Warning;
    if level == KernelLevel::Critical || (warned && swapins >= MAC_SWAPINS_CRITICAL) {
        Level::Critical
    } else if warned && (swapins >= MAC_SWAPINS_HIGH || decompressions >= MAC_DECOMPRESSIONS_HIGH) {
        Level::High
    } else {
        Level::Normal
    }
}

#[expect(clippy::cast_precision_loss, reason = "a share of memory needs no exact bytes")]
fn share(part: u64, whole: u64) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 / whole as f64 }
}

fn room_level(room: &Room) -> Level {
    let available = share(room.available, room.total);
    let commit = room.commit.map_or(0.0, |(used, limit)| share(used, limit));
    let paging = room.paging.unwrap_or(0.0);
    if room.low || commit >= COMMIT_CRITICAL || available < AVAILABLE_CRITICAL {
        Level::Critical
    } else if available < AVAILABLE_HIGH
        || commit >= COMMIT_HIGH
        || (available < PAGING_AVAILABLE && paging >= PAGING_HIGH)
    {
        Level::High
    } else {
        Level::Normal
    }
}

fn cpu_queue(busy: f64, waiting: f64) -> Level {
    if busy >= BUSY_CRITICAL && waiting >= WAITING_CRITICAL {
        Level::Critical
    } else if busy >= BUSY_HIGH && waiting >= WAITING_HIGH {
        Level::High
    } else {
        Level::Normal
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Gauge {
    rise: Duration,
    shown: Level,
    history: VecDeque<(Instant, Level)>,
}

impl Gauge {
    fn rising_after(rise: Duration) -> Self {
        Self { rise, shown: Level::Unknown, history: VecDeque::new() }
    }

    pub(crate) fn memory() -> Self {
        Self::rising_after(MEMORY_RISE)
    }

    pub(crate) fn cpu() -> Self {
        Self::rising_after(CPU_RISE)
    }

    pub(crate) fn shown(&self) -> Level {
        self.shown
    }

    pub(crate) fn set(&mut self, level: Level) -> Option<Level> {
        self.history.clear();
        self.show(level)
    }

    pub(crate) fn step(&mut self, raw: Level, now: Instant) -> Option<Level> {
        if raw == Level::Unknown {
            return self.set(Level::Unknown);
        }
        let gap = self.history.back().is_some_and(|(at, _)| now.saturating_duration_since(*at) > GAP);
        if gap {
            self.history.clear();
        }
        self.history.push_back((now, raw));
        let kept = self.rise.max(FALL);
        while self.history.get(1).is_some_and(|(at, _)| now.saturating_duration_since(*at) >= kept) {
            self.history.pop_front();
        }
        let up = self.lasting(now).filter(|level| level.raised()).unwrap_or(Level::Normal);
        let before = if gap { Level::Unknown } else { self.shown };
        let next = match (before, self.highest_since(now)) {
            (Level::Unknown, _) => up,
            (shown, Some(highest)) => up.max(shown.min(highest)),
            (shown, None) => up.max(shown),
        };
        self.show(next)
    }

    fn show(&mut self, level: Level) -> Option<Level> {
        (self.shown != level).then(|| {
            self.shown = level;
            level
        })
    }

    fn since(&self, now: Instant, span: Duration) -> Option<usize> {
        let from = now.checked_sub(span)?;
        self.history.iter().rposition(|(at, _)| *at <= from)
    }

    fn lasting(&self, now: Instant) -> Option<Level> {
        let first = self.since(now, self.rise)?;
        self.history.iter().skip(first).map(|(_, level)| *level).min()
    }

    fn highest_since(&self, now: Instant) -> Option<Level> {
        self.since(now, FALL)?;
        let from = now.checked_sub(FALL)?;
        self.history.iter().filter(|(at, _)| *at >= from).map(|(_, level)| *level).max()
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Episode {
    pending: bool,
    delivered: bool,
    number: u64,
}

impl Episode {
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn tell(&mut self, shown: Level) -> bool {
        match shown {
            Level::Critical if !self.pending && !self.delivered => {
                self.pending = true;
                self.number = self.number.wrapping_add(1);
                true
            }
            Level::Normal | Level::Unknown => {
                self.pending = false;
                self.delivered = false;
                false
            }
            _ => false,
        }
    }

    pub(crate) fn deliver(&mut self) {
        self.pending = false;
        self.delivered = true;
    }

    pub(crate) fn supersede(&mut self) -> bool {
        std::mem::take(&mut self.pending)
    }
}

pub(crate) fn names_cpu(cpu: f64) -> bool {
    cpu >= NAMED_CPU
}

pub(crate) fn names_memory(memory: u64, total: u64) -> bool {
    total > 0 && memory.saturating_mul(100) >= total.saturating_mul(NAMED_MEMORY_SHARE)
}

pub(crate) fn told(from: Level, to: Level) -> bool {
    from != to && (from.raised() || to.raised())
}

pub(crate) fn sentence(resource: Resource, from: Level, to: Level) -> String {
    let what = resource.name();
    match to {
        Level::Unknown => format!("{what} can no longer be read {HERE}"),
        Level::Normal => format!("{what} is back to normal {HERE}"),
        Level::High if from == Level::Critical => format!("{what} is down to high {HERE}"),
        level => format!("{what} is {} {HERE}", level.name()),
    }
}

pub(crate) fn label(resource: Resource, level: Level) -> String {
    format!("{} {}", resource.name(), level.name())
}

pub(crate) fn short_label(resource: Resource, level: Level) -> String {
    format!("{} {}", resource.short(), level.name())
}

pub(crate) fn worst(info: PressureInfo) -> Option<(Resource, Level)> {
    if info.memory.raised() && info.memory >= info.cpu {
        Some((Resource::Memory, info.memory))
    } else {
        info.cpu.raised().then_some((Resource::Cpu, info.cpu))
    }
}

#[cfg(test)]
mod tests;
