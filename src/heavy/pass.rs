use std::time::{Duration, Instant};

use super::{Asked, Reading, Turn, Turns, Why};
use crate::pressure::{Level, Resource};

pub(crate) const SHORT: Duration = Duration::from_secs(10);
pub(crate) const PASS_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Held {
    passed: Vec<u64>,
    late: Duration,
    seen: Option<Instant>,
    ahead: bool,
}

impl Held {
    pub(super) fn went_ahead(&self) -> bool {
        self.ahead
    }
}

#[derive(Debug, Clone, Copy)]
struct View {
    why: Why,
    free: Option<u64>,
    now: Instant,
}

pub(super) fn short(asked: &Asked) -> bool {
    asked.own && asked.takes.is_some_and(|takes| takes <= SHORT)
}

impl Turn {
    fn holds(&self) -> u64 {
        self.run.map_or(0, |run| self.asked.needs.max(run.peak))
    }
}

impl Turns {
    fn ends(turn: &Turn, now: Instant) -> Option<Instant> {
        let run = turn.run?;
        let takes = turn.asked.takes.filter(|_| turn.asked.own)?;
        Some(run.at + takes).filter(|end| *end > now)
    }

    fn head_start(&self, needs: u64, free: u64, now: Instant) -> Option<(Instant, u64)> {
        let mut ends: Vec<(Option<Instant>, u64)> =
            self.running().map(|turn| (Self::ends(turn, now), turn.holds())).collect();
        ends.sort_by_key(|(end, _)| (end.is_none(), *end));
        let (mut at, mut free) = (now, free);
        for (end, holds) in ends {
            at = end?;
            free = free.saturating_add(holds);
            if free >= needs {
                break;
            }
        }
        Some((at, free))
    }

    fn may_pass(&self, turn: &Turn, head: &Turn, view: View) -> bool {
        let Some(takes) = turn.asked.takes.filter(|_| turn.asked.own) else { return false };
        let lets = match view.why {
            Why::Room { .. } => true,
            Why::Pressure(Resource::Cpu, Level::High) => takes <= SHORT,
            _ => false,
        };
        let fits = view.free.is_some_and(|free| turn.asked.needs <= free);
        lets && fits && head.held.late < PASS_LIMIT && self.leaves_the_head(turn, head, view, takes)
    }

    fn leaves_the_head(&self, turn: &Turn, head: &Turn, view: View, takes: Duration) -> bool {
        let Why::Room { needs, free } = view.why else { return takes <= SHORT };
        match self.head_start(needs, free, view.now) {
            Some((at, free_then)) => {
                view.now + takes <= at || free_then >= head.asked.needs.saturating_add(turn.asked.needs)
            }
            None => takes <= SHORT,
        }
    }

    pub(super) fn passer(&self, why: Why, reading: &Reading, now: Instant) -> Option<u64> {
        if self.newest_unmeasured().is_some_and(|newest| !newest.settled(now)) {
            return None;
        }
        let mut waiting = self.waiting();
        let head = waiting.next()?;
        let view = View { why, free: reading.available.map(|available| self.free(available)), now };
        waiting.find(|turn| self.may_pass(turn, head, view)).map(Turn::id)
    }

    pub(super) fn count_late(&mut self, why: Why, now: Instant) {
        let running: Vec<(u64, u64)> = self.running().map(|turn| (turn.id, turn.holds())).collect();
        let Some(first) = self.line.iter_mut().find(|turn| !turn.running()) else { return };
        let held = &mut first.held;
        held.passed.retain(|passer| running.iter().any(|(id, _)| id == passer));
        let freed: u64 = running.iter().filter(|(id, _)| held.passed.contains(id)).map(|(_, holds)| holds).sum();
        let by_them = !held.passed.is_empty()
            && match why {
                Why::Room { needs, free } => free.saturating_add(freed) >= needs,
                Why::Pressure(Resource::Cpu, _) => true,
                _ => false,
            };
        if by_them {
            held.late += now.saturating_duration_since(held.seen.unwrap_or(now));
            held.seen = Some(now);
        } else {
            held.seen = None;
        }
    }

    pub(super) fn passed(&mut self, passer: u64) {
        if let Some(head) = self.line.iter_mut().find(|turn| !turn.running()) {
            head.held.passed.push(passer);
        }
        if let Some(found) = self.line.iter_mut().find(|turn| turn.id == passer) {
            found.held.ahead = true;
        }
    }
}

#[cfg(test)]
mod tests;
