use std::path::Path;
use std::time::Instant;

use super::{CANNOT_RESUME, Check, Checked, Origin, Slept};
use crate::agents::activity::Status;
use crate::agents::sleep::{self, Asked, Stop};
use crate::app::App;
use crate::app::event::AppEvent;
use crate::app::toast::Toast;
use crate::log::{self, Job, Level};
use crate::ports;
use crate::processes::stop;
use crate::project::Hierarchy;
use crate::{text, ui};

impl App {
    pub(in crate::app) fn ask_sleep(&mut self, panes: Vec<u64>, origin: Origin, now: Instant) {
        let asked = if origin == Origin::Idle { Asked::Idle } else { Asked::Hand };
        let mut check = Check { panes: Vec::new(), origin, skipped: Vec::new() };
        for pane in panes {
            let Some(facts) = self.sleep_facts(pane, None, now) else { continue };
            match sleep::decide(&facts, asked) {
                Ok(()) => check.panes.extend(self.projects.pane_by(pane).map(|term| (pane, term.generation()))),
                Err(stop) => check.skipped.push((pane, self.stop_words(pane, stop))),
            }
        }
        if check.panes.is_empty() {
            self.sleep_checked(Checked { check, ports: Vec::new() }, now);
            return;
        }
        if origin == Origin::Idle {
            self.agents.sleeps.idle_checking = true;
        }
        let places = self.port_places();
        let job = Job::new(Level::Debug, "app", "sleep check").with("panes", check.panes.len());
        self.spawn_job(
            job,
            move || Ok(ports::scan(&places, None)),
            move |found, _| Some(AppEvent::SleepChecked(Box::new(Checked { check, ports: found.unwrap_or_default() }))),
        );
    }

    pub(in crate::app) fn sleep_checked(&mut self, Checked { check, ports }: Checked, now: Instant) {
        let Check { panes, origin, mut skipped } = check;
        if origin == Origin::Idle {
            self.agents.sleeps.idle_checking = false;
        }
        let asked = if origin == Origin::Idle { Asked::Idle } else { Asked::Hand };
        let (mut asleep, mut freed) = (Vec::new(), None);
        for (pane, generation) in panes {
            let same = self.projects.pane_by(pane).is_some_and(|term| term.generation() == generation);
            let decided = match self.sleep_facts(pane, Some(&ports), now).filter(|_| same) {
                Some(facts) => sleep::decide(&facts, asked).and_then(|()| self.fall_asleep(pane)),
                None => continue,
            };
            match decided {
                Ok(bytes) => {
                    asleep.push(pane);
                    freed = [freed, bytes].into_iter().flatten().reduce(u64::saturating_add);
                }
                Err(stop) => skipped.push((pane, self.stop_words(pane, stop))),
            }
        }
        self.sleep_answered(origin, Slept { asleep, freed, skipped });
    }

    fn sleep_answered(&mut self, origin: Origin, slept: Slept) {
        match origin {
            Origin::Window => self.toast_slept(&slept),
            Origin::Request(key, one) => self.agents_slept(key, one, slept),
            Origin::Idle => {}
        }
    }

    fn fall_asleep(&mut self, pane: u64) -> Result<Option<u64>, Stop> {
        let term = self.projects.pane_by(pane).ok_or(Stop::NoAgent)?;
        let preferred = term.context.folder().map(Path::to_path_buf).or_else(|| term.cwd());
        let folder = self.pane_folder(pane, preferred).map_err(|_| Stop::CannotResume)?;
        let groups = term.shell_pid().map(stop::below).unwrap_or_default();
        let agent = self.sleeper_name(pane);
        let term = self.projects.pane_by_mut(pane).ok_or(Stop::NoAgent)?;
        let freed = term.memory.bytes();
        term.sleep(Some(folder));
        log::info!("app", "agent asleep", pane = pane, agent = agent, freed = freed.unwrap_or_default());
        if !groups.is_empty() {
            let job = Job::new(Level::Info, "app", "asleep").with("pane", pane).with("left", groups.len());
            self.spawn_job(job, move || Ok(stop::stop_all(groups)), |_, _| None);
        }
        Ok(freed)
    }

    pub(in crate::app) fn sleeper_name(&self, pane: u64) -> String {
        let term = self.projects.pane_by(pane);
        let named = term.and_then(|term| term.agent.agent().map(str::to_string));
        named.or_else(|| term?.resume.as_ref().map(|agent| agent.kind.clone())).unwrap_or_else(|| "the agent".into())
    }

    fn stop_words(&self, pane: u64, stop: Stop) -> String {
        let agent = self.sleeper_name(pane);
        match stop {
            Stop::CannotResume if agent == "opencode" => stop.why(&agent),
            Stop::CannotResume => CANNOT_RESUME.to_string(),
            stop => stop.why(&agent),
        }
    }

    fn toast_slept(&mut self, slept: &Slept) {
        let text = match (slept.asleep.as_slice(), slept.skipped.as_slice()) {
            ([], []) => return,
            ([pane], []) => self.asleep_words(*pane, slept.freed),
            ([], [(pane, why)]) => format!("{}: {why}", self.sleeper_name(*pane)),
            (asleep, skipped) => {
                let kept = skipped.first().map(|(pane, why)| format!("; {}: {why}", self.sleeper_name(*pane)));
                format!("{} asleep{}", text::plural(asleep.len(), "agent", "agents"), kept.unwrap_or_default())
            }
        };
        let icon = if slept.asleep.is_empty() { ui::ToastIcon::Check } else { ui::ToastIcon::Agent(Status::Idle) };
        self.messages.toast = Some(Toast::new(text, icon));
    }

    fn asleep_words(&self, pane: u64, freed: Option<u64>) -> String {
        let freed = freed.map(|bytes| format!(" · freed {}", text::size(bytes))).unwrap_or_default();
        format!("{} is asleep{freed}", self.sleeper_name(pane))
    }
}
