use std::time::{Duration, Instant};

use self::learned::{Figures, Key, Source};
use crate::host::memory::shown;
use crate::pressure::{Level, Resource};
use crate::text::ordinal;

pub(crate) mod learned;
pub(crate) mod measure;
mod pass;

pub(crate) const DEFAULT_MEMORY: &str = "3GB";
pub(crate) const SETTLE_LIMIT: Duration = Duration::from_secs(60);
pub(crate) const SETTLE_FOR: Duration = Duration::from_secs(10);
pub(crate) const SETTLE_PERCENT: u64 = 5;
pub(crate) const SETTLE_FLOOR: u64 = 64 * 1024 * 1024;
pub(crate) const SAMPLE: Duration = Duration::from_secs(2);
pub(crate) const SAMPLE_SETTLED: Duration = Duration::from_secs(10);
pub(crate) const SAMPLE_QUICK: Duration = Duration::from_millis(500);
pub(crate) const QUICK_FOR: Duration = Duration::from_secs(4);
pub(crate) const REMIND: Duration = Duration::from_secs(30);
pub(crate) const NICE: i32 = 10;
pub(crate) const ENV: &str = "CORNERCASE_HEAVY";
pub(crate) const WAITING_FOR_ROOM: &str = "waiting for room";

const HERE: &str = "on this computer";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) client: u64,
    pub(crate) pid: i32,
    pub(crate) command: Vec<String>,
    pub(crate) needs: u64,
    pub(crate) pane: Option<u64>,
    pub(crate) folder: Option<String>,
    pub(crate) source: Source,
    pub(crate) takes: Option<Duration>,
    pub(crate) own: bool,
    pub(crate) key: Key,
    pub(crate) origin: Option<Key>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) available: Option<u64>,
    pub(crate) memory: Level,
    pub(crate) cpu: Level,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    Room { needs: u64, free: u64 },
    Pressure(Resource, Level),
    Settling { since: Duration },
    Behind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missing {
    NoTurn,
    Running,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    order: u64,
    at: Instant,
    used: u64,
    peak: u64,
    mark: u64,
    rose: Instant,
    unread: bool,
}

impl Run {
    fn new(order: u64, now: Instant) -> Self {
        Self { order, at: now, used: 0, peak: 0, mark: 0, rose: now, unread: false }
    }

    fn measured(&mut self, used: Option<u64>, now: Instant) {
        let Some(used) = used else {
            self.unread = true;
            self.used = 0;
            return;
        };
        self.unread = false;
        self.used = used;
        self.peak = self.peak.max(used);
        let step = (self.mark.saturating_mul(SETTLE_PERCENT) / 100).max(SETTLE_FLOOR);
        if used > self.mark.saturating_add(step) {
            self.mark = used;
            self.rose = now;
        }
    }

    fn settled(&self, now: Instant) -> bool {
        self.unread || now.saturating_duration_since(self.rose) >= SETTLE_FOR || self.past_limit(now)
    }

