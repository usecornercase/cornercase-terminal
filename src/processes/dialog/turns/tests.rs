use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::processes::dialog::{Hit, Sort};

fn row(id: u64, place: &str, waiting: bool) -> TurnRow {
    TurnRow {
        id,
        text: place.into(),
        why: waiting.then(|| "1st in line".into()),
        place: place.into(),
        command: "sh -c sleep 5".into(),
        memory: 1 << 30,
        waiting,
        learned: false,
    }
}

fn listed() -> Dialog {
    let mut dialog = Dialog::new(1, Sort::Cpu);
    dialog.listed(Ok((Vec::new(), None)), false);
    dialog.turns_listed(vec![row(1, "shop › main › zsh", false), row(2, "/srv/api", true)]);
    dialog
}

fn enter(dialog: &mut Dialog) -> Action {
    dialog.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), 10)
}

#[test]
fn the_turns_come_first_in_their_order() {
    assert_eq!(listed().visible(), [Line::Turn(0), Line::Turn(1)]);
}

#[test]
fn the_filter_matches_a_turn_s_place_or_command() {
    let mut dialog = listed();
    dialog.paste("srv");
    assert_eq!(dialog.visible(), [Line::Turn(1)]);

    let mut dialog = listed();
    dialog.paste("SLEEP");
    assert_eq!(dialog.visible(), [Line::Turn(0), Line::Turn(1)]);
}

#[test]
fn start_now_and_enter_start_only_a_waiting_turn() {
    let mut dialog = listed();

    assert_eq!(dialog.click(Hit::StartNow(1)), Action::StartTurn(2));
    assert_eq!(dialog.click(Hit::StartNow(0)), Action::None);
    assert_eq!(enter(&mut dialog), Action::None);
    dialog.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), 10);
    assert_eq!(enter(&mut dialog), Action::StartTurn(2));
}

#[test]
fn forget_acts_only_on_a_turn_whose_figures_were_learned() {
    let mut dialog = Dialog::new(1, Sort::Cpu);
    dialog.listed(Ok((Vec::new(), None)), false);
    let learned = TurnRow { learned: true, ..row(1, "shop › main › zsh", false) };
    dialog.turns_listed(vec![learned, row(2, "/srv/api", true)]);

    assert_eq!(dialog.click(Hit::Forget(0)), Action::ForgetTurn(1));
    assert_eq!(dialog.click(Hit::Forget(1)), Action::None);
}
