use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::text::Line;

use crate::agents::Known;
use crate::app::App;
use crate::app::account_restart::Asked;
use crate::app::closed_agents::dialog::turn_notes;
use crate::app::input::wheel;
use crate::app::menus::MenuAction;
use crate::app::overlay::Overlay;
use crate::app::toast::Toast;
use crate::app::worktrees_dialog::wrap;
use crate::flows::run::Run;
use crate::project::Hierarchy;
use crate::ui;

const TITLE: &str = "Restart the team now";
const MIXED: &str = "mixed";

pub(in crate::app) const RESTART_NOW: &str = "restart now";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct FlowAccountItem {
    pub(in crate::app) run: u64,
    pub(in crate::app) kind: Known,
    pub(in crate::app) index: u16,
}

#[derive(Debug)]
pub(in crate::app) struct FlowAccountNow {
    pub(in crate::app) run: u64,
    pub(in crate::app) cut: Vec<String>,
    pub(in crate::app) fresh: Vec<String>,
    pub(in crate::app) scroll: usize,
}

impl App {
    pub(in crate::app) fn flow_pills(&self, run: &Run) -> Vec<ui::AccountPill> {
        let pill =
            |kind: Known| ui::AccountPill { agent: kind.name().to_string(), account: self.flow_label(run, kind) };
        self.pill_kinds(run).into_iter().map(pill).collect()
    }

    fn pill_kinds(&self, run: &Run) -> Vec<Known> {
        self.team_kinds(run).into_iter().filter(|kind| !self.team_seats(run, *kind).is_empty()).collect()
    }

    fn flow_label(&self, run: &Run, kind: Known) -> String {
        match self.team_accounts(run, kind).as_slice() {
            [one] => self.config.account_label(kind.name(), one).to_string(),
            _ => MIXED.to_string(),
        }
    }

    pub(in crate::app) fn open_flow_account_menu(&mut self, run: u64, index: usize, at: Position) {
        let Some(kind) = self.runs.get(run).and_then(|r| self.pill_kinds(r).get(index).copied()) else { return };
        let revision = self.account_revision();
        let item = |index| FlowAccountItem { run, kind, index };
        let note = self.flow_account_blocker(run, kind).map(|_| MenuAction::FlowAccountNote(item(0)));
        let actions = self.account_actions(kind, |i| MenuAction::FlowAccount(item(i), revision), note);
        self.overlay = Some(Overlay::Menu { at, actions });
    }

    pub(in crate::app) fn flow_account_blocker(&self, run: u64, kind: Known) -> Option<String> {
        let Some(found) = self.runs.get(run) else { return Some("the run ended".to_string()) };
        if self.team_seats(found, kind).is_empty() {
            return Some(format!("no {} agent of this run is open", kind.name()));
        }
        let moving = self.team_moving(run);
        moving.then(|| "the team's conversations are moving".to_string())
    }

    pub(in crate::app) fn flow_account_label(&self, item: FlowAccountItem) -> String {
        let account = self.account_at(item.kind, item.index).unwrap_or_default();
        let current = self.runs.get(item.run).and_then(|run| self.team_account(run, item.kind));
        let mark = if current.as_deref() == Some(account.as_str()) { "✓" } else { " " };
        format!("{mark} {}", self.config.account_label(item.kind.name(), &account))
    }

    pub(in crate::app) fn flow_account_item(&mut self, item: FlowAccountItem, revision: (u64, u64)) {
        if revision != self.account_revision() || self.flow_account_blocker(item.run, item.kind).is_some() {
            return;
        }
        let Some(to) = self.account_at(item.kind, item.index) else { return };
        let (agent, label) = (item.kind.name(), self.config.account_label(item.kind.name(), &to).to_string());
        let toast = match self.ask_team_account(item.run, item.kind, &to) {
            Ok(Asked::Waiting) => {
                Toast::new(format!("the team restarts on {label} for {agent} once it is idle"), ui::ToastIcon::Check)
            }
            Ok(Asked::Cancelled) => Toast::new(format!("{agent} stays on {label}"), ui::ToastIcon::Check),
            Ok(Asked::Unchanged) => return,
            Err(why) => Toast::new(why, ui::ToastIcon::Bug),
        };
        self.messages.toast = Some(toast);
    }

