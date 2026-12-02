use super::*;

#[test]
fn a_send_or_a_key_to_the_team_is_refused_even_forced() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.works(coder);
    team.waits_for_personal();

    let send = wire::SendText {
        pane: Some(coder),
        text: Some("more".into()),
        enter: true,
        force: true,
        ..wire::SendText::default()
    };
    let refused = team.asked_from_lead(Command::Send(send));
    assert!(refused.contains("restarts on claude: personal once it is idle"), "{refused}");
    assert!(refused.contains("end your turn now"), "{refused}");
    let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
    assert!(team.asked_from_lead(Command::Keys(keys)).contains("so no key was pressed"));
    team.quit();
}

#[test]
fn a_key_to_a_seat_that_waits_for_an_answer_still_goes() {
    let mut team = Team::new(false);
    let coder = team.coder;
    team.coder_asks();
    team.waits_for_personal();

    let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
    let answer = team.asked_from_lead(Command::Keys(keys));

    assert!(!answer.contains("restarts on") && answer.contains(&coder.to_string()), "{answer}");
    team.quit();
}

#[test]
fn a_seat_s_shell_running_a_program_holds_the_change_and_refuses_now() {
    let mut team = Team::shaped(Shape { coder_runs: false, ..TALKING });
    let coder = team.coder;
    team.setup.runs_sleep(coder);
    team.waits_for_personal();

    team.drive(later());
    assert_eq!(team.generations(), [0, 0]);
    assert!(team.setup.app.team_change_text(RUN).is_some(), "the change still waits");

    team.ask(&serde_json::json!({"run": RUN, "accounts": {"claude": "personal"}, "now": true}));
    let answers = team.app().take_answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    let why = format!("the shell in pane {coder} cannot restart yet: stop sleep first");
    assert!(answers[0].1.contains(&why), "{answers:?}");
    assert_eq!(team.generations(), [0, 0], "nothing moved and nothing restarted");
    team.quit();
}

#[test]
fn a_key_to_a_seat_that_waits_for_an_answer_is_refused_once_the_conversations_move() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.coder_asks();
    team.waits_for_personal();
    team.app().restart_team(RUN).expect("the move starts");

    let keys = wire::Keys { pane: Some(coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
    let refused = team.asked_from_lead(Command::Keys(keys));

    assert!(refused.contains("as soon as its conversations have moved, so no key was pressed"), "{refused}");
    team.quit();
}

fn refused_send(team: &mut Team) -> String {
    let send =
        wire::SendText { pane: Some(team.coder), text: Some("more".into()), enter: true, ..wire::SendText::default() };
    team.asked_from_lead(Command::Send(send))
}

#[test]
fn a_cancelled_change_tells_an_orchestrator_whose_send_was_refused() {
    let mut team = Team::new(false);
    team.waits_for_personal();
    let refused = refused_send(&mut team);
    assert!(refused.contains("or that it did not restart"), "{refused}");

    team.app().cancel_flow_account(RUN);
    let notes = team.setup.app.agents.restarts.notes();
    assert_eq!(notes.len(), 1, "a note waits for the orchestrator");
    team.drive(later());

    assert!(team.setup.app.runs.waking(RUN), "the note went to pane {}", team.lead);
    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    team.quit();
}

fn more_to_coder(team: &Team) -> Command {
    Command::Send(wire::SendText {
        pane: Some(team.coder),
        text: Some("more".into()),
        enter: true,
        ..wire::SendText::default()
    })
}

#[test]
fn a_send_refused_to_someone_else_leaves_the_orchestrator_no_note() {
    let mut team = Team::new(false);
    team.waits_for_personal();
    let command = more_to_coder(&team);
    let refused = team.asked_by(None, command);
    assert!(refused[0].1.contains("nothing was sent"), "{refused:?}");

    team.app().cancel_flow_account(RUN);

    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    team.quit();
}

#[test]
fn refused_keys_from_the_orchestrator_are_remembered_too() {
    let mut team = Team::new(false);
    team.waits_for_personal();
    let keys = wire::Keys { pane: Some(team.coder), keys: vec!["Enter".into()], ..wire::Keys::default() };
    assert!(team.asked_from_lead(Command::Keys(keys)).contains("so no key was pressed"));

    team.app().cancel_flow_account(RUN);

    assert!(team.told_unchanged().contains("(the account change was cancelled in the window)"));
    team.quit();
}

#[test]
fn the_note_says_why_the_change_ended() {
    let mut team = Team::new(false);
    team.waits_for_personal();
    assert!(refused_send(&mut team).contains("nothing was sent"));
    assert_eq!(team.app().ask_team_account(RUN, Known::Claude, "work"), Ok(Asked::Cancelled));
    assert!(team.told_unchanged().contains("(the account change was cancelled)"));

    team.waits_for_personal();
    assert!(refused_send(&mut team).contains("nothing was sent"));
    let remove = serde_json::json!({"command": "account-remove", "args": {"provider": "claude", "name": "personal"}});
    team.app().request(8, &remove.to_string(), None, Instant::now());
    assert!(team.told_unchanged().contains("(its claude account personal was removed)"));
    team.quit();
}

#[test]
fn a_send_held_behind_a_draft_and_refused_on_its_release_is_remembered() {
    let mut team = Team::new(false);
    let coder = team.coder;
    type_text(team.app(), "half");
    let command = more_to_coder(&team);
    let lead = team.lead;
    assert_eq!(team.asked_by(Some(lead), command), Vec::new(), "the send waits behind the draft");
    team.waits_for_personal();

    send_key(team.app(), KeyCode::Enter, KeyModifiers::NONE);
    let mut answers = Vec::new();
    let (app, rx) = (&mut team.setup.app, &team.setup.rx);
    wait_until("the held send is let go", || {
        drain(app, rx);
        app.refresh(Instant::now());
        answers.extend(app.take_answers());
        !answers.is_empty()
    });
    assert!(answers[0].1.contains(&format!("so nothing was sent to pane {coder}")), "{answers:?}");
    team.app().cancel_flow_account(RUN);

    assert!(team.told_unchanged().contains("did not restart"));
    team.quit();
}

#[test]
fn a_cancelled_change_that_refused_nothing_tells_nobody() {
    let mut team = Team::new(false);
    team.waits_for_personal();

    team.app().cancel_flow_account(RUN);
    team.drive(later());

    assert_eq!(team.setup.app.agents.restarts.notes(), Vec::new());
    assert!(!team.setup.app.runs.waking(RUN));
    team.quit();
}

#[test]
fn the_orchestrator_is_not_woken_until_the_change_is_gone() {
    let mut team = Team::new(true);
    let coder = team.coder;
    team.waits_for_personal();
    let at = Instant::now();
    team.app().runs.run_mut(RUN).expect("the run").sent.push(Sent {
        pane: coder,
        at,
        finished: true,
        failed: false,
        back: false,
    });

    let now = later();
    team.app().agents.set_watched(Some(now));
    team.app().follow_sent_work(now);
    assert!(!team.setup.app.runs.waking(RUN));
    assert_eq!(team.setup.app.runs.get(RUN).map(Run::due), Some(vec![coder]));

    team.app().cancel_flow_account(RUN);
    team.app().agents.set_watched(Some(now));
    team.app().follow_sent_work(now);
    assert!(team.setup.app.runs.waking(RUN));
    team.quit();
}
