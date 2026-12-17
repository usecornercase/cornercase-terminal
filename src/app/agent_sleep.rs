use std::time::Instant;

pub(in crate::app) use self::restore::Dormant;
use crate::agents::sleep::Others;
use crate::ports::{self, Places, Port};

mod ask;
mod band;
mod facts;
mod idle;
mod menu;
mod restore;
mod wake;

pub(in crate::app) const CANNOT_RESUME: &str = "its conversation cannot be resumed";

pub(in crate::app) type PortReader = fn(&Places, &[u64]) -> Result<Vec<Port>, String>;

#[derive(Debug)]
pub(in crate::app) struct Sleeps {
    pub(in crate::app) ports: PortReader,
    waking: Vec<u64>,
    not_resumed: Vec<u64>,
    idle_checking: bool,
    idle_asked: Option<Instant>,
    rested_at: Option<Instant>,
}

impl Default for Sleeps {
    fn default() -> Self {
        Self {
            ports: ports::checked,
            waking: Vec::new(),
            not_resumed: Vec::new(),
            idle_checking: false,
            idle_asked: None,
            rested_at: None,
        }
    }
}

impl Sleeps {
    pub(in crate::app) fn waking(&self, pane: u64) -> bool {
        self.waking.contains(&pane)
    }

    pub(in crate::app) fn not_resumed(&self) -> &[u64] {
        &self.not_resumed
    }

    pub(in crate::app) fn settle_not_resumed(&mut self, pane: u64) -> bool {
        let before = self.not_resumed.len();
        self.not_resumed.retain(|&other| other != pane);
        self.not_resumed.len() != before
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Origin {
    Window,
    Request(u64, bool),
    Idle,
}

#[derive(Debug)]
pub(in crate::app) struct Check {
    pub(in crate::app) panes: Vec<(u64, u32)>,
    pub(in crate::app) origin: Origin,
    pub(in crate::app) skipped: Vec<(u64, String)>,
}

#[derive(Debug)]
pub(crate) struct Checked {
    pub(in crate::app) check: Check,
    pub(in crate::app) scan: Option<Scan>,
}

#[derive(Debug, Default)]
pub(in crate::app) struct Scan {
    ports: Vec<Port>,
    others: Vec<(u64, Option<Others>)>,
}

impl Scan {
    fn others(&self, pane: u64) -> Option<Others> {
        self.others.iter().find(|(of, _)| *of == pane).map_or(Some(Others::Unread), |(_, others)| *others)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct Slept {
    pub(in crate::app) asleep: Vec<u64>,
    pub(in crate::app) freed: Option<u64>,
    pub(in crate::app) skipped: Vec<(u64, String)>,
}