    fn past_limit(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) >= SETTLE_LIMIT
    }

    fn taken(&self, needs: u64) -> u64 {
        needs.max(self.peak).saturating_sub(self.used)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Turn {
    id: u64,
    asked: Asked,
    arrived: Instant,
    run: Option<Run>,
    held: pass::Held,
}

impl Turn {
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn asked(&self) -> &Asked {
        &self.asked
    }

    pub(crate) fn arrived(&self) -> Instant {
        self.arrived
    }

    pub(crate) fn started(&self) -> Option<Instant> {
        self.run.map(|run| run.at)
    }

    pub(crate) fn used(&self) -> Option<u64> {
        self.run.map(|run| run.used)
    }

    pub(crate) fn running(&self) -> bool {
        self.run.is_some()
    }

    pub(crate) fn ran(&self, now: Instant) -> Option<(u64, Duration)> {
        self.run.map(|run| (run.peak, now.saturating_duration_since(run.at)))
    }
}

#[derive(Debug, Default)]
pub(crate) struct Turns {
    line: Vec<Turn>,
    next: u64,
    starts: u64,
}

impl Turns {
    pub(crate) fn ask(&mut self, asked: Asked, now: Instant) -> u64 {
        self.next += 1;
        self.line.push(Turn { id: self.next, asked, arrived: now, run: None, held: pass::Held::default() });
        self.next
    }

    pub(crate) fn leave(&mut self, client: u64) -> Option<u64> {
        let at = self.line.iter().position(|turn| turn.asked.client == client)?;
        Some(self.line.remove(at).id)
    }

    pub(crate) fn start_now(&mut self, turn: u64, now: Instant) -> Result<(), Missing> {
        let order = self.starts + 1;
        let found = self.line.iter_mut().find(|found| found.id == turn).ok_or(Missing::NoTurn)?;
        if found.run.is_some() {
            return Err(Missing::Running);
        }
        found.run = Some(Run::new(order, now));
        self.starts = order;
        Ok(())
    }

    pub(crate) fn refigured(&mut self, turn: u64, figures: Figures, origin: Option<Key>) {
        let Some(found) = self.line.iter_mut().find(|found| found.id == turn && !found.running()) else { return };
        let asked = &mut found.asked;
        (asked.needs, asked.source, asked.takes, asked.own, asked.origin) =
            (figures.needs, figures.source, figures.takes, figures.own, origin);
    }

    pub(crate) fn measured(&mut self, turn: u64, used: Option<u64>, now: Instant) {
        if let Some(run) = self.line.iter_mut().find(|found| found.id == turn).and_then(|found| found.run.as_mut()) {
            run.measured(used, now);
        }
    }

    pub(crate) fn decide(&mut self, reading: &Reading, now: Instant) -> Vec<u64> {
        let mut started = Vec::new();
        while let Some(next) = self.next_start(reading, now) {
            if self.start_now(next, now).is_err() {
                break;
            }
            started.push(next);
        }
        started
    }

    fn next_start(&mut self, reading: &Reading, now: Instant) -> Option<u64> {
        let head = self.waiting().next()?.id;
        let Some(why) = self.blocker(reading, now) else { return Some(head) };
        self.count_late(why, now);
        let passer = self.passer(why, reading, now)?;
        self.passed(passer);
        Some(passer)
    }

    pub(crate) fn why(&self, turn: u64, reading: &Reading, now: Instant) -> Option<(usize, Why)> {
        let index = self.waiting().position(|found| found.id == turn)?;
        let why = if index == 0 { self.blocker(reading, now).unwrap_or(Why::Behind) } else { Why::Behind };
        Some((index + 1, why))
    }

    pub(crate) fn sample_every(&self, now: Instant) -> Option<Duration> {
        let newest = self.newest()?;
        if now.saturating_duration_since(newest.at) < QUICK_FOR {
            return Some(SAMPLE_QUICK);
        }
        let busy = self.waiting().next().is_some() || !newest.settled(now);
        Some(if busy { SAMPLE } else { SAMPLE_SETTLED })
    }

    pub(crate) fn get(&self, turn: u64) -> Option<&Turn> {
        self.line.iter().find(|found| found.id == turn)
    }

    pub(crate) fn of_client(&self, client: u64) -> Option<&Turn> {
        self.line.iter().find(|found| found.asked.client == client)
    }

    pub(crate) fn of_pane(&self, pane: u64) -> Option<&Turn> {
        let mut own = self.line.iter().filter(|found| found.asked.pane == Some(pane));
        let first = own.next()?;
        if first.running() {
            return Some(first);
        }
        own.find(|found| found.running()).or(Some(first))
    }

    pub(crate) fn running(&self) -> impl Iterator<Item = &Turn> {
        let mut running: Vec<&Turn> = self.line.iter().filter(|turn| turn.running()).collect();
        running.sort_by_key(|turn| turn.run.map(|run| run.order));
        running.into_iter()
    }

    pub(crate) fn waiting(&self) -> impl Iterator<Item = &Turn> {
        self.line.iter().filter(|turn| !turn.running())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.line.is_empty()
    }

    fn newest(&self) -> Option<Run> {
        self.line.iter().filter_map(|turn| turn.run).max_by_key(|run| run.order)
    }

    fn newest_unmeasured(&self) -> Option<Run> {
        let unmeasured =
            self.line.iter().filter(|turn| turn.asked.source != Source::Measured && !turn.held.went_ahead());
        unmeasured.filter_map(|turn| turn.run).max_by_key(|run| run.order)
    }

    fn blocker(&self, reading: &Reading, now: Instant) -> Option<Why> {
        self.newest()?;
        let head = self.waiting().next()?;
        if let Some(why) = pressed(reading, pass::short(&head.asked)) {
            return Some(why);
        }
        let available = reading.available?;
        if let Some(newest) = self.newest_unmeasured().filter(|newest| !newest.settled(now)) {
            return Some(Why::Settling { since: now.saturating_duration_since(newest.at) });
        }
        let needs = head.asked.needs;
        let free = self.free(available);
        (needs > free).then_some(Why::Room { needs, free })
    }

    fn free(&self, available: u64) -> u64 {
        let taken = self.line.iter().filter_map(|turn| Some(turn.run?.taken(turn.asked.needs)));
        taken.fold(available, u64::saturating_sub)
    }
}

fn pressed(reading: &Reading, short: bool) -> Option<Why> {
    let lets_short = |resource: Resource, level: Level| short && resource == Resource::Cpu && level == Level::High;
    [(Resource::Memory, reading.memory), (Resource::Cpu, reading.cpu)]
        .into_iter()
        .find(|(resource, level)| level.raised() && !lets_short(*resource, *level))
        .map(|(resource, level)| Why::Pressure(resource, level))
}

impl Why {
    pub(crate) fn text(self, position: usize) -> String {
        let line = format!("{} in line", ordinal(position));
        match self {
            Self::Room { needs, free } => format!("{line}, needs {}, {} free", shown(needs), shown(free)),
            Self::Pressure(resource, level) => format!("{line}, {} is {} {HERE}", resource.name(), level.name()),
            Self::Settling { since } => {
                format!("{line}, the last command started {} ago and its memory is still growing", lasted(since))
            }
            Self::Behind => line,
        }
    }

    pub(crate) fn brief(self, position: usize) -> String {
        match self {
            Self::Room { free, .. } => format!("{} in line, {} free", ordinal(position), shown(free)),
            _ => self.text(position),
        }
    }

    pub(crate) fn about_room(self) -> bool {
        matches!(self, Self::Room { .. })
    }
}

pub(crate) fn about(takes: Duration) -> Duration {
    Duration::from_secs(u64::try_from(takes.as_millis().div_ceil(1000)).unwrap_or(u64::MAX).max(1))
}

pub(crate) fn lasted(took: Duration) -> String {
    let seconds = took.as_secs();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {}s", seconds % 60)
    } else {
        format!("{seconds}s")
    }
}

#[cfg(test)]
mod tests;
