use std::path::Path;
use std::time::Instant;

use super::{CANNOT_RESUME, Check, Checked, Origin, Scan, Slept};
use crate::agents::activity::Status;
use crate::agents::sleep::{self, Asked, Stop, Watch};
use crate::app::App;
use crate::app::event::AppEvent;
use crate::app::toast::Toast;
use crate::error::{self, Error};
use crate::log::{self, Job, Level};
use crate::ports::Port;
use crate::processes::stop;
use crate::project::{Hierarchy, TabAt};
use crate::term::Term;
use crate::{text, ui};

impl App {
    pub(in crate::app) fn ask_sleep(&mut self, panes: Vec<u64>, origin: Origin, now: Instant) {
        let asked = if origin == Origin::Idle { Asked::Idle } else { Asked::Hand };
        let mut check = Check { panes: Vec::new(), origin, skipped: Vec::new() };
        for pane in panes {
            let Some(facts) = self.sleep_facts(pane, None, now) else {
                check.skipped.push((pane, Stop::Gone.why("")));
                continue;
            };
            match sleep::decide(&facts, asked) {
                Ok(()) => check.panes.extend(self.projects.pane_by(pane).map(|term| (pane, term.generation()))),
                Err(stop) => check.skipped.push((pane, self.stop_words(pane, stop))),
            }
        }
        if check.panes.is_empty() {
            self.sleep_checked(Checked { check, scan: Some(Scan::default()) }, now);
            return;
        }
        if origin == Origin::Idle {
            self.agents.sleeps.idle_checking = true;
        }
        let (places, watches) = (self.port_places(), self.sleep_watches(&check));
        let (read, workspaces) = (self.agents.sleeps.ports, self.sleep_workspaces(&check));
        let job = Job::new(Level::Debug, "app", "sleep check").with("panes", check.panes.len());
        self.spawn_job(
            job,
            move || scan(&watches, read(&places, &workspaces)),
            move |found, _| Some(AppEvent::SleepChecked(Box::new(Checked { check, scan: found.ok() }))),
        );
    }

    pub(in crate::app) fn sleep_checked(&mut self, Checked { check, scan }: Checked, now: Instant) {
        let Check { panes, origin, mut skipped } = check;
        if origin == Origin::Idle {
            self.agents.sleeps.idle_checking = false;
        }
        let asked = if origin == Origin::Idle { Asked::Idle } else { Asked::Hand };
        let (mut asleep, mut freed) = (Vec::new(), None);
        for (pane, generation) in panes {
            match self.sleep_one((pane, generation), scan.as_ref(), asked, now) {
                Ok(bytes) => {
                    asleep.push(pane);
                    freed = [freed, bytes].into_iter().flatten().reduce(u64::saturating_add);
                }
                Err(stop) => skipped.push((pane, self.stop_words(pane, stop))),
            }
        }
        self.sleep_answered(origin, Slept { asleep, freed, skipped });
    }

    fn sleep_one(
        &mut self,
        (pane, generation): (u64, u32),
        scan: Option<&Scan>,
        asked: Asked,
        now: Instant,
    ) -> Result<Option<u64>, Stop> {
        let term = self.projects.pane_by(pane).ok_or(Stop::Gone)?;
        if term.generation() != generation {
            return Err(Stop::Changed);
        }
        let facts = self.sleep_facts(pane, Some(scan.ok_or(Stop::Unchecked)?), now).ok_or(Stop::Gone)?;
        sleep::decide(&facts, asked)?;
        self.fall_asleep(pane)
    }

    fn sleep_watches(&self, check: &Check) -> Vec<Watch> {
        let watch = |term: &Term| Watch {
            pane: term.id,
            shell: term.shell_pid(),
            agent: term.agent_pid.or_else(|| term.foreground_pid().filter(|&pid| Some(pid) != term.shell_pid())),
            late: !term.agent.agent().is_some_and(sleep::sees_background),
        };
        check.panes.iter().filter_map(|&(pane, _)| self.projects.pane_by(pane).map(watch)).collect()
    }

    fn sleep_workspaces(&self, check: &Check) -> Vec<u64> {
        let workspace = |&(pane, _): &(u64, u32)| self.projects.tab_of_pane(pane).map(TabAt::workspace);
        let mut found: Vec<u64> =
            check.panes.iter().filter_map(workspace).map(|at| self.projects.workspace(at).id).collect();
        found.dedup();
        found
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

fn scan(watches: &[Watch], ports: Result<Vec<Port>, String>) -> error::Result<Scan> {
    let ports = ports.map_err(Error::Rejected)?;
    let others = watches.iter().map(|watch| (watch.pane, sleep::read_others(watch))).collect();
    Ok(Scan { ports, others })
}
