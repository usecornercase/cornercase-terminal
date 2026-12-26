use std::collections::{BTreeMap, HashMap};
use std::time::{Instant, SystemTime};

use super::{CHAT_CHANGED, CUSTOM_ACCOUNT, Line, Plan, QueuedChat};
use crate::accounts::transfer::{Home, Tally};
use crate::agents::Known;
use crate::agents::activity::Status;
use crate::app::App;
use crate::app::event::AppEvent;
use crate::app::toast::Toast;
use crate::error::Result;
use crate::flows::run::Run;
use crate::flows::{ORCHESTRATOR, Role, brief};
use crate::log::{self, Job, Level};
use crate::project::Hierarchy;
use crate::term::Term;
use crate::ui;

mod launch;

pub(in crate::app) const TEAM_CANCELLED: &str = "the account change was cancelled in the window";
const KIND_CANCELLED: &str = "the account change was cancelled";
const RUN_ENDED: &str = "the run ended before its team could restart";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Asked {
    Waiting,
    Cancelled,
    Unchanged,
}

#[derive(Debug, Clone)]
pub(in crate::app) struct TeamChange {
    pub(in crate::app) to: Vec<(Known, String)>,
    chats: BTreeMap<u64, QueuedChat>,
    pub(in crate::app) since: SystemTime,
    pub(in crate::app) moving: Option<u64>,
    pub(in crate::app) panes: Vec<u64>,
    pub(in crate::app) notice: String,
    pub(in crate::app) requests: Vec<u64>,
    pub(in crate::app) refused: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::app) struct Seats {
    pub(in crate::app) skipped: Vec<(u64, String)>,
    pub(in crate::app) cut: Vec<String>,
    pub(in crate::app) fresh: Vec<String>,
}

#[derive(Debug, Default)]
pub(in crate::app) struct TeamPlan {
    homes: HashMap<Known, Home>,
    plans: Vec<(Plan, Role)>,
    shells: Vec<(u64, Known, String)>,
    blocked: Vec<(u64, String)>,
    pub(in crate::app) seats: Seats,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::app) struct TeamOutcome {
    labels: Vec<(String, String)>,
    pub(in crate::app) restarted: Vec<u64>,
    pub(in crate::app) seats: Seats,
}

#[derive(Debug)]
pub(crate) struct TeamRestarted {
    run: u64,
    job: u64,
    plan: TeamPlan,
    moved: Result<Vec<Option<Tally>>>,
}

type Moves = Vec<Option<(Home, super::Source)>>;

fn blocked(pane: u64, why: &str) -> String {
    format!("the shell in pane {pane} cannot restart yet: {why}")
}

fn in_order(to: &mut [(Known, String)]) {
    to.sort_by_key(|(kind, _)| Known::ALL.iter().position(|k| k == kind));
}

impl App {
    pub(in crate::app) fn team_kinds(&self, run: &Run) -> Vec<Known> {
        let switchable = self.switchable();
        let roles = std::iter::once(&run.flow.orchestrator).chain(&run.flow.roles);
        let kinds: Vec<Known> = roles.filter_map(|role| Known::of(&role.agent)).collect();
        Known::ALL.into_iter().filter(|kind| kinds.contains(kind) && switchable.contains(kind)).collect()
    }

    pub(in crate::app) fn team_seats(&self, run: &Run, kind: Known) -> Vec<(u64, Role)> {
        let mut seats: Vec<(u64, Role)> = run
            .members
            .iter()
            .filter(|member| self.projects.pane_by(member.pane).is_some())
            .filter_map(|member| Some((member.pane, run.flow.role(&member.role)?.clone())))
            .filter(|(_, role)| Known::of(&role.agent) == Some(kind))
            .collect();
        seats.sort_by_key(|(_, role)| role.name == ORCHESTRATOR);
        seats
    }

    pub(in crate::app) fn team_accounts(&self, run: &Run, kind: Known) -> Vec<String> {
        let terms = self.team_seats(run, kind).into_iter().filter_map(|(pane, _)| self.projects.pane_by(pane));
        let mut accounts: Vec<String> = terms.map(|term| Self::account_in(term, kind).to_string()).collect();
        accounts.sort();
        accounts.dedup();
        accounts
    }

