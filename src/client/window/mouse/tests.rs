use std::sync::mpsc;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent};

use super::*;

const MS: Duration = Duration::from_millis(1);

fn mouse(kind: MouseEventKind, column: u16) -> ClientMessage {
    ClientMessage::Event(Event::Mouse(MouseEvent { kind, column, row: 1, modifiers: KeyModifiers::NONE }))
}

fn moved(column: u16) -> ClientMessage {
    mouse(MouseEventKind::Moved, column)
}

fn key() -> ClientMessage {
    ClientMessage::Event(Event::Key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE)))
}

fn named(message: &ClientMessage) -> String {
    match message {
        ClientMessage::Event(Event::Mouse(mouse)) => {
            let name = match mouse.kind {
                MouseEventKind::Moved => "to",
                MouseEventKind::Drag(_) => "drag",
                MouseEventKind::ScrollUp => "up",
                _ => "button",
            };
            format!("{name} {}", mouse.column)
        }
        ClientMessage::Event(_) => "key".into(),
        ClientMessage::Shown => "shown".into(),
        _ => "other".into(),
    }
}

fn names(messages: &[ClientMessage]) -> Vec<String> {
    messages.iter().map(named).collect()
}

fn every_ms(messages: impl IntoIterator<Item = ClientMessage>) -> Vec<Vec<String>> {
    let (mut mouse, mut now) = (Mouse::default(), Instant::now());
    let mut sent = Vec::new();
    for message in messages {
        sent.push(names(&mouse.take(message, now)));
        now += MS;
    }
    sent.retain(|batch| !batch.is_empty());
    sent
}

#[test]
fn a_sweep_of_the_mouse_sends_where_it_is_now_and_then() {
    let sent = every_ms((0..=60).map(moved));

    assert_eq!(sent, [["to 0"], ["to 20"], ["to 40"], ["to 60"]]);
}

#[test]
fn every_step_of_the_wheel_or_of_a_drag_goes_many_at_a_time() {
    let wheel = (0..=20).map(|n| mouse(MouseEventKind::ScrollUp, n));
    let drag = (0..=20).map(|n| mouse(MouseEventKind::Drag(MouseButton::Left), n));

    for (steps, name) in [(every_ms(wheel), "up"), (every_ms(drag), "drag")] {
        let all: Vec<String> = (0..=20).map(|n| format!("{name} {n}")).collect();
        assert_eq!((steps.len(), steps.concat()), (2, all));
    }
}

#[test]
fn where_the_mouse_stops_is_sent_once_its_time_comes() {
    let (mut mouse, start) = (Mouse::default(), Instant::now());
    mouse.take(moved(1), start);
    let held = mouse.take(moved(2), start + MS * 5);

    assert_eq!((held.len(), mouse.wait(start + MS * 5)), (0, Some(MS * 15)));
    assert_eq!(mouse.due(start + MS * 19).len(), 0);
    assert_eq!(names(&mouse.due(start + MS * 20)), ["to 2"]);
    assert_eq!(mouse.wait(start + MS * 20), None);
}

#[test]
fn a_key_or_a_button_never_waits_and_goes_after_what_the_mouse_did_before() {
    let pressed = mouse(MouseEventKind::Down(MouseButton::Left), 3);
    let turned = mouse(MouseEventKind::ScrollUp, 3);

    let sent = every_ms([moved(1), moved(2), turned, moved(3), pressed, key()]);

    assert_eq!(sent, [vec!["to 1"], vec!["to 2", "up 3", "to 3", "button 3"], vec!["key"]]);
}

#[test]
fn what_the_terminal_answers_goes_ahead_of_a_mouse_that_waits() {
    let (mut mouse, now) = (Mouse::default(), Instant::now());
    mouse.take(moved(1), now);
    mouse.take(moved(2), now);

    assert_eq!(names(&mouse.take(ClientMessage::Shown, now)), ["shown"]);
    assert_eq!(names(&mouse.due(now + EVERY)), ["to 2"]);
}

#[test]
fn what_is_held_is_sent_before_the_link_is_let_go() {
    let (to, from) = mpsc::channel();
    for message in [key(), moved(1), moved(2)] {
        to.send(message).expect("a message");
    }
    drop(to);
    let mut sent = Vec::new();

    let ended = batched(&from, |batch| {
        sent.extend(names(batch));
        Ok(())
    });

    assert!(ended.is_ok());
    assert_eq!(sent, ["key", "to 1", "to 2"]);
}

#[test]
fn a_link_that_cannot_be_written_to_ends_it() {
    let (to, from) = mpsc::channel();
    to.send(key()).expect("a message");

    assert!(batched(&from, |_| Err(io::ErrorKind::BrokenPipe.into())).is_err());
}
