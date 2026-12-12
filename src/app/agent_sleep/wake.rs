use std::time::Instant;

use super::CANNOT_RESUME;
use crate::agents::activity::Status;
use crate::agents::launch::Launch;
use crate::app::App;
use crate::app::session::RESUME_GRACE;
use crate::app::toast::Toast;
use crate::log;
use crate::project::Hierarchy;
use crate::ui;

const GONE: &str = "is gone";
const NOT_ASLEEP: &str = "is not asleep";

impl App {
    pub(in crate::app) fn dozing(&self, pane: u64) -> bool {
        self.agents.sleeps.waking(pane) || self.projects.pane_by(pane).is_some_and(crate::term::Term::asleep)
    }

    pub(in crate::app) fn wake_pane(&mut self, pane: u64, now: Instant) -> Result<(), String> {
        let term = self.projects.pane_by(pane).ok_or_else(|| GONE.to_string())?;
        if !term.asleep() {
            return if self.agents.sleeps.waking(pane) { Ok(()) } else { Err(NOT_ASLEEP.to_string()) };
        }
        let agent = term.resume.clone().ok_or_else(|| CANNOT_RESUME.to_string())?;
        let line = self.wake_line(pane, &agent).ok_or_else(|| CANNOT_RESUME.to_string())?;
        let cwd = self.pane_folder(pane, term.cwd())?;
        let (marks, accounts) = ((term.agent.unseen(), term.agent.pending()), term.accounts().clone());
        match self.respawn_in(pane, cwd, accounts) {
            Ok(true) => {}
            Ok(false) => return Err(GONE.to_string()),
            Err(e) => return Err(e.to_string()),
        }
        let label = format!("waking {}", agent.kind);
        log::info!("app", "waking an agent", pane = pane, agent = agent.kind);
        self.restore_resumed(pane, agent, marks, now);
        self.agents.launches.add(Launch::restart(pane, line, label, now, now + RESUME_GRACE));
        self.agents.sleeps.waking.push(pane);
        self.agents.sleeps.settle_not_resumed(pane);
        Ok(())
    }

    pub(in crate::app) fn wake_or_toast(&mut self, pane: u64, now: Instant) {
        if let Err(why) = self.wake_pane(pane, now) {
            let text = format!("{}: could not wake: {why}", self.sleeper_name(pane));
            self.messages.toast = Some(Toast::new(text, ui::ToastIcon::Bug));
        }
    }

    pub(in crate::app) fn drive_wakes(&mut self, now: Instant) {
        for pane in self.agents.sleeps.waking.clone() {
            match self.wake_state(pane, now) {
                Some(Waking::Waits) => {}
                Some(Waking::Awake) => {
                    self.agents.sleeps.waking.retain(|&other| other != pane);
                    log::info!("app", "agent awake", pane = pane);
                }
                Some(Waking::Failed) => self.wake_failed(pane),
                None => self.agents.sleeps.waking.retain(|&other| other != pane),
            }
        }
        let seen: Vec<u64> = self
            .agents
            .sleeps
            .not_resumed
            .iter()
            .copied()
            .filter(|&pane| self.projects.pane_by(pane).is_none_or(|term| term.agent.status().is_some()))
            .collect();
        for pane in seen {
            self.agents.sleeps.settle_not_resumed(pane);
        }
    }

    fn wake_state(&self, pane: u64, now: Instant) -> Option<Waking> {
        let term = self.projects.pane_by(pane)?;
        Some(if self.agents.launches.of_pane(pane).next().is_some() {
            Waking::Waits
        } else if term.agent.status().is_some() {
            Waking::Awake
        } else if term.resuming.is_some_and(|until| now < until) && !term.shell_in_foreground() {
            Waking::Waits
        } else {
            Waking::Failed
        })
    }

    fn wake_failed(&mut self, pane: u64) {
        self.agents.sleeps.waking.retain(|&other| other != pane);
        self.agents.sleeps.not_resumed.push(pane);
        let agent = self.sleeper_name(pane);
        if let Some(term) = self.projects.pane_by_mut(pane) {
            term.resuming = None;
        }
        log::warning!("app", "a sleeping agent did not resume", pane = pane, agent = agent);
        let message =
            format!("pane {pane} was asleep and its agent did not resume its conversation, so nothing was sent");
        self.fail_pane_requests(pane, &message);
        let place = self
            .projects
            .tab_of_pane(pane)
            .map_or_else(|| format!("pane {pane}"), |at| self.place_name(at.workspace()));
        let text = format!("{agent} did not resume its conversation in {place}");
        self.messages.toast = Some(Toast::new(text, ui::ToastIcon::Agent(Status::Failed)));
    }
}

enum Waking {
    Waits,
    Awake,
    Failed,
}
