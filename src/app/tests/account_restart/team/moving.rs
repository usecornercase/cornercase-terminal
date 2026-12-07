use super::*;

fn moves(team: &mut Team) -> Option<u64> {
    let coder = team.coder;
    team.talked(coder);
    team.waits_for_personal();
    team.app().restart_team(RUN).expect("the move starts");
    team.setup.app.agents.restarts.team(RUN).and_then(|change| change.moving)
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
    let skipped = format!("but not everywhere: pane {coder}: the pane changed before it could restart");
    let shown = toast(&team.setup.app).unwrap_or_default();
    assert!(shown.starts_with("the team restarted on") && shown.contains(&skipped), "{shown}");
    assert_eq!(team.generations(), [1, 0]);
    team.quit();
}
