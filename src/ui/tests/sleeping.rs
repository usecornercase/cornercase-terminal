use ratatui::style::Modifier;

use super::splits::three;
use super::*;

const SCREEN: &[u8] = b"$ claude\r\n> fix the login form\r\n  done.\r\n> ";

fn asleep() -> PaneBand {
    PaneBand::Asleep("claude".into())
}

fn sleeping(band: PaneBand) -> View<'static> {
    View { tab: Some(TabView { bands: vec![Some(band)], ..single(screen(SCREEN)) }), ..view(&["~"]) }
}

#[test]
fn a_sleeping_pane_is_dimmed_under_its_band() {
    insta::assert_snapshot!(render(&sleeping(asleep())).backend());
}

const WIDE: u16 = 160;

fn wide_pane() -> Rect {
    layout(Rect::new(0, 0, WIDE, H), Widths::default()).pane
}

#[test]
fn a_sleeping_pane_in_a_split_keeps_its_place() {
    let tab = TabView { bands: vec![None, Some(asleep()), None], ..three(false) };
    insta::assert_snapshot!(render_sized(&View { tab: Some(tab), ..view(&["~"]) }, WIDE, H).backend());
}

#[test]
fn a_pane_whose_agent_did_not_resume_says_so_with_ok() {
    let pane = wide_pane();
    let (label, button) = not_resumed_notice(pane, "claude").expect("the notice fits");
    let t = render_sized(&sleeping(PaneBand::NotResumed("claude".into())), WIDE, H);

    assert_eq!(label.y, pane.y + pane.height / 2);
    assert_eq!(
        (row_text(&t, label), row_text(&t, button)),
        (" claude did not resume its conversation ".into(), " ok ".into())
    );
}

#[test]
fn the_band_says_the_agent_is_asleep_with_wake_in_the_middle_of_the_pane() {
    let pane = areas().pane;
    let (label, button) = asleep_notice(pane, "claude").expect("the notice fits");
    let t = render(&sleeping(asleep()));

    assert_eq!(label.y, pane.y + pane.height / 2);
    assert_eq!((row_text(&t, label), row_text(&t, button)), (" claude is asleep ".into(), " wake ".into()));
}

#[test]
fn the_screen_of_a_sleeping_pane_is_dim_and_shows_no_cursor_though_it_is_active() {
    let pane = areas().pane;
    let t = render(&sleeping(asleep()));

    let first = t.backend().buffer()[(pane.x, pane.y)].style();
    assert!(first.add_modifier.contains(Modifier::DIM), "{first:?}");
    assert!(!t.backend().cursor_visible());

    let awake = render(&View { tab: Some(single(screen(SCREEN))), ..view(&["~"]) });
    assert!(awake.backend().cursor_visible());
}

#[test]
fn wake_is_lit_under_the_mouse() {
    let (_, button) = asleep_notice(areas().pane, "claude").expect("the notice fits");
    let style = |hover| {
        let t = render(&View { hover, ..sleeping(asleep()) });
        t.backend().buffer()[(button.x + 1, button.y)].style()
    };

    let (lit, plain) = (style(Some(button.as_position())), style(None));
    assert_eq!((lit.fg, lit.bg), (Some(Color::Black), Some(Color::Gray)));
    assert_ne!(plain.bg, Some(Color::Gray));
}

#[test]
fn a_pane_too_narrow_for_the_band_has_none() {
    assert_eq!(asleep_notice(Rect::new(0, 0, 24, 5), "claude"), None);
    assert!(asleep_notice(Rect::new(0, 0, 25, 5), "claude").is_some());
}

#[rstest]
#[case::idle(Status::Idle)]
#[case::done(Status::Done)]
#[case::failed(Status::Failed)]
fn a_sleeping_tab_shows_the_moon_in_the_colour_of_its_status(#[case] status: Status) {
    let awake = TabEntry { status: Some(status), ..TabEntry::from("claude") };
    let sleeping = TabEntry { details: Details { asleep: true, ..Details::default() }, ..awake.clone() };

    let (moon, icon) = (sleeping.icon(Color::DarkGray, None), awake.icon(Color::DarkGray, None));
    assert_eq!((moon.content.as_ref(), moon.style), ("☾", icon.style));
    assert_ne!(icon.content.as_ref(), "☾");
}
