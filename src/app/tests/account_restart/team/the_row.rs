use super::*;

#[test]
fn the_flow_panel_shows_the_team_s_account_and_its_menu_marks_it() {
    let mut team = Team::new(false);
    let run = team.setup.app.runs.get(RUN).expect("the run").clone();
    assert_eq!(team.setup.app.flow_pills(&run), [ui::AccountPill { agent: "claude".into(), account: "work".into() }]);

    team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));

    assert_eq!(menu_labels(&team.setup.app), ["  System", "  personal", "✓ work", "manage accounts…"]);
    assert_eq!(menu_disabled(&team.setup.app), [false, false, false, false]);
    team.quit();
}

#[test]
fn a_seat_on_another_account_makes_the_team_mixed() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.setup.set_custom(coder);
    let run = team.setup.app.runs.get(RUN).expect("the run").clone();

    assert_eq!(team.setup.app.flow_pills(&run)[0].account, "mixed");
    team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
    assert!(menu_labels(&team.setup.app).iter().all(|label| !label.starts_with('✓')));
    team.quit();
}

#[test]
fn picking_an_account_waits_for_the_team_and_picking_its_own_again_cancels() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.works(coder);

    team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
    pick(team.app(), "  personal");
    assert_eq!(toast(&team.setup.app), Some("the team restarts on personal for claude once it is idle"));
    assert_eq!(team.setup.app.team_change_text(RUN), Some(("restarting claude on personal…".into(), false)));

    team.app().open_flow_account_menu(RUN, 0, Position::new(10, 3));
    pick(team.app(), "✓ work");
    assert_eq!(toast(&team.setup.app), Some("claude stays on work"));
    assert_eq!(team.setup.app.team_change_text(RUN), None);
    team.quit();
}
