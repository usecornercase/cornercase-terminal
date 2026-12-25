use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::a_bug::Attached;
use super::*;
use crate::control::{Report, Response};
use crate::host::clipboard;

fn drawn_just_now(attached: &mut Attached) -> Instant {
    attached.server.draw();
    attached.server.drawn.expect("a frame was drawn")
}

pub(super) fn shown_pane(attached: &mut Attached) -> u64 {
    let server = &mut attached.server;
    server.app.request(1, r#"{"command":"status","args":{}}"#, server.area, Instant::now());
    let (_, text) = server.app.take_answers().pop().expect("an answer");
    let Ok(Response::Ok(value)) = serde_json::from_str(&text) else { panic!("status failed: {text}") };
    let report: Report = serde_json::from_value(value).expect("a report");
    report.projects[0].workspaces[0].tabs[0].panes[0].id
}

#[test]
fn output_nobody_can_see_draws_nothing() {
    let mut attached = Attached::new();
    let now = drawn_just_now(&mut attached);

    let _ = attached.server.handle(ServerEvent::App(AppEvent::Output(u64::MAX, 0, b"hidden".to_vec().into())));

    assert!(!attached.server.due(now));
}

#[test]
fn output_on_screen_draws_at_most_once_a_frame() {
    let mut attached = Attached::new();
    let pane = shown_pane(&mut attached);
    let now = drawn_just_now(&mut attached);
    attached.server.printed_at = Some(now);

    let _ = attached.server.handle(ServerEvent::App(AppEvent::Output(pane, 0, b"shown".to_vec().into())));

    let server = &attached.server;
    assert_eq!((server.due(now), server.due(now + FRAME), server.next_frame(now)), (false, true, Some(FRAME)));
}

#[test]
fn input_draws_at_once() {
    let mut attached = Attached::new();
    let now = drawn_just_now(&mut attached);
    let key = Event::Key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));

    let _ = attached.server.handle(ServerEvent::Message(1, ClientMessage::Event(key)));

    assert!(attached.server.due(now));
}

#[test]
fn a_key_does_not_hold_back_its_echo() {
    let mut attached = Attached::new();
    let pane = shown_pane(&mut attached);
    drawn_just_now(&mut attached);
    let key = Event::Key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    let _ = attached.server.handle(ServerEvent::Message(1, ClientMessage::Event(key)));
    attached.server.draw();

    let _ = attached.server.handle(ServerEvent::App(AppEvent::Output(pane, 0, b"a".to_vec().into())));

    assert!(attached.server.due(Instant::now()));
}

#[test]
fn a_quiet_server_still_draws_every_tick() {
    let mut attached = Attached::new();
    let now = drawn_just_now(&mut attached);

    assert_eq!((attached.server.due(now), attached.server.due(now + TICK)), (false, true));
}

#[test]
fn output_nobody_can_see_still_sends_what_it_copied() {
    let mut attached = Attached::new();
    let pane = shown_pane(&mut attached);
    let server = &mut attached.server;
    server.app.request(1, r#"{"command":"new-tab","args":{"focus":true}}"#, server.area, Instant::now());
    drawn_just_now(&mut attached);
    let copy = b"\x1b]52;c;aGVsbG8=\x07".to_vec();

    let _ = attached.server.handle(ServerEvent::App(AppEvent::Output(pane, 0, copy.into())));
    attached.server.flush();
    attached.server.deliver();

    assert!(!attached.server.app.shows(pane));
    attached.shows_frame(&clipboard::osc52("hello"));
}

#[test]
fn a_window_coming_back_into_focus_is_drawn_whole() {
    Attached::new().serve(Server::step, |client| {
        client.shows("More");
        client.type_line("echo pane-\"\"output");
        client.shows("pane-output");
        client.lose_the_screen();
        assert!(!client.text().contains("pane-output"));
        client.input(Event::FocusLost);
        client.input(Event::FocusGained);
        client.shows("More");
        client.shows("pane-output");
    });
}

#[test]
fn a_settled_session_is_still_saved() {
    let mut attached = Attached::new();
    let session = attached.server.session.clone();
    std::fs::remove_file(&session).expect("forget the saved session");
    attached.server.saver = Saver::new(session.clone(), None);
    let t0 = Instant::now();

    attached.server.save(t0);
    attached.server.save(t0 + SAVE_EVERY / 2);
    attached.server.save(t0 + persist::SETTLE + SAVE_EVERY);

    assert!(session.exists(), "the session settles and is written");
}
