use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::text::hex;

pub(crate) const RUNS_ENOUGH: usize = 3;
pub(crate) const RUNS_KEPT: usize = 8;
pub(crate) const MARGIN_PERCENT: u64 = 20;
pub(crate) const FLOOR: u64 = 256 * 1024 * 1024;
pub(crate) const COMMANDS_KEPT: usize = 512;
pub(crate) const FORGET_AFTER: Duration = Duration::from_hours(90 * 24);
const DIGEST: usize = 8;
const VERSION: u32 = 1;
const SEED: &[u8] = b"cornercase heavy 1\0";
const SIMILAR: &str = "similar command";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Key {
    project: String,
    words: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Past {
    at: i64,
    peak: u64,
    took: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    #[serde(flatten)]
    key: Key,
    runs: Vec<Past>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Learned {
    version: u32,
    commands: Vec<Known>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Ok,
    Failed,
    Cut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) peak: u64,
    pub(crate) took: Duration,
    pub(crate) end: End,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Source {
    #[default]
    Default,
    Given,
    Measured,
    Similar,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Figures {
    pub(crate) needs: u64,
    pub(crate) source: Source,
    pub(crate) takes: Option<Duration>,
    pub(crate) own: bool,
}

type Estimate = (u64, Duration);

impl Key {
    pub(crate) fn of(project: &[u8], within: &[u8], command: &[String]) -> Self {
        let mut link = Sha256::new()
            .chain_update(SEED)
            .chain_update(project)
            .chain_update(b"\0")
            .chain_update(within)
            .finalize()
            .to_vec();
        let project = hex(&link[..DIGEST]);
        let words = command
            .iter()
            .map(|word| {
                link = Sha256::new().chain_update(&link).chain_update(word.as_bytes()).finalize().to_vec();
                hex(&link[..DIGEST])
            })
            .collect();
        Self { project, words }
    }

    pub(crate) fn shared(&self, other: &Self) -> usize {
        if self.project != other.project {
            return 0;
        }
        self.words.iter().zip(&other.words).take_while(|(one, two)| one == two).count()
    }
}

impl End {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Cut => "cut",
        }
    }
}

impl Source {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Given => "given",
            Self::Measured => "measured",
            Self::Similar => "similar",
        }
    }

    pub(crate) fn learned(self) -> bool {
        matches!(self, Self::Measured | Self::Similar)
    }
}

pub(crate) fn label(source: &str) -> &str {
    if source == Source::Similar.name() { SIMILAR } else { source }
}

fn estimate(runs: &[Past]) -> Option<Estimate> {
    if runs.len() < RUNS_ENOUGH {
        return None;
    }
    let peak = runs.iter().map(|run| run.peak).max()?;
    let took = runs.iter().map(|run| run.took).max()?;
    Some((with_margin(peak).max(FLOOR), Duration::from_millis(with_margin(took))))
}

fn with_margin(value: u64) -> u64 {
    value.saturating_add(value.saturating_mul(MARGIN_PERCENT) / 100)
}

impl Default for Learned {
    fn default() -> Self {
        Self { version: VERSION, commands: Vec::new() }
    }
}

impl Learned {
    pub(crate) fn figures(&self, key: &Key, given: Option<u64>, default: u64) -> Figures {
        let own = self.own(key);
        let lent = || self.similar(key).map(|(_, estimate)| estimate);
        match (given, own) {
            (Some(needs), _) => {
                let takes = own.or_else(lent).map(|(_, takes)| takes);
                Figures { needs, source: Source::Given, takes, own: own.is_some() }
            }
            (None, Some((needs, takes))) => Figures { needs, source: Source::Measured, takes: Some(takes), own: true },
            (None, None) => lent().map_or(Figures { needs: default, ..Figures::default() }, |(needs, takes)| Figures {
                needs,
                source: Source::Similar,
                takes: Some(takes),
                own: false,
            }),
        }
    }

    pub(crate) fn knows(&self, key: &Key) -> bool {
        self.own(key).is_some()
    }

    pub(crate) fn origin(&self, key: &Key) -> Option<Key> {
        if self.own(key).is_some() {
            return Some(key.clone());
        }
        self.similar(key).map(|(found, _)| found.clone())
    }

    fn own(&self, key: &Key) -> Option<Estimate> {
        self.commands.iter().find(|known| known.key == *key).and_then(|known| estimate(&known.runs))
    }

    fn similar(&self, key: &Key) -> Option<(&Key, Estimate)> {
        self.commands
            .iter()
            .filter(|known| known.key != *key)
            .filter_map(|known| Some((known.key.shared(key), &known.key, estimate(&known.runs)?)))
            .filter(|(shared, ..)| *shared > 0)
            .max_by_key(|(shared, _, (needs, _))| (*shared, *needs))
            .map(|(_, found, estimate)| (found, estimate))
    }

    pub(crate) fn record(&mut self, key: &Key, ran: &Ran, at: i64) -> bool {
        if key.words.is_empty() || ran.peak == 0 {
            return false;
        }
        let took = u64::try_from(ran.took.as_millis()).unwrap_or(u64::MAX);
        let past = Past { at, peak: ran.peak, took };
        match ran.end {
            End::Ok => {
                self.add(key, past);
                true
            }
            End::Failed | End::Cut => self.raise(key, past),
        }
    }

    fn add(&mut self, key: &Key, past: Past) {
        let at = self.commands.iter().position(|known| known.key == *key);
        let mut known = at.map_or_else(|| Known { key: key.clone(), runs: Vec::new() }, |at| self.commands.remove(at));
        known.runs.push(past);
        let over = known.runs.len().saturating_sub(RUNS_KEPT);
        known.runs.drain(..over);
        self.commands.push(known);
    }

    fn raise(&mut self, key: &Key, past: Past) -> bool {
        let found = self.commands.iter_mut().find(|known| known.key == *key);
        let Some(newest) = found.and_then(|known| known.runs.last_mut()) else { return false };
        let raised = Past { peak: newest.peak.max(past.peak), took: newest.took.max(past.took), ..*newest };
        let changed = raised != *newest;
        *newest = raised;
        changed
    }

    pub(crate) fn forget(&mut self, only: Option<&Key>) -> usize {
        let before = self.commands.len();
        self.commands.retain(|known| only.is_some_and(|key| known.key != *key));
        before - self.commands.len()
    }

    pub(crate) fn prune(&mut self, now: i64) {
        let oldest = now.saturating_sub(i64::try_from(FORGET_AFTER.as_secs()).unwrap_or(i64::MAX));
        self.commands.retain(|known| known.runs.last().is_some_and(|run| run.at >= oldest));
        let over = self.commands.len().saturating_sub(COMMANDS_KEPT);
        self.commands.drain(..over);
    }
}

pub(crate) fn load(path: &Path) -> Learned {
    let read = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Learned>(&text).ok());
    read.filter(|learned| learned.version == VERSION).unwrap_or_default()
}

#[cfg(test)]
mod tests;
