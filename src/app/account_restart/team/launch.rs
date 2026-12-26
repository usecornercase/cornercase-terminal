use std::time::Instant;

use super::super::{Plan, conversation};
use super::{TeamChange, TeamOutcome, TeamPlan, TeamRestarted};
use crate::accounts::transfer::Tally;
use crate::agents::Known;
use crate::agents::launch::{Launch, Spec};
use crate::app::App;
use crate::app::closed_agents::reopen::Place;
use crate::app::session::RESUME_GRACE;
use crate::app::toast::Toast;
use crate::flows::run::Run;
use crate::flows::{ORCHESTRATOR, Role, brief};
use crate::log;
use crate::project::Hierarchy;
use crate::ui;

struct Lead {
    plan: Plan,
    label: String,
}

impl App {
    pub(in crate::app) fn team_restarted(&mut self, done: TeamRestarted) {
        let TeamRestarted { run, job, plan, moved } = done;
        if self.agents.restarts.team(run).is_none_or(|change| change.moving != Some(job)) {
            log::info!("accounts", "a team restart was dropped: it was cancelled", run = run);
            return;
        }
        let Some(change) = self.agents.restarts.take_team(run) else { return };
        let ready =
            moved.map_err(|e| e.to_string()).and_then(|tallies| self.team_ready(&plan, &change).map(|()| tallies));
        let tallies = match ready {
            Ok(tallies) => tallies,
            Err(e) => {
                log::warning!("accounts", "could not restart a team", run = run, error = e);
                return self.team_failed(run, &change, format!("could not restart the team: {e}"));
            }
        };
        let outcome = self.relaunch_team(run, plan, &tallies, &change);
        log::info!(
            "accounts",
            "team restarted",
            run = run,
            agents = outcome.restarted.len(),
            skipped = outcome.seats.skipped.len(),
            cut = outcome.seats.cut.len(),
            fresh = outcome.seats.fresh.len()
        );
        self.report_team(run, &change, outcome);
    }

    fn report_team(&mut self, run: u64, change: &TeamChange, outcome: TeamOutcome) {
        if outcome.restarted.is_empty() {
            let message = format!("no agent of the team restarted{}", skipped_text(&outcome.seats.skipped));
            return self.team_failed(run, change, message);
        }
        let text =
            outcome.labels.iter().map(|(agent, label)| format!("{label} for {agent}")).collect::<Vec<_>>().join(", ");
        let toast = if let Some((pane, why)) = outcome.seats.skipped.first() {
            let role = self.runs.get(run).and_then(|run| run.role_of(*pane)).unwrap_or("agent");
            let rest = skipped_text(&outcome.seats.skipped[1..]);
            let message = format!("{role} skipped (pane {pane}): {why}{rest}. Others restarted on {text}");
            Toast::new(message, ui::ToastIcon::Warning)
        } else {
            Toast::new(format!("the team restarted on {text}"), ui::ToastIcon::Check)
        };
        self.messages.toast = Some(toast);
        self.flow_account_answered(run, change, &Ok(outcome));
    }

    fn team_failed(&mut self, run: u64, change: &TeamChange, message: String) {
        self.tell_unchanged(run, change, &message);
        self.messages.toast = Some(Toast::new(message.clone(), ui::ToastIcon::Bug));
        self.flow_account_answered(run, change, &Err(message));
    }

    pub(in crate::app) fn team_labels(&self, change: &TeamChange) -> Vec<(String, String)> {
        self.labels_for(change, |_| true)
    }

    fn labels_for(&self, change: &TeamChange, include: impl Fn(Known) -> bool) -> Vec<(String, String)> {
        let label = |(kind, to): &(Known, String)| {
            (kind.name().to_string(), self.config.account_label(kind.name(), to).to_string())
        };
        change.to.iter().filter(|(kind, _)| include(*kind)).map(label).collect()
    }

    fn relaunch_team(
        &mut self,
        id: u64,
        plan: TeamPlan,
        tallies: &[Option<Tally>],
        change: &TeamChange,
    ) -> TeamOutcome {
        let TeamPlan { plans, shells, seats, .. } = plan;
        let mut outcome = TeamOutcome { seats, ..TeamOutcome::default() };
        let mut lead = None;
        let mut providers = Vec::new();
        for ((plan, role), tally) in plans.into_iter().zip(tallies) {
            match self.respawn_seat(plan) {
                Err((pane, why)) => {
                    outcome.seats.skipped.push((pane, why));
                    outcome.seats.cut.retain(|name| *name != role.name);
                    outcome.seats.fresh.retain(|name| *name != role.name);
                }
                Ok(Lead { plan, label }) if role.name == ORCHESTRATOR => {
                    providers.push(plan.kind);
                    outcome.restarted.push(plan.pane);
                    lead = Some(Lead { plan, label });
                }
                Ok(Lead { plan, label }) => {
                    providers.push(plan.kind);
                    outcome.restarted.push(plan.pane);
                    self.launch_member(id, plan, &role, (&label, tally.as_ref()));
                }
            }
        }
        for (pane, kind, to) in shells {
            match self.respawn_team_shell(pane, kind, &to) {
                Ok(()) => {
                    providers.push(kind);
                    outcome.restarted.push(pane);
                }
                Err(why) => outcome.seats.skipped.push((pane, why)),
            }
        }
        self.forget_cut_work(id, &outcome.restarted);
        outcome.labels = self.labels_for(change, |kind| providers.contains(&kind));
        self.brief_lead(id, lead, &outcome);
        outcome
    }

