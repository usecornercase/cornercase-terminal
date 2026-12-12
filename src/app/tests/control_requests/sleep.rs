#![cfg(unix)]

use super::super::agent_sleep::{asleep, off_screen, put_to_sleep};
use super::super::close_agent::running;
use super::*;

#[test]
fn an_idle_agent_off_screen_sleeps_and_status_says_so() {
    let (mut app, rx, _dirs, pane) = off_screen();

    request_json(&mut app, "agents-sleep", &json!({"panes": [pane]}));
    let mut reply = None;
    wait_until("the agent sleeps", || {
        drain(&mut app, &rx);
        reply = app.take_answers().into_iter().next().map(|(_, text)| text);
        reply.is_some()
    });
    let slept = reply_of(&reply.expect("an answer")).expect("it sleeps");
    let status = ok(&mut app, "status", &json!({}));

    assert_eq!(slept, json!({"asleep": [pane], "skipped": []}));
    let panes = status["projects"][0]["workspaces"][0]["tabs"][0]["panes"].clone();
    assert_eq!(panes[0]["asleep"], json!(true), "{panes}");
    assert_eq!(panes[0]["status"], json!("idle"));
}

#[test]
fn one_named_pane_that_cannot_sleep_is_refused_with_why() {
    let (mut app, rx, _dirs) = app_with(1);
    let shell = app.projects[0].workspaces[0].tabs[0].panes[0].id;

    let refused = asked(&mut app, &rx, "agents-sleep", &json!({"panes": [shell]})).expect_err("refused");

    assert_eq!(
        (refused.code.as_str(), refused.message.as_str()),
        ("conflict", format!("pane {shell}: runs no agent").as_str())
    );
}

#[test]
fn an_unknown_pane_is_not_found() {
    let (mut app, _rx, _dirs) = app_with(1);

    assert_eq!(refused(&mut app, "agents-sleep", &json!({"panes": [999]})).code, "not-found");
    assert_eq!(refused(&mut app, "agents-wake", &json!({"panes": [999]})).code, "not-found");
}

#[test]
fn wake_answers_once_the_wake_has_started() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);

    let woken = ok(&mut app, "agents-wake", &json!({"panes": [pane]}));

    assert_eq!(woken, json!({"waking": [pane], "skipped": []}));
    assert!(running(&app, pane));
}

#[test]
fn waking_an_awake_agent_is_refused() {
    let (mut app, _rx, _dirs, pane) = off_screen();

    let refused = refused(&mut app, "agents-wake", &json!({"panes": [pane]}));

    assert_eq!(
        (refused.code.as_str(), refused.message.as_str()),
        ("conflict", format!("pane {pane}: is not asleep").as_str())
    );
}

#[test]
fn keys_to_a_sleeping_agent_are_refused() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);

    let message = error(now(&mut app, None, press_keys(pane, &["x"])));

    assert!(message.contains("is asleep"), "{message}");
    assert!(asleep(&app, pane));
}

#[test]
fn a_send_wakes_the_agent_and_holds_the_message() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);

    ask(&mut app, None, send_text(pane, "hello", true, false));

    assert!(!asleep(&app, pane));
    assert!(running(&app, pane));
    assert_eq!(app.held_sends(pane), 1_usize);
}

#[test]
fn the_window_of_a_sleeping_pane_takes_no_typing_and_wakes_it() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);

    let refused = refused(&mut app, "input", &json!({"pane": pane, "events": [{"text": "x"}]}));

    assert_eq!(refused.code, "busy");
    assert!(!asleep(&app, pane));
}

#[test]
fn a_send_held_for_a_wake_that_fails_is_answered_with_why() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);
    request_json(&mut app, "send", &json!({"pane": pane, "text": "hello", "enter": true, "wait": true}));
    assert_eq!(app.take_answers(), Vec::new());

    app.agents.launches = launches::Launches::default();
    app.sleep_round(Instant::now() + Duration::from_secs(600));

    let answers = app.take_answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    let refused = reply_of(&answers[0].1).expect_err("refused");
    assert!(refused.message.contains("did not resume"), "{}", refused.message);
}

