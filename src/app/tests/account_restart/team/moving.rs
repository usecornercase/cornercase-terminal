use super::*;

fn moves(team: &mut Team) -> Option<u64> {
    let coder = team.coder;
    team.talked(coder);
    team.waits_for_personal();
    team.app().restart_team(RUN).expect("the move starts");
    team.setup.app.agents.restarts.team(RUN).and_then(|change| change.moving)
}

#[test]
fn the_team_skips_a_changed_codex_chat_but_restarts_the_other_seat() {
    let (mut team, _fake) = codex_team();
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal", "codex": "personal"}, "now": true}));
    let arrived = team.moved();
    let coder = team.coder;
    team.app().projects.pane_by_mut(coder).expect("the coder").resume = None;
    team.app().handle_event(arrived, AREA).expect("the move's answer");
    let answers = one_answer(&mut team);
    let answer: serde_json::Value = serde_json::from_str(&answers[0].1).expect("json");
    let result = &answer["ok"];
    assert_eq!(result["skipped"][0]["pane"], coder, "{answer}");
    assert!(result["skipped"][0]["why"].as_str().expect("reason").contains("Codex conversation"));
    assert_eq!(result["restarted"], serde_json::json!([team.lead]));
    assert_eq!(team.generations(), [1, 0]);
    let toast = team.setup.app.messages.toast.as_ref().expect("skipped seat");
    assert_eq!(toast.icon, ui::ToastIcon::Warning);
    let why = format!("coder skipped (pane {coder}): Codex conversation changed");
    assert_eq!(toast.message, format!("{why}. Others restarted on personal for claude"));
    assert_eq!(result["accounts"], serde_json::json!({"claude": "personal", "codex": "personal"}));
    let launch = team.setup.app.agents.launches.of_pane(team.lead).next().expect("orchestrator");
    let note = launch.prompt().expect("account change note");
    assert!(note.starts_with("Your team restarted on another account (claude: personal)"), "{note}");
    team.quit();
}

fn codex_team() -> (Team, FakeCodex) {
    let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
    let root = team.setup.config.path().join("accounts");
    let work = accounts::add(&root, Known::Codex, "work", None).expect("work");
    accounts::add(&root, Known::Codex, "personal", None).expect("personal");
    team.app().relist_accounts();
    team.setup.watch_until("the coder has a shell", |app| app.term().is_some_and(Term::shell_in_foreground));
    let fake = team.setup.codex_here(&work);
    team.app().runs.run_mut(RUN).expect("the run").flow.roles[0].agent = "codex".into();
    (team, fake)
}

fn queue_codex(team: &mut Team) {
    let lead = team.lead;
    team.app().projects.pane_by_mut(lead).expect("lead").input_at = Some(Instant::now());
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"codex": "personal"}}));
    assert!(one_answer(team)[0].1.contains("waiting"));
    assert!(team.app().agents.restarts.team(RUN).is_some());
}

#[test]
fn a_role_without_a_saved_chat_when_asked_moves_its_chat_at_restart() {
    let (mut team, fake) = codex_team();
    team.setup.switch_chat(&fake, None);
    queue_codex(&mut team);
    team.setup.switch_chat(&fake, Some(OTHER));
    let files = team.conversations(&[team.coder]);
    team.drive(later());
    let arrived = team.moved();
    team.app().handle_event(arrived, AREA).expect("the move's answer");
    assert_eq!(team.generations(), [0, 1]);
    let target = team.setup.config.path().join("accounts/codex/personal");
    assert!(target.join(&files[0]).is_file());
    team.quit();
}

#[rstest::rstest]
#[case::known(false, Some(OTHER), false)]
#[case::restoring(true, Some(OTHER), false)]
#[case::withdrawn(true, None, false)]
#[case::restart_now(true, Some(OTHER), true)]
fn a_waiting_team_keeps_the_saved_chat(#[case] restoring: bool, #[case] next: Option<&str>, #[case] now: bool) {
    let (mut team, fake) = codex_team();
    let coder = team.coder;
    if restoring {
        let term = team.app().projects.pane_by_mut(coder).expect("the coder");
        term.resuming = Some(Instant::now() + Duration::from_secs(30));
        let (pid, since) = term.context.agent().expect("the restored process");
        term.context = context::Pane::watching(pid, Known::Codex, since);
        assert_eq!(term.resume.as_ref().map(|saved| saved.conversation.as_str()), Some(CHAT));
        assert!(term.conversation_files().is_none());
    }
    queue_codex(&mut team);
    if restoring {
        team.setup.watch_until("the saved chat is found", |app| {
            app.projects.pane_by(coder).is_some_and(|term| term.context.conversation() == Some(CHAT))
        });
    }
    let plan = team.app().team_plan(RUN).expect("the original chat can still move");
    assert_eq!(plan.seats.skipped, Vec::new());
    team.setup.switch_chat(&fake, next);
    if now {
        team.ask(&serde_json::json!({"run": RUN, "accounts": {"codex": "personal"}, "now": true}));
        assert!(one_answer(&mut team)[0].1.contains("Codex conversation"));
    } else {
        team.drive(later());
    }
    assert!(!team.app().team_moving(RUN));
    assert!(!team.setup.config.path().join("accounts/codex/personal/sessions").exists());
    assert_eq!(team.generations(), [0, 0]);
    assert!(toast(&team.setup.app).is_some_and(|text| text.contains("Codex conversation")));
    team.quit();
}