    fn respawn_seat(&mut self, mut plan: Plan) -> Result<Lead, (u64, String)> {
        let pane = plan.pane;
        let chosen = self.still_planned(&plan).map_err(|why| (pane, why))?;
        let label = self.respawn_planned(&mut plan, chosen, "with its team").map_err(|why| (pane, why))?;
        Ok(Lead { plan, label })
    }

    fn launch_member(&mut self, id: u64, plan: Plan, role: &Role, (label, tally): (&str, Option<&Tally>)) {
        if plan.resume.is_some() {
            self.resume_restarted(plan, label, conversation(tally));
            return;
        }
        let Some(place) = self.run_place(id) else { return };
        let dir = self.runs.get(id).and_then(|run| run.dir.clone());
        let launch = self.member_launch(plan.pane, role, (&place.trees, dir.as_deref()));
        self.agents.launches.add(launch);
    }

    fn run_place(&self, id: u64) -> Option<Place> {
        let run = self.runs.get(id)?;
        let workspace = self.projects.workspace_by(run.workspace)?;
        Some(Place { trees: workspace.role_worktrees.clone(), path: workspace.path.clone() })
    }

    fn brief_lead(&mut self, id: u64, lead: Option<Lead>, outcome: &TeamOutcome) {
        let Some(run) = self.runs.get(id).cloned() else { return };
        let others =
            |roles: &[String]| -> Vec<String> { roles.iter().filter(|r| *r != ORCHESTRATOR).cloned().collect() };
        let (cut, fresh) = (others(&outcome.seats.cut), others(&outcome.seats.fresh));
        let switched = brief::Switched { to: &outcome.labels, cut: &cut, fresh: &fresh };
        let dir = run.dir.as_deref();
        match lead {
            Some(Lead { plan, label }) if plan.resume.is_some() => {
                let note = brief::account_changed(&run.members, dir, &switched);
                self.resume_lead(&run, &plan, &label, note);
            }
            Some(Lead { plan, .. }) => {
                let Some(place) = self.run_place(id) else { return };
                let stands = brief::account_changed_stands(&run.members, dir, &switched);
                self.launch_fresh_orchestrator(&run, plan.pane, &place, &stands);
            }
            None if self.told_of_team(&run, outcome) => {
                let note = brief::team_changed(&run.members, dir, &switched);
                self.agents.restarts.hold_note(id, note, outcome.restarted.clone());
            }
            None => {}
        }
    }

    pub(in crate::app) fn send_team_notes(&mut self) {
        for (id, after) in self.agents.restarts.notes() {
            let Some(due) = self.note_due(id, &after) else {
                self.agents.restarts.take_note(id);
                continue;
            };
            if due && let Some(note) = self.agents.restarts.take_note(id) {
                self.tell_orchestrator(id, note);
            }
        }
    }

    fn note_due(&self, id: u64, after: &[u64]) -> Option<bool> {
        let run = self.runs.get(id)?;
        let own = run.pane_of(ORCHESTRATOR).filter(|own| !run.exited.contains(own))?;
        let term = self.projects.pane_by(own)?;
        if term.agent.status().is_none() {
            return Some(false);
        }
        let back = |pane: &u64| {
            self.agents.launches.of_pane(*pane).next().is_none()
                && self.projects.pane_by(*pane).is_none_or(|term| term.resuming.is_none())
        };
        Some(after.iter().all(back) && !self.runs.waking(id) && self.refuse_send(own, false).is_ok())
    }

    fn told_of_team(&self, run: &Run, outcome: &TeamOutcome) -> bool {
        let Some(own) = run.pane_of(ORCHESTRATOR) else { return false };
        let runs_agent = self.projects.pane_by(own).is_some_and(|term| term.agent.status().is_some());
        runs_agent && !outcome.restarted.is_empty() && !outcome.restarted.contains(&own)
    }

    fn resume_lead(&mut self, run: &Run, plan: &Plan, label: &str, note: String) {
        let now = Instant::now();
        self.restore_resume(plan, now);
        let spec = Spec { command: plan.line.clone(), prompt: Some(note), submit: true, trusted: true };
        let mut launch = Launch::new(plan.pane, spec, now);
        launch.resume = Some(now + RESUME_GRACE);
        launch.restart = Some(format!("restarting {} on {label}", plan.kind.name()));
        launch.after = run.members.iter().map(|member| member.pane).filter(|pane| *pane != plan.pane).collect();
        self.agents.launches.add(launch);
        log::info!("accounts", "orchestrator restarted", pane = plan.pane, provider = plan.kind.name());
    }
}

fn skipped_text(skipped: &[(u64, String)]) -> String {
    let reasons: Vec<String> = skipped.iter().map(|(pane, why)| format!("pane {pane}: {why}")).collect();
    if reasons.is_empty() { String::new() } else { format!(": {}", reasons.join("; ")) }
}
