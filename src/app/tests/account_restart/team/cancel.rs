use super::*;

#[test]
fn cancel_drops_the_change_and_nothing_restarts() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.works(coder);
    team.waits_for_personal();

    team.app().cancel_flow_account(RUN);
    team.turn_ends(coder);
    team.drive(later());

    assert_eq!(toast(&team.setup.app), Some("the team's account change was cancelled"));
    assert_eq!(team.setup.app.team_change_text(RUN), None);
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}

#[test]
fn a_run_that_ends_drops_its_change() {
    let mut team = Team::new(false);
    team.waits_for_personal();

    team.app().runs.clear();
    team.drive(later());

    assert_eq!(team.setup.app.team_change_text(RUN), None);
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}
