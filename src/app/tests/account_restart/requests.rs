use serde_json::{Value, json};

use super::*;

fn ask(app: &mut App, command: &Value) {
    send(app, command, 9);
}

fn send(app: &mut App, command: &Value, client: u64) {
    let request = json!({"contract": 1, "command": command["command"], "args": command["args"]});
    app.request(client, &request.to_string(), None, Instant::now());
}

fn answer(app: &mut App) -> Value {
    let answers = app.take_answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    serde_json::from_str(&answers[0].1).expect("json")
}

fn restart(account: Option<&str>, panes: &[u64]) -> Value {
    json!({"command": "account-restart", "args": {"provider": "claude", "account": account, "panes": panes}})
}

fn moving_codex() -> (Setup, FakeCodex, AppEvent) {
    let (mut setup, fake, _) = Setup::on_codex();
    let pane = setup.app.term().expect("the pane").id;
    let request =
        json!({"command": "account-restart", "args": {"provider": "codex", "account": "personal", "panes": [pane]}});
    for client in [9, 10] {
        send(&mut setup.app, &request, client);
    }
    assert_eq!(setup.app.take_answers(), Vec::new());
    let arrived = setup.moved();
    (setup, fake, arrived)
}

#[rstest::rstest]
#[case::removed(false)]
#[case::replaced(true)]
fn a_removed_codex_destination_never_becomes_system_for_either_caller(#[case] replace: bool) {
    let (mut setup, _fake, arrived) = moving_codex();
    let dest = setup.config.path().join("accounts/codex/personal");
    change_destination(&mut setup.app, "account-remove", "codex");
    if replace {
        change_destination(&mut setup.app, "account-add", "codex");
    }
    let AppEvent::Restarted(job) = &arrived else { panic!("expected single restart") };
    let retried = job.retry_transfer(&dest);
    assert_eq!(dest.is_dir(), replace);
    assert!(!dest.join("sessions").exists());
    retried.expect_err("the original job cannot write here");
    skipped_codex(&mut setup, arrived, "the codex account `personal` is gone");
    if replace {
        let pane = setup.app.term().expect("the pane").id;
        setup.app.restart_pane(pane, Known::Codex, "personal").expect("a new move");
        setup.restarted(pane);
        assert!(dest.join("sessions").is_dir());
    }
}

#[test]
fn label_changes_and_another_provider_losing_the_same_name_preserve_the_original_move() {
    let (mut setup, _fake, arrived) = moving_codex();
    change_destination(&mut setup.app, "account-add", "claude");
    change_destination(&mut setup.app, "account-remove", "claude");
    let args = json!({"provider": "codex", "account": "personal", "label": "Home"});
    send(&mut setup.app, &json!({"command": "account-rename", "args": args}), 8);
    assert!(answer(&mut setup.app)["ok"].is_object());
    let pane = setup.app.term().expect("the pane").id;
    setup.app.handle_event(arrived, AREA).expect("restart");
    let answers = setup.app.take_answers();
    assert_eq!(answers.len(), 2);
    for (_, text) in answers {
        let reply: Value = serde_json::from_str(&text).expect("reply");
        assert_eq!(reply["ok"]["restarted"], json!([pane]), "{reply}");
    }
    assert_eq!(setup.app.term().map(Term::generation), Some(1));
}

fn skipped_codex(setup: &mut Setup, arrived: AppEvent, reason: &str) {
    setup.app.handle_event(arrived, AREA).expect("the move's answer");
    let term = setup.app.term().expect("Codex pane");
    assert_eq!((term.generation(), term.account()), (0, Some("work")));
    assert!(setup.app.agents.launches.of_pane(term.id).next().is_none());
    let mut replies = setup.app.take_answers();
    replies.sort_by_key(|(client, _)| *client);
    assert_eq!(replies.iter().map(|(key, _)| *key).collect::<Vec<_>>(), [9, 10]);
    for (_, text) in replies {
        let reply: Value = serde_json::from_str(&text).expect("reply");
        assert_eq!(reply["ok"]["restarted"], json!([]));
        assert_eq!(reply["ok"]["skipped"].as_array().expect("skipped").len(), 1);
        assert!(reply["ok"]["skipped"][0]["why"].as_str().expect("reason").contains(reason));
    }
}

#[rstest::rstest]
#[case::withdrawn(None)]
#[case::replaced(Some(OTHER))]
#[case::different_account(Some(CHAT))]
fn joined_requests_skip_a_changed_codex_chat_in_the_same_process(#[case] id: Option<&str>) {
    let (mut setup, _fake, arrived) = moving_codex();
    let term = setup.app.term_mut().expect("the pane");
    term.resume = term.resume.take().zip(id).map(|(mut state, id)| {
        if id == CHAT {
            state.account = None;
        }
        state.conversation = id.into();
        state
    });
    skipped_codex(&mut setup, arrived, "Codex conversation");
}

