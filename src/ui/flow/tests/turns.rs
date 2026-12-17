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

#[rstest]
#[case::while_it_waits(State::Waits(Some(Status::Working)), "waiting for room", false)]
#[case::while_it_works(State::Agent(Some(Status::Working)), "claude", true)]
#[case::once_it_exited(State::Exited, "exited", false)]
fn its_box_names_the_persona_only_while_the_agent_works(
    #[case] state: State,
    #[case] words: &str,
    #[case] tagged: bool,
) {
    let mut flow = full_issue();
    let coder = flow.roles.iter_mut().find(|role| role.name == "coder").expect("a coder");
    coder.persona = Some("reviewer".into());
    let start = Instant::now();
    let progress = progress(&flow, &["coder"], start);
    let of = |role: &str| if role == "coder" { state } else { working(role) };
    let t = render(&Diagram::plan(&flow, MUTED, false).live(&progress, of, Ending::default(), start), 140);
    let (_, y) = find(&t, "━ coder").or_else(|| find(&t, "─ coder")).expect("the coder's box");
    let line = (0..t.backend().buffer().area.width).map(|x| cell(&t, x, y + 1).symbol()).collect::<String>();
    assert!(line.contains(words), "{line}");
    assert_eq!(line.contains(" · reviewer"), tagged, "{line}");
}

#[test]
fn a_box_with_short_names_still_has_room_for_the_whole_words() {
    let flow = full_issue();
    let start = Instant::now();
    let progress = progress(&flow, &["coder"], start);
    let of = |role: &str| if role == "coder" { State::Waits(Some(Status::Working)) } else { working(role) };
    let mut d = Diagram::plan(&flow, MUTED, false).live(&progress, of, Ending::default(), start);
    for node in d.stages.iter_mut().flatten().chain([&mut d.orchestrator]) {
        node.role = node.role.chars().take(3).collect();
        node.text = "claude".into();
    }
    let t = render(&d, 120);
    assert!(find(&t, "waiting for room").is_some());
}
