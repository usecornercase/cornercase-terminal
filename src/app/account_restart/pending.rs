use std::collections::BTreeMap;

use super::{Moving, TeamChange, Waiting};
use crate::agents::Known;
use crate::log;

#[derive(Default)]
pub(in crate::app) struct Restarts {
    waiting: BTreeMap<u64, Waiting>,
    moving: BTreeMap<u64, Moving>,
    moves: u64,
    teams: BTreeMap<u64, TeamChange>,
    notes: BTreeMap<u64, (String, Vec<u64>)>,
}

impl Restarts {
    pub(in crate::app) fn start_move(&mut self, pane: u64, notice: String, to: &str) -> u64 {
        let job = self.next_move();
        self.moving.insert(pane, Moving { notice, to: to.to_string(), job, requests: Vec::new() });
        job
    }

    pub(in crate::app) fn next_move(&mut self) -> u64 {
        self.moves += 1;
        self.moves
    }

    pub(in crate::app) fn moving_to(&self, pane: u64) -> Option<&str> {
        self.moving.get(&pane).map(|moving| moving.to.as_str())
    }

    pub(in crate::app) fn join_move(&mut self, pane: u64, request: Option<u64>) {
        if let Some(moving) = self.moving.get_mut(&pane) {
            moving.requests.extend(request);
        }
    }

    pub(in crate::app) fn moving_notice(&self, pane: u64) -> Option<&str> {
        let team = || self.moving_team(pane).map(|team| team.notice.as_str());
        self.moving.get(&pane).map(|moving| moving.notice.as_str()).or_else(team)
    }

    pub(in crate::app) fn moving_panes(&self) -> impl Iterator<Item = u64> + '_ {
        let teams = self.teams.values().filter(|team| team.moving.is_some()).flat_map(|team| team.panes.clone());
        self.moving.keys().copied().chain(teams)
    }

    fn moving_team(&self, pane: u64) -> Option<&TeamChange> {
        self.teams.values().find(|team| team.moving.is_some() && team.panes.contains(&pane))
    }

    pub(in crate::app) fn team(&self, run: u64) -> Option<&TeamChange> {
        self.teams.get(&run)
    }

    pub(in crate::app) fn team_mut(&mut self, run: u64) -> Option<&mut TeamChange> {
        self.teams.get_mut(&run)
    }

    pub(in crate::app) fn set_team(&mut self, run: u64, change: TeamChange) {
        self.teams.insert(run, change);
    }

    pub(in crate::app) fn take_team(&mut self, run: u64) -> Option<TeamChange> {
        self.teams.remove(&run)
    }

    pub(in crate::app) fn hold_note(&mut self, run: u64, text: String, after: Vec<u64>) {
        let (held, waits) = self.notes.entry(run).or_default();
        *held = if held.is_empty() { text } else { format!("{held}\n\n{text}") };
        waits.extend(after);
        waits.sort_unstable();
        waits.dedup();
    }

    pub(in crate::app) fn notes(&self) -> Vec<(u64, Vec<u64>)> {
        self.notes.iter().map(|(run, (_, after))| (*run, after.clone())).collect()
    }

    pub(in crate::app) fn take_note(&mut self, run: u64) -> Option<String> {
        self.notes.remove(&run).map(|(text, _)| text)
    }

    pub(in crate::app) fn team_runs(&self) -> Vec<u64> {
        self.teams.keys().copied().collect()
    }

    pub(in crate::app) fn cancel_move(&mut self, pane: u64) -> Option<Vec<u64>> {
        self.moving.remove(&pane).map(|moving| moving.requests)
    }

    pub(in crate::app) fn finish_move(&mut self, pane: u64, job: u64) -> Option<Vec<u64>> {
        if self.moving.get(&pane).is_none_or(|moving| moving.job != job) {
            return None;
        }
        self.cancel_move(pane)
    }

    pub(in crate::app) fn wait(&mut self, pane: u64, waiting: Waiting) {
        self.waiting.insert(pane, waiting);
    }

    pub(in crate::app) fn waiting(&self, pane: u64) -> Option<&Waiting> {
        self.waiting.get(&pane)
    }

    pub(in crate::app) fn waiting_panes(&self) -> impl Iterator<Item = u64> + '_ {
        self.waiting.keys().copied()
    }

    pub(in crate::app) fn all_waiting(&self) -> Vec<(u64, Waiting)> {
        self.waiting.iter().map(|(pane, waiting)| (*pane, waiting.clone())).collect()
    }

    pub(in crate::app) fn stop_waiting(&mut self, pane: u64) -> bool {
        self.waiting.remove(&pane).is_some()
    }

    pub(in crate::app) fn forget_to(&mut self, kind: Known, account: &str) {
        self.waiting.retain(|pane, waiting| {
            let keep = waiting.kind != kind || waiting.to != account;
            if !keep {
                log::info!("accounts", "a waiting restart was dropped: its account was removed", pane = *pane);
            }
            keep
        });
    }

    pub(in crate::app) fn holds(&self, pane: u64) -> bool {
        self.waiting.contains_key(&pane) || self.moving.contains_key(&pane) || self.moving_team(pane).is_some()
    }
}

#[cfg(test)]
mod tests;
