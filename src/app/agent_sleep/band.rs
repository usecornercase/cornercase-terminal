use std::collections::HashMap;
use std::time::Instant;

use ratatui::layout::{Position, Rect};

use crate::app::App;
use crate::project::Hierarchy;
use crate::term::Term;
use crate::ui;

impl App {
    pub(in crate::app) fn sleep_bands(&self, bands: &mut HashMap<u64, ui::PaneBand>) {
        for term in self.projects.terms().filter(|term| term.asleep()) {
            bands.entry(term.id).or_insert_with(|| ui::PaneBand::Asleep(self.sleeper_name(term.id)));
        }
        for &pane in self.agents.sleeps.not_resumed() {
            bands.entry(pane).or_insert_with(|| ui::PaneBand::NotResumed(self.sleeper_name(pane)));
        }
    }

    pub(in crate::app) fn wake_typed_here(&mut self) -> bool {
        let Some(pane) = self.term().map(|term| term.id) else { return false };
        self.agents.sleeps.settle_not_resumed(pane);
        if !self.projects.pane_by(pane).is_some_and(Term::asleep) {
            return false;
        }
        self.wake_or_toast(pane, Instant::now());
        true
    }

    pub(in crate::app) fn press_sleep_notice(&mut self, area: Rect, pos: Position) -> bool {
        let bands = self.pane_bands();
        let pressed = self.terminals(area).into_iter().find_map(|(id, rect)| {
            let button = match bands.get(&id)? {
                ui::PaneBand::Asleep(agent) => ui::asleep_notice(rect, agent)?.1,
                ui::PaneBand::NotResumed(agent) => ui::not_resumed_notice(rect, agent)?.1,
                _ => return None,
            };
            button.contains(pos).then_some(id)
        });
        let Some(pane) = pressed else { return false };
        if !self.agents.sleeps.settle_not_resumed(pane) {
            self.wake_or_toast(pane, Instant::now());
        }
        true
    }
}