#[test]
fn a_reader_switch_without_a_terminal_report_stops_the_worker_before_it_publishes() {
    let (mut setup, fake, arrived) = moving_codex();
    let AppEvent::Restarted(job) = &arrived else { panic!("expected single restart") };
    let pane = setup.app.term().expect("the pane");
    let process = pane.context.agent();
    let target = TempDir::new();
    setup.switch_chat(&fake, Some(OTHER));
    let term = setup.app.term().expect("the pane");
    assert_eq!(term.context.agent(), process);
    assert_eq!(term.emulator.codex_resume(), &context::CodexResume::Unknown);
    let error = job.retry_transfer(target.path()).expect_err("stale worker");
    assert!(error.to_string().contains("Codex conversation"));
    assert!(!target.path().join("sessions").exists());
    skipped_codex(&mut setup, arrived, "Codex conversation");
}

#[test]
fn a_changed_live_rollout_stops_the_move_even_while_the_saved_id_remains() {
    let (mut setup, _fake, arrived) = moving_codex();
    let term = setup.app.term_mut().expect("the pane");
    let (pid, since) = term.context.agent().expect("agent");
    term.context = context::Pane::watching(pid, Known::Codex, since);
    skipped_codex(&mut setup, arrived, "Codex conversation");
}

#[test]
#[cfg(target_os = "macos")]
fn a_conflicting_report_before_planning_keeps_the_rollout_out_of_the_other_account() {
    let (mut setup, fake, personal) = Setup::on_codex();
    let term = setup.app.term_mut().expect("the pane");
    let pid = term.agent_pid.expect("client pid");
    term.feed(&agents::codex::fake::registration(pid, &fake.script, OTHER));
    assert_eq!(term.emulator.codex_resume(), &context::CodexResume::Registered(OTHER.into()));
    let pane = term.id;
    let error = setup.app.restart_pane(pane, Known::Codex, "personal").expect_err("switched");
    assert!(error.contains("Codex conversation"));
    assert!(!personal.join("sessions/2026/10/05").join(fake.rollout.file_name().expect("name")).exists());
}

#[test]
#[cfg(target_os = "macos")]
fn a_signed_clear_stops_the_restart_before_the_next_watch() {
    let (mut setup, _fake, arrived) = moving_codex();
    let term = setup.app.term_mut().expect("the pane");
    let pid = term.agent_pid.expect("client pid");
    term.feed(&agents::codex::fake::clear_registration(pid));
    assert_eq!(term.emulator.codex_resume(), &context::CodexResume::Cleared);
    skipped_codex(&mut setup, arrived, "Codex conversation");
}

fn pane_of(app: &mut App, pane: u64) -> Value {
    ask(app, &json!({"command": "status", "args": {}}));
    let report = answer(app);
    let panes = &report["ok"]["projects"][0]["workspaces"][0]["tabs"][0]["panes"];
    panes.as_array().expect("panes").iter().find(|p| p["id"] == pane).cloned().expect("the pane")
}

#[test]
fn a_second_request_while_the_conversation_moves_joins_the_first() {
    let mut setup = Setup::new(FakeClaude::ANSWERING);
    let pane = setup.start_on("work");
    setup.add("personal");
    setup.known();
    setup.untouched(pane);

    ask(&mut setup.app, &restart(Some("personal"), &[pane]));
    let band = setup.app.pane_bands().get(&pane).cloned();
    assert_eq!(band, Some(ui::PaneBand::Resuming("restarting claude on personal".into())));
    ask(&mut setup.app, &restart(Some("personal"), &[pane]));
    setup.restarted(pane);

    let answers = setup.app.take_answers();
    assert_eq!(answers.len(), 2, "{answers:?}");
    for (_, text) in answers {
        let done: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(done["ok"]["restarted"], json!([pane]), "{done}");
    }
    assert_eq!(setup.app.projects.pane_by(pane).map(Term::generation), Some(1));
    setup.claude.signal("quit");
}

#[test]
fn a_request_to_another_account_while_the_conversation_moves_is_skipped() {
    let mut setup = Setup::new(FakeClaude::ANSWERING);
    let pane = setup.start_on("work");
    setup.add("personal");
    setup.add("home");
    setup.known();
    setup.untouched(pane);

    ask(&mut setup.app, &restart(Some("personal"), &[pane]));
    ask(&mut setup.app, &restart(Some("home"), &[pane]));
    let skipped = answer(&mut setup.app);
    assert_eq!(skipped["ok"]["skipped"][0]["pane"], json!(pane), "{skipped}");
    assert!(skipped["ok"]["skipped"][0]["why"].as_str().is_some_and(|why| why.contains("personal")), "{skipped}");
    setup.restarted(pane);

    assert_eq!(answer(&mut setup.app)["ok"]["restarted"], json!([pane]));
    let term = setup.app.projects.pane_by(pane).expect("the pane");
    assert_eq!(term.accounts().name(Known::Claude), Some("personal"));
    setup.claude.signal("quit");
}