fn moving_with_a_request() -> Team {
    moving_shaped(TALKING)
}

fn moving_shaped(shape: Shape) -> Team {
    let mut team = Team::shaped(shape);
    let coder = team.coder;
    team.talked(coder);
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
    assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
    team
}

fn one_answer(team: &mut Team) -> Vec<(u64, String)> {
    let answers = team.app().take_answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    answers
}

#[test]
fn now_while_the_conversations_move_starts_no_second_move() {
    let mut team = Team::new(true);
    let job = moves(&mut team);
    assert!(job.is_some());
    team.confirm_an_empty_dialog();

    assert_eq!(team.setup.app.agents.restarts.team(RUN).and_then(|change| change.moving), job);
    assert_eq!(toast(&team.setup.app), Some("the team's conversations are already moving"));
    team.quit();
}

#[test]
fn a_now_request_is_answered_when_the_move_is_cancelled_and_nothing_restarts() {
    let mut team = moving_with_a_request();
    team.app().cancel_flow_account(RUN);

    let answers = one_answer(&mut team);
    assert!(answers[0].1.contains("cancelled in the window"), "{answers:?}");
    let arrived = team.moved();
    team.app().handle_event(arrived, AREA).expect("the move's answer");

    assert_eq!(team.generations(), [0, 0]);
    assert_eq!(team.app().take_answers(), Vec::new(), "no second answer");
    team.quit();
}

#[test]
fn replacing_one_destination_stops_the_whole_team_before_any_seat_restarts() {
    let (mut team, _fake) = codex_team();
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal", "codex": "personal"}, "now": true}));
    let arrived = team.moved();
    change_destination(team.app(), "account-remove", "codex");
    change_destination(team.app(), "account-add", "codex");
    team.app().handle_event(arrived, AREA).expect("the move's answer");

    let answers = one_answer(&mut team);
    assert_eq!(answers[0].0, 9);
    assert!(answers[0].1.contains("the codex account `personal` is gone"), "{answers:?}");
    assert_eq!(team.generations(), [0, 0]);
    for pane in [team.lead, team.coder] {
        assert!(team.setup.app.agents.launches.of_pane(pane).next().is_none());
    }
    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    assert!(!team.setup.config.path().join("accounts/codex/personal/sessions").exists());
    team.quit();
}

#[test]
fn an_account_removed_while_the_conversations_move_restarts_nothing() {
    let mut team = moving_with_a_request();
    let arrived = team.moved();
    let remove = serde_json::json!({"command": "account-remove", "args": {"provider": "claude", "name": "personal"}});
    team.app().request(8, &remove.to_string(), None, Instant::now());
    team.app().handle_event(arrived, AREA).expect("the move's answer");

    let answers: Vec<String> = team.app().take_answers().into_iter().filter(|(c, _)| *c == 9).map(|a| a.1).collect();
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert!(answers[0].contains("the claude account `personal` is gone"), "{answers:?}");
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}

#[test]
fn a_move_whose_every_seat_changed_meanwhile_restarts_nothing_and_says_so() {
    let (team, answers) = the_coder_exits_during_the_move(Shape { lead_agent: "codex", ..TALKING });
    let coder = team.coder;
    let why = format!("no agent of the team restarted: pane {coder}: the pane changed before it could restart");
    assert!(answers[0].1.contains(&why), "{answers:?}");
    assert!(toast(&team.setup.app).is_some_and(|t| t.starts_with("no agent of the team restarted")));
    assert_eq!(team.generations(), [0, 0]);
    team.quit();
}

