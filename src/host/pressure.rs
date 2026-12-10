use std::time::Instant;

use crate::os::pressure::{Probe, Signals};
use crate::pressure::{Level, PressureInfo};

pub(crate) const OVERRIDE: &str = "CORNERCASE_PRESSURE";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Readings {
    Measured(Signals),
    Given(PressureInfo),
}

pub(crate) type Reader = fn(&mut Probe, Instant) -> Readings;

pub(crate) fn read(probe: &mut Probe, now: Instant) -> Readings {
    match std::env::var(OVERRIDE).ok().filter(|value| !value.trim().is_empty()) {
        Some(value) => Readings::Given(given(&value)),
        None => Readings::Measured(probe.read(now)),
    }
}

pub(crate) fn given(value: &str) -> PressureInfo {
    value.split(',').filter_map(|pair| pair.split_once('=')).fold(PressureInfo::default(), |info, (key, level)| {
        let level = Level::named(level);
        match key.trim().to_ascii_lowercase().as_str() {
            "memory" => PressureInfo { memory: level, ..info },
            "cpu" => PressureInfo { cpu: level, ..info },
            _ => info,
        }
    })
}

#[cfg(test)]
mod tests;