#[test]
fn the_panes_on_another_account_restart_and_the_answer_comes_once_their_conversation_moved() {
    let mut setup = Setup::new(FakeClaude::ANSWERING);
    let pane = setup.start_on("work");
    setup.add("personal");
    setup.known();
    setup.untouched(pane);
    setup.app.config.active_accounts.insert("claude".into(), "personal".into());
    assert_eq!(pane_of(&mut setup.app, pane).get("account_restart"), None);

    ask(&mut setup.app, &restart(None, &[]));
    assert_eq!(setup.app.take_answers(), Vec::new());
    setup.restarted(pane);

    let done = answer(&mut setup.app);
    let expected = json!({"provider": "claude", "account": "personal", "restarted": [pane], "waiting": [],
        "skipped": []});
    assert_eq!(done["ok"], expected);
    let term = setup.app.projects.pane_by(pane).expect("the pane");
    assert_eq!(term.accounts().name(Known::Claude), Some("personal"));
    setup.claude.signal("quit");
}

#[test]
fn a_working_agent_is_answered_as_waiting_and_shows_it_in_status() {
    let (mut setup, pane, _home) = waiting::working();

    ask(&mut setup.app, &restart(Some("personal"), &[pane]));

    assert_eq!(answer(&mut setup.app)["ok"]["waiting"], json!([pane]));
    assert_eq!(pane_of(&mut setup.app, pane)["account_restart"], json!("waiting"));
}

#[test]
fn a_named_shell_at_its_prompt_starts_again_and_one_running_a_program_is_skipped_with_why() {
    let (mut setup, pane) = Setup::shell_beside_personal();

    ask(&mut setup.app, &restart(Some("personal"), &[pane, pane]));

    let done = answer(&mut setup.app);
    assert_eq!(done["ok"]["restarted"], json!([pane]), "{done}");
    assert_eq!(done["ok"]["skipped"], json!([]), "{done}");
    let term = setup.app.projects.pane_by(pane).expect("the pane");
    assert_eq!((term.generation(), term.accounts().name(Known::Claude)), (1, Some("personal")));

    setup.runs_sleep(pane);
    ask(&mut setup.app, &restart(Some("work"), &[pane]));

    let done = answer(&mut setup.app);
    assert_eq!(done["ok"]["skipped"], json!([{"pane": pane, "why": "stop sleep first"}]), "{done}");
    assert_eq!(setup.app.projects.pane_by(pane).map(Term::generation), Some(1));
}

#[test]
fn without_panes_an_agent_already_on_the_account_drops_its_waiting_restart() {
    let (mut setup, pane, _home) = waiting::working();
    setup.app.ask_restart(pane, Known::Claude, "personal").expect("it waits");

    ask(&mut setup.app, &restart(Some("work"), &[]));

    let done = answer(&mut setup.app);
    let why = format!("pane {pane} already uses that account, so its waiting restart was cancelled");
    assert_eq!(done["ok"]["skipped"], json!([{"pane": pane, "why": why}]), "{done}");
    assert_eq!(setup.app.restart_waiting(pane), None);
}

#[test]
fn without_panes_a_shell_is_left_alone() {
    let (mut setup, pane) = Setup::shell_beside_personal();

    ask(&mut setup.app, &restart(Some("personal"), &[]));

    assert_eq!(answer(&mut setup.app)["ok"]["restarted"], json!([]));
    assert_eq!(setup.app.projects.pane_by(pane).map(Term::generation), Some(0));
}

#[test]
fn unknown_panes_agents_and_accounts_are_refused() {
    let mut setup = Setup::new(FakeClaude::SILENT);
    setup.app.open_project(setup.project.path().to_path_buf(), AREA).expect("open the project");
    let code = |setup: &mut Setup, command: Value| {
        ask(&mut setup.app, &command);
        answer(&mut setup.app)["error"]["code"].clone()
    };

    assert_eq!(code(&mut setup, restart(None, &[u64::MAX])), json!("not-found"));
    assert_eq!(code(&mut setup, restart(Some("nobody"), &[])), json!("not-found"));
    let opencode = json!({"command": "account-restart", "args": {"provider": "opencode", "account": null,
        "panes": []}});
    assert_eq!(code(&mut setup, opencode), json!("malformed"));
}
