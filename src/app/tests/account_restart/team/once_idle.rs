use super::*;

#[test]
fn a_working_team_restarts_in_place_once_it_is_idle() {
    let mut team = Team::new(true);
    let (lead, coder) = (team.lead, team.coder);
    team.works(coder);
    let conversations = team.conversations(&[lead, coder]);
    team.waits_for_personal();

    team.drive(later());
    assert_eq!(team.generations(), [0, 0], "the coder still works");
    team.turn_ends(coder);
    team.drive(later());
    team.restarted();

    let app = &team.setup.app;
    for pane in [lead, coder] {
        assert_eq!(app.projects.pane_by(pane).and_then(|t| t.accounts().name(Known::Claude)), Some("personal"));
    }
    let launch = app.agents.launches.of_pane(lead).next().expect("the orchestrator's launch");
    assert_eq!(launch.after, [coder]);
    assert!(
        launch.prompt().is_some_and(|p| p.starts_with("Your team restarted on another account (claude: personal)"))
    );
    assert_eq!(toast(app), Some("the team restarted on personal for claude"));
    assert_eq!(app.team_change_text(RUN), None);
    let (app, rx) = (&mut team.setup.app, &team.setup.rx);
    wait_until("the coder resumes with its role's flags", || {
        drain(app, rx);
        app.refresh(Instant::now());
        screen(app).replace('\n', "").contains("restarted: --dangerously-skip-permissions --resume s")
    });
    team.moved_to_personal(&conversations);
    team.quit();
}

#[test]
fn an_orchestrator_without_a_conversation_starts_over_with_its_whole_brief() {
    let mut team = Team::new(false);
    let (lead, coder) = (team.lead, team.coder);
    team.talked(coder);
    team.waits_for_personal();

    team.drive(later());
    team.restarted();

    let launch = team.setup.app.agents.launches.of_pane(lead).next().expect("the orchestrator's launch");
    let prompt = launch.prompt().unwrap_or_default();
    assert!(prompt.contains("## Where the run stands"), "{prompt}");
    assert!(prompt.contains("restarted on another account (claude: personal) before you started"), "{prompt}");
    assert!(team.setup.app.agents.launches.of_pane(coder).next().is_some_and(|l| l.restart.is_some()));
    team.quit();
}

#[test]
fn a_conversation_in_the_way_leaves_the_whole_team_as_it_was() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.talked(coder);
    let files = team.setup.app.projects.pane_by(coder).and_then(|t| t.context.conversation_files());
    let (_, relative) = files.expect("the coder's conversation").remove(0);
    let theirs = team.setup.config.path().join("accounts/claude/personal").join(relative);
    std::fs::create_dir_all(theirs.parent().expect("its folder")).expect("its folder");
    std::fs::write(&theirs, "theirs\n").expect("their transcript");
    let at = Instant::now();
    let work = Sent { pane: coder, at, finished: false, failed: false, back: false };
    team.app().runs.run_mut(RUN).expect("the run").sent.push(work);
    team.waits_for_personal();

    team.drive(later());
    pump_until(&mut team.setup.app, &team.setup.rx, "the change ends", |app| app.team_change_text(RUN).is_none());

    assert_eq!(team.generations(), [0, 0]);
    assert_eq!(team.sent(), [(coder, false)], "the coder's work is still followed");
    assert!(toast(&team.setup.app).is_some_and(|t| t.starts_with("could not restart the team")));
    team.quit();
}

#[test]
fn an_account_folder_gone_from_disk_ends_the_change_with_why() {
    let mut team = Team::new(false);
    team.waits_for_personal();
    std::fs::remove_dir_all(team.setup.config.path().join("accounts/claude/personal")).expect("remove it");

    team.drive(later());

    assert_eq!(team.setup.app.team_change_text(RUN), None);
    let gone = "could not restart the team: the claude account `personal` is gone";
    assert_eq!(toast(&team.setup.app), Some(gone));
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}
