use super::panel::{WIDE, drawn, full};
use super::*;
use crate::ui::AccountPill;

const TOP: Rect = Rect::new(0, 0, 48, 10);

fn pill(agent: &str, account: &str) -> AccountPill {
    AccountPill { agent: agent.into(), account: account.into() }
}

fn with_accounts(pills: &[AccountPill]) -> View {
    let mut view = full(false);
    view.heading.accounts = pills.to_vec();
    view
}

fn waiting(moving: bool) -> View {
    let mut view = with_accounts(&[pill("claude", "work")]);
    view.heading.change = Some("restarting claude on personal…".into());
    view.heading.moving = moving;
    view
}

fn hit_on(view: &View, area: Rect, text: &str) -> Option<Hit> {
    let (x, y) = find(&drawn(view, area), text).expect("on screen");
    hit(area, view, Position::new(x + 1, y))
}

#[rstest]
#[case::idle(with_accounts(&[pill("claude", "work"), pill("codex", "System")]), "accounts_idle")]
#[case::mixed(with_accounts(&[pill("claude", "mixed")]), "accounts_mixed")]
#[case::waiting(waiting(false), "accounts_waiting")]
#[case::moving(waiting(true), "accounts_moving")]
fn the_heading_shows_the_team_s_accounts_or_the_change_that_waits(#[case] view: View, #[case] name: &str) {
    insta::assert_snapshot!(name, drawn(&view, TOP).backend());
}

#[test]
fn a_narrow_panel_shortens_the_buttons_then_cuts_the_text() {
    let narrow = Rect::new(0, 0, 30, 10);
    let pills = with_accounts(&[pill("claude", "work"), pill("codex", "System")]);
    insta::assert_snapshot!("accounts_short", drawn(&pills, narrow).backend());
    insta::assert_snapshot!("accounts_cut", drawn(&waiting(false), narrow).backend());
}

#[test]
fn a_team_without_accounts_keeps_the_heading_as_it_was() {
    let view = full(false);
    let accounts = with_accounts(&[pill("claude", "work")]);
    assert_eq!(heading::height(&accounts, WIDE.width), heading::height(&view, WIDE.width) + 1);
    assert!(find(&drawn(&view, TOP), "claude:").is_none());
}

#[test]
fn each_account_button_is_a_hit_of_its_own() {
    let view = with_accounts(&[pill("claude", "work"), pill("codex", "System")]);
    assert_eq!(hit_on(&view, WIDE, "claude: work"), Some(Hit::Account(0)));
    assert_eq!(hit_on(&view, WIDE, "codex: System"), Some(Hit::Account(1)));
}

#[test]
fn the_buttons_stay_while_a_change_waits_so_another_account_can_be_picked() {
    let view = waiting(false);
    assert_eq!(heading::height(&view, WIDE.width), heading::height(&full(false), WIDE.width) + 2);
    assert_eq!(hit_on(&view, WIDE, "claude: work"), Some(Hit::Account(0)));
}

#[test]
fn the_buttons_start_where_the_heading_s_text_does() {
    let t = drawn(&with_accounts(&[pill("claude", "work")]), TOP);
    let (x, _) = find(&t, "claude: work").expect("the button");
    let (text, _) = find(&t, "web-shop").expect("the place");
    assert_eq!(x, text + 1, "only the button's own pad comes before its label");
}

#[test]
fn a_waiting_change_has_now_and_cancel_and_a_moving_one_only_cancel() {
    let view = waiting(false);
    assert_eq!(hit_on(&view, WIDE, " now "), Some(Hit::AccountNow));
    assert_eq!(hit_on(&view, WIDE, " cancel "), Some(Hit::AccountCancel));
    assert_eq!(hit_on(&waiting(true), WIDE, " cancel "), Some(Hit::AccountCancel));
    assert!(find(&drawn(&waiting(true), TOP), " now ").is_none());
}

#[test]
fn the_waiting_text_is_orange_and_a_hovered_button_lights() {
    let view = waiting(false);
    let t = drawn(&view, TOP);
    let (x, y) = find(&t, "restarting claude").expect("the change");
    assert_eq!(cell(&t, x, y).fg, WAITING_COLOR);
    let (x, y) = find(&t, " now ").expect("now");
    let mut lit = Terminal::new(TestBackend::new(TOP.right(), TOP.bottom())).expect("terminal");
    lit.draw(|f| draw(f, TOP, &view, Some(Position::new(x + 1, y)))).expect("draw");
    assert_eq!(cell(&lit, x + 1, y).bg, Color::Cyan);
    assert_eq!(cell(&t, x + 1, y).bg, Color::Reset);
}
