use std::collections::VecDeque;
use std::time::{Duration, Instant};

const TARGET: Duration = Duration::from_millis(40);
const LATE: Duration = Duration::from_millis(250);
const STALE: Duration = Duration::from_secs(10);
const STALE_TRIPS: u32 = 20;
const SUSPECT: Duration = Duration::from_secs(2);
const LOST: Duration = Duration::from_secs(2);
const LONGEST: Duration = Duration::from_secs(30);
const TYPING: Duration = Duration::from_secs(1);
const WHILE_TYPING: Duration = Duration::from_secs(2);
const SOONEST: Duration = Duration::from_secs(8);
const SELDOM: Duration = Duration::from_secs(64);
const FIRST: usize = 16 * 1024;
const LEAST: usize = 2 * 1024;
const MOST: usize = 64 * 1024;
const GRAIN: usize = 1024;
const PARTS: usize = 8;
const GAP: usize = 4;
const LEAK: u64 = 8 * 1024;
const UNSURE: u64 = 256;
const STRIKES: u32 = 4;
const SOON: Duration = Duration::from_millis(16);

#[derive(Debug, Clone, Copy)]
struct Flight {
    since: Instant,
    sent: Instant,
    burst: usize,
    bytes: usize,
    load: usize,
    limited: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Base {
    trip: Option<Duration>,
    at: Option<Instant>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Speed {
    bytes: u64,
    micros: u64,
}

#[derive(Debug, Clone, Copy)]
struct Loose {
    bytes: usize,
    burst: usize,
    since: Option<Instant>,
    total: usize,
    at: Option<Instant>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Late {
    left: usize,
    came: usize,
}

#[derive(Debug, Clone, Copy)]
struct Checks {
    every: Duration,
    last: Instant,
    wanted: bool,
    typed: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marks {
    first: usize,
    every: usize,
}

impl Marks {
    pub(super) fn next(self, last: Option<&usize>) -> usize {
        last.map_or(self.first, |last| last + self.every)
    }
}

#[derive(Debug)]
pub(super) struct Pace {
    answers: bool,
    flights: VecDeque<Flight>,
    late: Option<Late>,
    loose: Loose,
    window: usize,
    base: Base,
    speed: Speed,
    checks: Checks,
    heard: Option<Instant>,
    took: Duration,
    strikes: u32,
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

fn whole(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(usize::MAX)
}

fn wide(bytes: usize) -> u64 {
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

impl Base {
    fn trip(&self) -> Duration {
        self.trip.unwrap_or_default()
    }

    fn older(&self, than: Duration, now: Instant) -> bool {
        self.at.is_none_or(|at| now.saturating_duration_since(at) >= than)
    }

    fn learn(&mut self, trip: Duration, alone: bool, now: Instant) {
        if alone || self.trip.is_some_and(|known| trip <= known) {
            *self = Self { trip: Some(trip), at: Some(now) };
        } else if self.trip.is_none() {
            self.trip = Some(trip);
        }
    }
}

impl Speed {
    fn learn(&mut self, bytes: usize, took: Duration) {
        self.bytes = self.bytes / 4 * 3 + wide(bytes);
        self.micros = self.micros / 4 * 3 + micros(took);
    }

    fn within(self, time: Duration) -> Option<u64> {
        let moved = u128::from(self.bytes) * u128::from(micros(time));
        moved.checked_div(self.micros.into()).map(|bytes| u64::try_from(bytes).unwrap_or(u64::MAX))
    }

    fn beaten_by(self, bytes: usize, took: Duration) -> bool {
        self.within(took).is_none_or(|known| known < wide(bytes))
    }

    fn leak(self) -> u64 {
        self.within(Duration::from_secs(1)).map_or(LEAK, |bytes| (bytes / 2).min(LEAK))
    }

    fn takes(self, bytes: usize) -> Duration {
        let micros = u128::from(self.micros) * u128::from(wide(bytes));
        let micros = micros.checked_div(self.bytes.into()).unwrap_or_default();
        Duration::from_micros(u64::try_from(micros).unwrap_or(u64::MAX))
    }
}

impl Loose {
    const NONE: Self = Self { bytes: 0, burst: 0, since: None, total: 0, at: None };

    fn add(self, bytes: usize, now: Instant, leak: u64) -> Self {
        let left = self.left(now, leak);
        let (burst, since) = if left > 0 { (self.burst, self.since) } else { (0, Some(now)) };
        Self { bytes: left + bytes, burst: burst + bytes, since, total: self.total + bytes, at: Some(now) }
    }

    fn left(&self, now: Instant, leak: u64) -> usize {
        let since = self.at.map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        let gone = u128::from(leak) * since.as_millis() / 1000;
        self.bytes.saturating_sub(usize::try_from(gone).unwrap_or(usize::MAX))
    }

    fn down_to(&self, bytes: usize, now: Instant, leak: u64) -> Duration {
        let over = wide(self.left(now, leak).saturating_sub(bytes));
        Duration::from_millis(over * 1000 / leak.max(1)).max(SOON)
    }
}

impl Checks {
    fn new(now: Instant) -> Self {
        Self { every: SOONEST, last: now, wanted: false, typed: None }
    }

    fn due(&self, now: Instant) -> bool {
        let typing = self.typed.is_some_and(|at| now.saturating_duration_since(at) < TYPING);
        now.saturating_duration_since(self.last) >= if typing { WHILE_TYPING } else { self.every }
    }
}

impl Pace {
    pub(super) fn new(answers: bool, trip: Option<Duration>) -> Self {
        let (now, trip) = (Instant::now(), trip.map(|trip| trip.min(LONGEST)));
        Self {
            answers,
            flights: VecDeque::new(),
            late: None,
            loose: Loose::NONE,
            window: FIRST,
            base: Base { trip, at: trip.map(|_| now) },
            speed: Speed::default(),
            checks: Checks::new(now),
            heard: None,
            took: Duration::ZERO,
            strikes: 0,
        }
    }

    pub(super) fn sent(&mut self, bytes: usize, asked: &[usize], now: Instant) -> bool {
        if !self.answers {
            return false;
        }
        if self.lost(now) {
            self.strike();
        }
        let mut start = 0;
        for &end in asked {
            self.add(end - start, now);
            self.launch(now);
            start = end;
        }
        self.add(bytes - start, now);
        let asks = self.loose.bytes >= self.due() || (self.loose.total >= GRAIN && self.checks.due(now));
        if asks {
            self.launch(now);
        }
        asks
    }

    pub(super) fn marks(&self, now: Instant) -> Option<Marks> {
        let every = self.window / PARTS;
        let first = self.due().saturating_sub(self.loose.left(now, self.leak())).max(LEAST / PARTS);
        let settling = self.late.is_some() || self.lost(now);
        (self.answers && !settling).then_some(Marks { first, every })
    }

    pub(super) fn check(&mut self, now: Instant) -> bool {
        let checks = self.checks.wanted && (self.loose.bytes > 0 || self.oldest().is_none());
        if checks {
            let load = self.load(now);
            self.checks.wanted = load > 0;
            self.loose = Loose::NONE;
            self.flights.push_back(Flight { since: now, sent: now, burst: 0, bytes: 0, load, limited: false });
        }
        checks
    }

    pub(super) fn shown(&mut self, now: Instant) {
        (self.answers, self.strikes) = (true, 0);
        let Some(flight) = self.flights.pop_front() else { return };
        self.took = now.saturating_duration_since(flight.sent);
        if let Some(late) = self.late.as_mut().filter(|late| late.left > 0) {
            late.left -= 1;
            late.came += 1;
            self.heard = Some(now);
            return;
        }
        self.late = None;
        self.base.learn(self.took, flight.load == 0, now);
        let ready = flight.since + self.base.trip();
        let began = self.heard.replace(now).map_or(ready, |heard| heard.max(ready));
        if flight.bytes > 0 {
            let queued = self.took.saturating_sub(self.base.trip());
            let took = now.saturating_duration_since(began);
            if flight.limited || queued > TARGET || self.speed.beaten_by(flight.burst, took) {
                self.speed.learn(flight.burst, took);
            }
            self.adapt(&flight, queued, now);
        }
    }

    pub(super) fn used(&mut self, now: Instant) {
        self.checks.typed = Some(now);
        self.answers &= self.strikes < STRIKES;
    }

    pub(super) fn room(&self, now: Instant) -> usize {
        if !self.answers {
            return usize::MAX;
        }
        if self.lost(now) {
            return LEAST;
        }
        let waited = |oldest: &Flight| now.saturating_duration_since(oldest.sent);
        let late = |oldest: &Flight| self.late.is_some() || waited(oldest) > self.expected(oldest) + LATE;
        if self.checks.wanted || self.oldest().is_some_and(late) {
            return 0;
        }
        let left = self.window.saturating_sub(self.load(now));
        if left < self.window / GAP { 0 } else { left }
    }

    pub(super) fn wake(&self, now: Instant) -> Duration {
        self.oldest().map_or_else(
            || self.loose.down_to(self.window - self.window / GAP, now, self.leak()),
            |oldest| (self.quiet_since(oldest) + self.patience(oldest)).saturating_duration_since(now),
        )
    }

    fn leak(&self) -> u64 {
        if self.strikes > 0 { UNSURE } else { self.speed.leak() }
    }

    fn due(&self) -> usize {
        if self.oldest().is_none() { self.window / 2 } else { self.window / PARTS }
    }

    fn adapt(&mut self, flight: &Flight, queued: Duration, now: Instant) {
        if flight.load < GRAIN || queued <= TARGET {
            self.checks.every = (self.checks.every * 2).min(SELDOM);
            if flight.limited {
                self.window = (self.window + flight.bytes).min(MOST);
            }
            return;
        }
        self.checks.every = SOONEST;
        self.checks.wanted = self.base.older(self.stale(), now);
        let fits = self.speed.within(self.base.trip() + TARGET).map_or(MOST, whole);
        self.window = fits.clamp(LEAST, MOST);
    }

    fn add(&mut self, bytes: usize, now: Instant) {
        self.loose = self.loose.add(bytes, now, self.leak());
    }

    fn launch(&mut self, now: Instant) {
        let limited = self.load(now) >= self.window - self.window / GAP;
        let Loose { bytes, burst, since, .. } = std::mem::replace(&mut self.loose, Loose::NONE);
        let load = self.load(now) + bytes;
        self.flights.push_back(Flight { since: since.unwrap_or(now), sent: now, burst, bytes, load, limited });
        self.late = self.late.map(|late| Late { came: 0, ..late });
        self.checks.last = now;
    }

    fn strike(&mut self) {
        if self.late.is_some_and(|late| late.came == 1) {
            self.flights.clear();
        }
        self.late = Some(Late { left: self.flights.len(), came: 0 });
        self.loose = Loose::NONE;
        self.window = LEAST;
        self.base.at = None;
        self.checks.wanted = false;
        self.strikes += 1;
    }

    fn load(&self, now: Instant) -> usize {
        self.live().map(|flight| flight.bytes).sum::<usize>() + self.loose.left(now, self.leak())
    }

    fn live(&self) -> impl Iterator<Item = &Flight> {
        self.flights.iter().skip(self.late.map_or(0, |late| late.left))
    }

    fn oldest(&self) -> Option<&Flight> {
        self.live().next()
    }

    fn stale(&self) -> Duration {
        if self.window == LEAST { SUSPECT } else { STALE.max(self.base.trip() * STALE_TRIPS) }
    }

    fn expected(&self, flight: &Flight) -> Duration {
        self.base.trip() + self.speed.takes(flight.load)
    }

    fn patience(&self, flight: &Flight) -> Duration {
        (LOST * (1 << self.strikes.min(4))).max(self.took * 2).min(LONGEST).max(self.expected(flight) * 4)
    }

    fn lost(&self, now: Instant) -> bool {
        let quiet = |oldest: &Flight| now.saturating_duration_since(self.quiet_since(oldest));
        self.oldest().is_some_and(|oldest| quiet(oldest) >= self.patience(oldest))
    }

    fn quiet_since(&self, oldest: &Flight) -> Instant {
        self.heard.map_or(oldest.sent, |heard| heard.max(oldest.sent))
    }
}

#[cfg(test)]
mod tests;
