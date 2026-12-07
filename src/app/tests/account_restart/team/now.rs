use super::*;

fn shown(app: &App) -> Option<(Vec<String>, Vec<String>)> {
    match &app.overlay {
        Some(Overlay::FlowAccountNow(dialog)) => Some((dialog.cut.clone(), dialog.fresh.clone())),
        _ => None,
    }
}

#[test]
fn now_with_a_working_coder_names_its_turn_and_restarts_once_confirmed() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.works(coder);
    team.waits_for_personal();

    team.app().flow_account_now(RUN);
    assert_eq!(shown(&team.setup.app), Some((vec!["coder".to_string()], Vec::new())));
    let ui::Overlay::Update(view) = overlay_shown(team.app(), AREA) else { panic!("the dialog") };
    assert_eq!(view.title, "Restart the team now");
    let notes: Vec<String> = view.notes.iter().map(ToString::to_string).collect();
    assert!(notes.join(" ").contains("coder is working: restarting cuts its turn."), "{notes:?}");
    team.app().confirm_flow_account_now();
    team.restarted();
    team.quit();
}

#[test]
fn a_turn_that_started_after_the_dialog_showed_asks_again() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.works(coder);
    team.waits_for_personal();
    team.confirm_an_empty_dialog();

    assert_eq!(shown(&team.setup.app), Some((vec!["coder".to_string()], Vec::new())));
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}

#[test]
fn now_with_nothing_cut_and_nothing_new_restarts_without_asking() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.talked(coder);
    team.waits_for_personal();

    team.app().flow_account_now(RUN);

    assert_eq!(shown(&team.setup.app), None);
    team.restarted();
    team.quit();
}