#[test]
fn a_send_to_the_tab_of_a_waking_agent_goes_to_the_agent_and_not_the_shell_beside_it() {
    let (mut app, rx, _dirs, pane) = off_screen();
    put_to_sleep(&mut app, &rx, pane);
    let shell = done(Response::Ok(ok(&mut app, "split", &json!({"pane": pane})))).ids.pane.expect("the new pane");
    let tab = &mut app.projects[0].workspaces[0].tabs[0];
    tab.active = tab.index_of(shell).expect("the shell's place");
    let tab = tab.id;
    ok(&mut app, "agents-wake", &json!({"panes": [pane]}));

    let send = wire::SendText { tab: Some(tab), text: Some("fix the tests".into()), enter: true, ..Default::default() };
    ask(&mut app, None, Command::Send(send));

    assert_eq!(app.projects[0].workspaces[0].tabs[0].pane().map(|term| term.id), Some(shell));
    assert_eq!((app.held_sends(pane), app.held_sends(shell)), (1, 0));
}

fn pastes(agent: &Agent) -> usize {
    std::fs::read_to_string(agent.fake.dir().join("pastes")).map_or(0, |text| text.lines().count())
}

fn sleeps_off_screen(agent: &mut Agent, pane: u64) {
    ask(&mut agent.app, None, new_tab(None));
    let _ = agent.app.take_answers();
    let workspace = &mut agent.app.projects[0].workspaces[0];
    workspace.active = workspace.tabs.len() - 1;
    request_json(&mut agent.app, "agents-sleep", &json!({"panes": [pane]}));
    agent.refreshing("it sleeps", |app| app.projects.pane_by(pane).is_some_and(Term::asleep));
    let _ = agent.app.take_answers();
}

#[test]
fn sends_to_a_sleeping_agent_wake_it_and_each_goes_once_in_its_conversation() {
    let mut agent = Agent::new();
    let id = agent.start(Some("first"));
    agent.refreshing("the agent works", |app| pane(app, id).agent.status() == Some(activity::Status::Working));
    agent.finish();
    agent.refreshing("the turn is over and the conversation known", |app| {
        pane(app, id).resume.is_some() && pane(app, id).agent.status() != Some(activity::Status::Working)
    });
    let first = pastes(&agent);
    let conversation = pane(&agent.app, id).resume.clone().expect("its conversation");
    sleeps_off_screen(&mut agent, id);
    assert_eq!(pane(&agent.app, id).resume.as_ref(), Some(&conversation));

    ask(&mut agent.app, None, send_text(id, "hello", true, false));
    let force =
        wire::SendText { pane: Some(id), text: Some("again".into()), enter: true, force: true, ..Default::default() };
    ask(&mut agent.app, None, Command::Send(force));
    let fake = agent.fake.dir().to_path_buf();
    let count = move || std::fs::read_to_string(fake.join("pastes")).map_or(0, |text| text.lines().count());
    agent.refreshing("the first message arrives", |_| count() > first);
    agent.finish();
    agent.refreshing("the second message arrives", |_| count() > first + 1);
    agent.finish();
    agent.refreshing("the turn is over", |app| pane(app, id).agent.status() != Some(activity::Status::Working));

    assert_eq!(pastes(&agent), first + 2);
    assert!(!agent.app.agents.sleeps.waking(id));
}

#[test]
fn an_agent_with_a_message_on_its_way_stays_awake() {
    let (mut app, rx, _dirs, pane) = off_screen();
    ask(&mut app, None, send_text(pane, "hello", true, false));
    let _ = app.take_answers();
    assert!(app.held_sends(pane) > 0 || app.sends_to(pane) || app.sending(pane), "the message waits");

    let refused = asked(&mut app, &rx, "agents-sleep", &json!({"panes": [pane]})).expect_err("refused");

    assert_eq!(refused.message, format!("pane {pane}: a message is on its way to it"));
    assert!(!asleep(&app, pane));
}

#[test]
fn an_agent_in_front_whose_status_cannot_be_read_stays_awake() {
    let (mut app, rx, dirs) = app_with(1);
    let bin = TempDir::new();
    let claude = crate::test_util::fake_program(bin.path(), "claude");
    std::fs::write(claude.with_extension("hold"), "").expect("hold");
    app.config.agent_commands.insert("claude".into(), claude.display().to_string());
    let pane = app.projects[0].workspaces[0].tabs[0].panes[0].id;
    let line = format!("{}\n", claude.display());
    assert!(app.projects.pane_by_mut(pane).expect("the pane").write(line.as_bytes()));
    wait_until("claude is in front", || {
        app.projects.pane_by(pane).is_some_and(|term| term.foreground_pid() != term.shell_pid())
    });
    ask(&mut app, None, new_tab(None));
    let _ = (app.take_answers(), &dirs);

    let refused = asked(&mut app, &rx, "agents-sleep", &json!({"panes": [pane]})).expect_err("refused");

    assert_eq!(refused.message, format!("pane {pane}: cornercase cannot read its status"));
    let _ = std::fs::remove_file(claude.with_extension("hold"));
}