#[test]
fn a_now_request_is_answered_when_the_run_ends() {
    let mut team = moving_with_a_request();

    team.app().runs.clear();
    team.app().forget_runs();

    let answers = one_answer(&mut team);
    assert!(answers[0].1.contains("the run ended"), "{answers:?}");
    team.quit();
}

fn agent_exits(team: &mut Team, pane: u64) {
    team.app().projects.pane_by_mut(pane).expect("the pane").write(b"\x03");
    team.setup.watch_until("the agent exits", |app| {
        app.projects.pane_by(pane).is_some_and(|term| term.agent_account().is_none())
    });
}

fn the_coder_exits_during_the_move(shape: Shape) -> (Team, Vec<(u64, String)>) {
    let mut team = moving_shaped(shape);
    let coder = team.coder;
    let arrived = team.moved();
    agent_exits(&mut team, coder);
    team.app().handle_event(arrived, AREA).expect("the move's answer");
    let answers = one_answer(&mut team);
    (team, answers)
}

#[test]
fn a_skipped_seat_is_not_reported_as_cut() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.works(coder);
    let answer = skipped_coder(&mut team);
    assert_eq!(answer["ok"]["cut"], serde_json::json!([]), "{answer}");
    team.quit();
}

#[test]
fn a_skipped_seat_is_not_reported_as_fresh() {
    let mut team = Team::new(true);
    let answer = skipped_coder(&mut team);
    assert_eq!(answer["ok"]["fresh"], serde_json::json!([]), "{answer}");
    team.quit();
}

fn skipped_coder(team: &mut Team) -> serde_json::Value {
    let coder = team.coder;
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
    assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
    let arrived = team.moved();
    agent_exits(team, coder);
    team.app().handle_event(arrived, AREA).expect("the move's answer");
    let answers = one_answer(team);
    let answer: serde_json::Value = serde_json::from_str(&answers[0].1).expect("json");
    assert_eq!(answer["ok"]["skipped"][0]["pane"], coder, "{answer}");
    answer
}

#[test]
fn a_move_that_restarts_nobody_tells_an_orchestrator_whose_send_was_refused() {
    let mut team = Team::shaped(Shape { lead_agent: "codex", ..TALKING });
    let coder = team.coder;
    team.talked(coder);
    team.waits_for_personal();
    let command = Command::Send(wire::SendText {
        pane: Some(coder),
        text: Some("more".into()),
        enter: true,
        ..wire::SendText::default()
    });
    assert!(team.asked_from_lead(command).contains("nothing was sent"));
    team.app().restart_team(RUN).expect("the move starts");
    let arrived = team.moved();
    agent_exits(&mut team, coder);
    team.app().handle_event(arrived, AREA).expect("the move's answer");

    let note = team.told_unchanged();
    assert!(note.starts_with("Your team did not restart on another account (no agent of the team restarted"), "{note}");
    team.quit();
}

#[test]
fn a_shell_that_starts_a_program_while_the_conversations_move_restarts_nobody() {
    let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
    let coder = team.coder;
    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
    assert_eq!(team.app().take_answers(), Vec::new(), "it waits for the move");
    let arrived = team.moved();
    team.app().projects.pane_by_mut(coder).expect("the coder").write(b"sleep 30\r");
    pump_until(&mut team.setup.app, &team.setup.rx, "sleep runs", |app| {
        app.projects.pane_by(coder).is_some_and(|term| term.program(&Config::default()).as_deref() == Some("sleep"))
    });
    team.app().handle_event(arrived, AREA).expect("the move's answer");

    let answers = one_answer(&mut team);
    let why = format!("the shell in pane {coder} cannot restart yet: stop sleep first");
    assert!(answers[0].1.contains(&why), "{answers:?}");
    assert_eq!(team.generations(), [0, 0], "the orchestrator did not restart");
    team.quit();
}

#[test]
fn a_restart_that_skips_a_seat_names_it() {
    let (team, answers) = the_coder_exits_during_the_move(TALKING);
    let coder = team.coder;
    let answer: serde_json::Value = serde_json::from_str(&answers[0].1).expect("json");
    let result = &answer["ok"];
    assert_eq!(result["state"], "restarted", "{answer}");
    assert_eq!(result["skipped"][0]["pane"], coder, "{answer}");
    let shown = toast(&team.setup.app).unwrap_or_default();
    assert!(shown.starts_with(&format!("coder skipped (pane {coder}): the pane changed")), "{shown}");
    assert_eq!(team.generations(), [1, 0]);
    team.quit();
}