    pub(in crate::app) fn cancel_flow_account(&mut self, run: u64) {
        if self.cancel_team_account(run) {
            let message = "the team's account change was cancelled";
            self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Check));
        }
    }

    pub(in crate::app) fn flow_account_now(&mut self, run: u64) {
        match self.team_plan(run) {
            Err(why) => self.messages.toast = Some(Toast::new(why, ui::ToastIcon::Bug)),
            Ok(plan) if plan.seats.cut.is_empty() && plan.seats.fresh.is_empty() => self.restart_team_now(run),
            Ok(plan) => {
                let dialog = FlowAccountNow { run, cut: plan.seats.cut, fresh: plan.seats.fresh, scroll: 0 };
                self.overlay = Some(Overlay::FlowAccountNow(Box::new(dialog)));
            }
        }
    }

    fn restart_team_now(&mut self, run: u64) {
        if self.team_moving(run) {
            let message = "the team's conversations are already moving";
            self.messages.toast = Some(Toast::new(message, ui::ToastIcon::Check));
            return;
        }
        let to = self.agents.restarts.team(run).map(|change| self.team_labels(change)).unwrap_or_default();
        let text = to.iter().map(|(agent, label)| format!("{label} for {agent}")).collect::<Vec<_>>().join(", ");
        self.messages.toast = Some(Toast::new(format!("restarting the team on {text}"), ui::ToastIcon::Check));
        self.restart_team_or_say(run);
    }

    pub(in crate::app) fn confirm_flow_account_now(&mut self) {
        let Some(Overlay::FlowAccountNow(dialog)) = self.overlay.take() else { return };
        match self.team_plan(dialog.run) {
            Err(why) => self.messages.toast = Some(Toast::new(why, ui::ToastIcon::Bug)),
            Ok(plan) if grew(&plan.seats.cut, &dialog.cut) || grew(&plan.seats.fresh, &dialog.fresh) => {
                let shown = FlowAccountNow { run: dialog.run, cut: plan.seats.cut, fresh: plan.seats.fresh, scroll: 0 };
                self.overlay = Some(Overlay::FlowAccountNow(Box::new(shown)));
            }
            Ok(_) => self.restart_team_now(dialog.run),
        }
    }

    pub(in crate::app) fn flow_account_now_key(&mut self, key: KeyEvent, area: Rect) {
        match key.code {
            KeyCode::Esc => self.overlay = None,
            KeyCode::Enter => self.confirm_flow_account_now(),
            KeyCode::Up => self.scroll_flow_account_now(-1, area),
            KeyCode::Down => self.scroll_flow_account_now(1, area),
            _ => {}
        }
    }

    pub(in crate::app) fn flow_account_now_mouse(&mut self, ev: MouseEvent, pos: Position, area: Rect) {
        if let Some(delta) = wheel(ev.kind) {
            self.scroll_flow_account_now(delta, area);
            return;
        }
        if ev.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let [submit, cancel] = ui::update_buttons(area, RESTART_NOW, ui::CANCEL_LABEL);
        if submit.contains(pos) {
            self.confirm_flow_account_now();
        } else if cancel.contains(pos) {
            self.overlay = None;
        }
    }

    fn scroll_flow_account_now(&mut self, delta: isize, area: Rect) {
        let Some(Overlay::FlowAccountNow(dialog)) = &mut self.overlay else { return };
        let lines = flow_account_notes(dialog, area).len();
        dialog.scroll = ui::update_scroll(area, lines, dialog.scroll.saturating_add_signed(delta));
    }

    pub(in crate::app) fn flow_account_now_view(&self, dialog: &FlowAccountNow, area: Rect) -> ui::Overlay {
        let notes = flow_account_notes(dialog, area);
        let scroll = ui::update_scroll(area, notes.len(), dialog.scroll);
        let run = self.runs.get(dialog.run);
        let place = run.and_then(|run| self.projects.workspace_index(run.workspace)).map(|at| self.place_name(at));
        let to = self.agents.restarts.team(dialog.run).map(|change| self.team_labels(change)).unwrap_or_default();
        let to: Vec<String> = to.iter().map(|(agent, label)| format!("{agent}: {label}")).collect();
        let message = format!(
            "Restart the team of {} on {} now? Each agent goes on in its own conversation where it can.",
            place.unwrap_or_default(),
            to.join(", ")
        );
        ui::Overlay::Update(ui::Update {
            title: TITLE,
            message,
            notes,
            scroll,
            note: None,
            submit: RESTART_NOW,
            extra: None,
            cancel: ui::CANCEL_LABEL,
        })
    }
}

fn grew(now: &[String], shown: &[String]) -> bool {
    now.iter().any(|role| !shown.contains(role))
}

fn flow_account_notes(dialog: &FlowAccountNow, area: Rect) -> Vec<Line<'static>> {
    wrap(turn_notes(&dialog.cut, &dialog.fresh, "restarting"), ui::update_notes(area).width)
}
