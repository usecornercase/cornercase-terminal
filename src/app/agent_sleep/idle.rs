use std::time::{Duration, Instant};

use super::Origin;
use crate::agents::activity::Status;
use crate::agents::sleep::{self, Asked};
use crate::app::App;
use crate::project::Hierarchy;
use crate::term::Term;

const IDLE_EVERY: Duration = Duration::from_secs(30);

impl App {
    pub(in crate::app) fn sleep_round(&mut self, now: Instant) {
        self.drive_wakes(now);
        self.rest_agents(now);
        self.sleep_idle(now);
    }

    fn rest_agents(&mut self, now: Instant) {
        let last = self.agents.sleeps.rested_at.replace(now);
        let elapsed = last.map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        let seen = self.seen_tabs();
        let resting: Vec<(u64, bool)> = self
            .projects
            .terms()
            .map(|term| {
                let on_screen = self.projects.tab_with_pane(term.id).is_some_and(|(_, tab)| seen.contains(&tab.id));
                (term.id, !on_screen && Self::turn_over(term, last) && !self.agents.sleeps.waking(term.id))
            })
            .collect();
        for term in self.projects.terms_mut() {
            let rests = resting.iter().any(|&(pane, rests)| pane == term.id && rests);
            term.rested.tick(rests, elapsed);
        }
    }

    fn turn_over(term: &Term, last: Option<Instant>) -> bool {
        let quiet = term.input_at.is_none_or(|at| last.is_some_and(|last| at < last));
        let over = matches!(term.agent.status(), Some(Status::Idle | Status::Done | Status::Pending | Status::Failed));
        quiet && over && !term.asleep()
    }

    fn sleep_idle(&mut self, now: Instant) {
        let Some(after) = self.config.sleep_after() else { return };
        let sleeps = &self.agents.sleeps;
        let recent = sleeps.idle_asked.is_some_and(|at| now.saturating_duration_since(at) < IDLE_EVERY);
        if sleeps.idle_checking || recent {
            return;
        }
        let tired = |term: &&Term| term.rested.past(after);
        let panes: Vec<u64> = self.projects.terms().filter(tired).map(|term| term.id).collect();
        let ready =
            |pane: &u64| self.sleep_facts(*pane, None, now).is_some_and(|f| sleep::decide(&f, Asked::Idle).is_ok());
        let panes: Vec<u64> = panes.into_iter().filter(ready).collect();
        if panes.is_empty() {
            return;
        }
        self.agents.sleeps.idle_asked = Some(now);
        self.ask_sleep(panes, Origin::Idle, now);
    }
}