    pub(in crate::app) fn team_account(&self, run: &Run, kind: Known) -> Option<String> {
        match self.team_accounts(run, kind).as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    pub(in crate::app) fn ask_team_account(
        &mut self,
        id: u64,
        kind: Known,
        to: &str,
    ) -> std::result::Result<Asked, String> {
        self.check_team_account(id, kind, to)?;
        let on = self.runs.get(id).and_then(|run| self.team_account(run, kind)).is_some_and(|account| account == to);
        if on {
            return Ok(if self.drop_team_kind(id, kind, KIND_CANCELLED) { Asked::Cancelled } else { Asked::Unchanged });
        }
        self.merge_team_kind(id, kind, to);
        log::info!("accounts", "a team change waits for the team to be quiet", run = id, provider = kind.name());
        Ok(Asked::Waiting)
    }

    pub(in crate::app) fn check_team_account(&self, id: u64, kind: Known, to: &str) -> std::result::Result<(), String> {
        let run = self.runs.get(id).ok_or_else(|| format!("run {id} ended"))?;
        if !self.team_kinds(run).contains(&kind) {
            return Err(format!("the team of run {id} has no {} role that can change accounts", kind.name()));
        }
        if self.team_seats(run, kind).is_empty() {
            return Err(format!("no {} agent of run {id} is open", kind.name()));
        }
        self.restart_home(kind, to)?;
        match self.agents.restarts.team(id).filter(|change| change.moving.is_some()) {
            Some(change) => Err(format!("the team's conversations are already moving: {}", change.notice)),
            None => Ok(()),
        }
    }

    fn queued_chats(&self, run: &Run, to: &str) -> BTreeMap<u64, QueuedChat> {
        self.team_seats(run, Known::Codex)
            .into_iter()
            .filter_map(|(pane, _)| {
                let term = self.projects.pane_by(pane)?;
                let chat = QueuedChat::capture(term)?;
                (Self::account_in(term, Known::Codex) != to).then_some((pane, chat))
            })
            .collect()
    }

    fn merge_team_kind(&mut self, id: u64, kind: Known, to: &str) {
        if self
            .agents
            .restarts
            .team(id)
            .is_some_and(|change| change.to.iter().any(|(k, name)| *k == kind && name == to))
        {
            return;
        }
        let chats = if kind == Known::Codex { self.runs.get(id).map(|run| self.queued_chats(run, to)) } else { None };
        if let Some(change) = self.agents.restarts.team_mut(id) {
            if let Some(chats) = chats {
                change.chats = chats;
            }
            change.to.retain(|(k, _)| *k != kind);
            change.to.push((kind, to.to_string()));
            in_order(&mut change.to);
            return;
        }
        let change = TeamChange {
            to: vec![(kind, to.to_string())],
            chats: chats.unwrap_or_default(),
            since: SystemTime::now(),
            moving: None,
            panes: Vec::new(),
            notice: String::new(),
            requests: Vec::new(),
            refused: false,
        };
        self.agents.restarts.set_team(id, change);
    }

    fn drop_team_kind(&mut self, id: u64, kind: Known, why: &str) -> bool {
        let Some(change) = self.agents.restarts.team_mut(id) else { return false };
        let had = change.to.iter().any(|(k, _)| *k == kind);
        change.to.retain(|(k, _)| *k != kind);
        if kind == Known::Codex {
            change.chats.clear();
        }
        if change.to.is_empty() {
            self.end_team_change(id, why);
        }
        had
    }

    pub(in crate::app) fn cancel_team_account(&mut self, id: u64) -> bool {
        let ended = self.end_team_change(id, TEAM_CANCELLED);
        if ended {
            log::info!("accounts", "a team change was cancelled", run = id);
        }
        ended
    }

    pub(in crate::app) fn end_team_change(&mut self, id: u64, why: &str) -> bool {
        let Some(change) = self.agents.restarts.take_team(id) else { return false };
        self.tell_unchanged(id, &change, why);
        self.flow_account_answered(id, &change, &Err(why.to_string()));
        true
    }

    pub(in crate::app) fn tell_unchanged(&mut self, id: u64, change: &TeamChange, why: &str) {
        if change.refused && self.runs.has(id) {
            self.agents.restarts.hold_note(id, brief::team_unchanged(why), Vec::new());
        }
    }

    pub(in crate::app) fn note_team_refusal(&mut self, pane: u64, caller: Option<u64>) {
        let Some((run, _)) = self.runs.seat(pane) else { return };
        if caller.is_none() || run.pane_of(ORCHESTRATOR) != caller {
            return;
        }
        let id = run.id;
        if let Some(change) = self.agents.restarts.team_mut(id) {
            change.refused = true;
        }
    }

    pub(in crate::app) fn team_moving(&self, id: u64) -> bool {
        self.agents.restarts.team(id).is_some_and(|change| change.moving.is_some())
    }

    pub(in crate::app) fn team_restart_holds(&self, pane: u64) -> Option<String> {
        let (run, _) = self.runs.seat(pane)?;
        let change = self.agents.restarts.team(run.id)?;
        let to: Vec<String> = change
            .to
            .iter()
            .map(|(kind, to)| format!("{}: {}", kind.name(), self.config.account_label(kind.name(), to)))
            .collect();
        let when = if change.moving.is_some() { "as soon as its conversations have moved" } else { "once it is idle" };
        Some(format!("the team of run {} restarts on {} {when}", run.id, to.join(", ")))
    }

    pub(in crate::app) fn team_change_text(&self, id: u64) -> Option<(String, bool)> {
        let change = self.agents.restarts.team(id)?;
        let to: Vec<String> = change
            .to
            .iter()
            .map(|(kind, to)| format!("{} on {}", kind.name(), self.config.account_label(kind.name(), to)))
            .collect();
        Some((format!("restarting {}…", to.join(", ")), change.moving.is_some()))
    }

    fn team_quiet(&self, run: &Run, now: Instant) -> bool {
        !self.runs.waking(run.id)
            && run
                .members
                .iter()
                .filter_map(|member| self.projects.pane_by(member.pane))
                .all(|term| self.seat_quiet(term, now))
            && self.plan_team(run.id).ok().is_none_or(|plan| plan.blocked.is_empty())
    }

    fn seat_quiet(&self, term: &Term, now: Instant) -> bool {
        !self.busy(term, now)
            && self.agents.launches.of_pane(term.id).next().is_none()
            && term.resuming.is_none()
            && !self.agents.restarts.holds(term.id)
    }

    pub(in crate::app) fn drive_team_accounts(&mut self, now: Instant) {
        if self.agents.watched() != Some(now) {
            return;
        }
        self.send_team_notes();
        for id in self.agents.restarts.team_runs() {
            if self.team_moving(id) {
                continue;
            }
            match self.runs.get(id) {
                None => {
                    self.end_team_change(id, RUN_ENDED);
                }
                Some(run) if self.team_quiet(run, now) => self.restart_team_or_say(id),
                Some(_) => {}
            }
        }
    }

    pub(in crate::app) fn forget_team_accounts(&mut self) {
        for id in self.agents.restarts.team_runs() {
            if !self.runs.has(id) {
                self.end_team_change(id, RUN_ENDED);
            }
        }
    }

    pub(in crate::app) fn forget_team_accounts_to(&mut self, kind: Known, account: &str) {
        for id in self.agents.restarts.team_runs() {
            let Some(change) = self.agents.restarts.team(id).filter(|change| change.moving.is_none()) else { continue };
            if change.to.iter().any(|(k, to)| *k == kind && to == account) {
                log::info!("accounts", "a team change was dropped: its account was removed", run = id);
                let label = self.config.account_label(kind.name(), account).to_string();
                self.drop_team_kind(id, kind, &format!("its {} account {label} was removed", kind.name()));
            }
        }
    }

    pub(in crate::app) fn restart_team_or_say(&mut self, id: u64) {
        if let Err(e) = self.restart_team(id) {
            log::warning!("accounts", "could not restart a team", run = id, error = e);
            self.end_team_change(id, &e);
            let message = format!("could not restart the team: {e}");
            self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Bug));
        }
    }

    pub(in crate::app) fn team_plan(&self, id: u64) -> std::result::Result<TeamPlan, String> {
        let plan = self.plan_team(id)?;
        match plan.blocked.first() {
            Some((pane, why)) => Err(blocked(*pane, why)),
            None => Ok(plan),
        }
    }

    fn plan_team(&self, id: u64) -> std::result::Result<TeamPlan, String> {
        let change = self.agents.restarts.team(id).ok_or_else(|| format!("no account change waits for run {id}"))?;
        let run = self.runs.get(id).ok_or_else(|| RUN_ENDED.to_string())?;
        let mut plan = TeamPlan::default();
        for (kind, to) in &change.to {
            plan.homes.insert(*kind, self.restart_home(*kind, to)?);
            for seat in self.team_seats(run, *kind) {
                self.plan_seat(&mut plan, run, seat, (*kind, to));
            }
        }
        plan.plans.sort_by_key(|(_, role)| role.name == ORCHESTRATOR);
        Ok(plan)
    }

    fn plan_seat(&self, plan: &mut TeamPlan, run: &Run, (pane, role): (u64, Role), (kind, to): (Known, &str)) {
        let Some(term) = self.projects.pane_by(pane) else { return };
        if Self::account_in(term, kind) == to {
            return;
        }
        if kind == Known::Codex
            && let Some(chat) = self.agents.restarts.team(run.id).and_then(|change| change.chats.get(&pane))
            && !chat.matches(term)
        {
            plan.seats.skipped.push((pane, CHAT_CHANGED.into()));
            return;
        }
        if !term.agent_account().is_some_and(|(k, _)| k == kind) {
            match self.shell_blocker_besides_seat(pane, kind) {
                None => plan.shells.push((pane, kind, to.to_string())),
                Some(why) if why == CUSTOM_ACCOUNT => plan.seats.skipped.push((pane, why)),
                Some(why) => plan.blocked.push((pane, why)),
            }
            return;
        }
        match self.plan_pane(pane, kind, to, Line::Role(&role, run.dir.as_deref())) {
            Ok(planned) => {
                if matches!(term.agent.status(), Some(Status::Working | Status::Waiting)) {
                    plan.seats.cut.push(role.name.clone());
                }
                if planned.resume.is_none() {
                    plan.seats.fresh.push(role.name.clone());
                }
                plan.plans.push((planned, role));
            }
            Err(why) => plan.seats.skipped.push((pane, why)),
        }
    }

    pub(in crate::app) fn restart_team(&mut self, id: u64) -> std::result::Result<(), String> {
        if self.team_moving(id) {
            return Ok(());
        }
        let plan = self.team_plan(id)?;
        let transfers = Self::team_moves(&plan);
        let job = self.agents.restarts.next_move();
        let panes: Vec<u64> = plan
            .plans
            .iter()
            .map(|(planned, _)| planned.pane)
            .chain(plan.shells.iter().map(|(pane, ..)| *pane))
            .collect();
        let notice =
            self.team_change_text(id).map(|(text, _)| text.trim_end_matches('…').to_string()).unwrap_or_default();
        if let Some(change) = self.agents.restarts.team_mut(id) {
            change.moving = Some(job);
            change.panes.clone_from(&panes);
            change.notice = notice;
        }
        if transfers.iter().all(Option::is_none) {
            let moved = Ok(transfers.iter().map(|_| None).collect());
            self.team_restarted(TeamRestarted { run: id, job, plan, moved });
            return Ok(());
        }
        let work =
            Job::new(Level::Info, "accounts", "team conversations").with("run", id).with("agents", transfers.len());
        self.spawn_job(
            work,
            move || move_all(&transfers),
            move |moved, _| Some(AppEvent::TeamRestarted(Box::new(TeamRestarted { run: id, job, plan, moved }))),
        );
        Ok(())
    }

    fn team_moves(plan: &TeamPlan) -> Moves {
        plan.plans
            .iter()
            .map(|(seat, _)| seat.source.as_ref().map(|source| (plan.homes[&seat.kind].clone(), source.clone())))
            .collect()
    }

    fn team_ready(&self, plan: &TeamPlan, change: &TeamChange) -> std::result::Result<(), String> {
        for (kind, to) in &change.to {
            if plan.homes[kind].removed() {
                return Err(super::gone(*kind, to));
            }
            self.restart_home(*kind, to)?;
        }
        let open = plan.shells.iter().filter(|(pane, ..)| self.projects.pane_by(*pane).is_some());
        for (pane, kind, _) in open {
            if let Some(why) = self.shell_blocker_besides_seat(*pane, *kind) {
                return Err(blocked(*pane, &why));
            }
        }
        Ok(())
    }

    pub(in crate::app) fn forget_cut_work(&mut self, id: u64, panes: &[u64]) {
        if let Some(run) = self.runs.run_mut(id) {
            run.sent.retain(|sent| sent.finished || !panes.contains(&sent.pane));
        }
    }
}

fn move_all(moves: &Moves) -> Result<Vec<Option<Tally>>> {
    let mut tallies = Vec::new();
    for entry in moves {
        tallies.push(match entry {
            Some((home, source)) => Some(source.install(home)?),
            None => None,
        });
    }
    Ok(tallies)
}
