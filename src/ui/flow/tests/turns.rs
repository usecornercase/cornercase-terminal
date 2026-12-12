use super::panel::{NARROW, WIDE, at, drawn, full};
use super::*;

fn waiting_view() -> View {
    let mut view = full(false);
    view.team[1].state = State::Waits(Some(Status::Working));
    let flow = full_issue();
    let start = Instant::now();
    let progress = progress(&flow, &["coder", "reviewer", "coder"], start);
    let of = |role: &str| if role == "coder" { State::Waits(Some(Status::Working)) } else { working(role) };
    view.diagram = Diagram::plan(&flow, MUTED, false).live(&progress, of, Ending::default(), start);
    view
}

fn column(t: &Terminal<TestBackend>, (from, y): (u16, u16), text: &str) -> u16 {
    let buf = t.backend().buffer();
    let first = text.chars().next().expect("a text");
    (from..buf.area.width)
        .find(|&x| {
            buf[(x, y)].symbol().starts_with(first)
                && text.chars().enumerate().all(|(i, c)| {
                    let at = x + u16::try_from(i).expect("short");
                    at < buf.area.width && buf[(at, y)].symbol().starts_with(c)
                })
        })
        .expect("the text on the line")
}

#[test]
fn a_member_whose_command_waits_for_a_turn_says_so_in_yellow() {
    let view = waiting_view();
    let t = drawn(&view, WIDE);
    insta::assert_snapshot!("panel_waiting_for_room", t.backend());
    let words = at(&view, WIDE, "waiting");
    assert_eq!(cell(&t, words.x, words.y).fg, Color::Yellow);
    assert_eq!(cell(&t, column(&t, (0, words.y), "pane 5"), words.y).fg, MUTED);
    let branch = column(&t, (0, words.y), "fix/coder");
    assert_eq!(cell(&t, branch, words.y).fg, MUTED);
}

#[test]
fn its_box_says_so_in_yellow_and_keeps_the_heavy_border_while_it_works() {
    let view = waiting_view();
    let t = drawn(&view, WIDE);
    let (x, y) = find(&t, "┏━ coder").expect("a heavy box for the coder");
    let words = column(&t, (x, y + 1), "waiting");
    assert_eq!(cell(&t, words, y + 1).fg, Color::Yellow);
}

#[test]
fn a_narrow_panel_cuts_the_words_like_the_agent() {
    let t = drawn(&waiting_view(), NARROW);
    assert!(find(&t, "waiting").is_some());
    insta::assert_snapshot!("panel_waiting_for_room_narrow", t.backend());
}
