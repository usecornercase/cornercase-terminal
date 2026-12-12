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
