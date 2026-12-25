use rstest::rstest;

use super::a_bug::{Attached, Client, hello};
use super::drawing::shown_pane;
use super::*;
use crate::protocol::ASK;
use crate::test_util::wait_until;

const SCREENS: usize = 30;
const LAST: &str = "029 14";
const NO_ANSWER_IS_LATE_YET: Duration = Duration::from_secs(60);

fn answering() -> Hello {
    Hello { answers: true, trip: Some(NO_ANSWER_IS_LATE_YET), ..hello(HostTheme::default()) }
}

fn print(attached: &mut Attached, pane: u64, number: usize) {
    let cell = |row: usize, x: usize| format!("\x1b[38;5;{}mx", 16 + (number * 31 + row * 7 + x) % 216);
    let cells = |row: usize| (0..50).map(|x| cell(row, x)).collect::<String>();
    let lines: Vec<_> = (0..15).map(|row| format!("\r\n\x1b[m{number:03} {row:02} {}", cells(row))).collect();
    let text = lines.concat().into_bytes();
    let _ = attached.server.handle(ServerEvent::App(AppEvent::Output(pane, 0, text.into())));
    attached.server.changed = true;
    attached.server.draw();
    attached.server.deliver();
}

fn flooded(hello: Hello) -> (Attached, Client) {
    let mut attached = Attached::new();
    let pane = shown_pane(&mut attached);
    let window = attached.join_hello(hello);
    (0..SCREENS).for_each(|number| print(&mut attached, pane, number));
    (attached, window)
}

fn everything(attached: &mut Attached, window: &mut Client) {
    attached.server.client_mut(window.id).expect("the window").write(END);
    attached.server.deliver();
    window.until("all of it arrives", |window| window.count(END) > 0);
}

const END: &[u8] = b"\x1b]0;the end\x07";

#[test]
fn a_window_that_has_not_shown_what_it_got_is_not_sent_more() {
    let (mut attached, mut window) = flooded(answering());

    everything(&mut attached, &mut window);

    assert!(window.raw.len() < 32 * 1024, "{} bytes", window.raw.len());
    assert!(!window.text().contains(LAST), "{}", window.text());
}

#[test]
fn it_gets_the_newest_screen_and_none_of_the_ones_in_between_once_it_has() {
    let (mut attached, mut window) = flooded(answering());
    everything(&mut attached, &mut window);
    let (before, mut answered) = (window.raw.len(), 0);

    wait_until("the newest screen shows", || {
        let asked = window.count(ASK);
        for _ in answered..asked {
            let _ = attached.server.handle(ServerEvent::Shown(window.id, Instant::now()));
        }
        answered = asked;
        attached.server.draw();
        attached.server.deliver();
        window.drain();
        window.text().contains(LAST)
    });

    assert!(window.raw.len() - before < 24 * 1024, "{} bytes", window.raw.len() - before);
}

#[test]
fn a_window_that_does_not_answer_is_never_held_back_nor_asked() {
    let (mut attached, mut window) = flooded(hello(HostTheme::default()));

    everything(&mut attached, &mut window);

    assert!(window.text().contains(LAST), "{}", window.text());
    assert_eq!(window.count(ASK), 0);
}

#[test]
fn a_slow_window_does_not_hold_back_the_others() {
    let mut attached = Attached::new();
    let pane = shown_pane(&mut attached);
    let mut slow = attached.join_hello(answering());
    let mut quick = attached.join_hello(hello(HostTheme::default()));
    (0..SCREENS).for_each(|number| print(&mut attached, pane, number));

    everything(&mut attached, &mut slow);

    quick.shows(LAST);
    assert!(!slow.text().contains(LAST), "{}", slow.text());
}

#[test]
fn while_it_waits_the_server_does_not_spin() {
    let (attached, _window) = flooded(answering());
    let now = Instant::now();

    let wait = attached.server.next_frame(now).expect("it looks again by itself");

    assert!(!attached.server.due(now) && wait > FRAME, "{wait:?}");
}

#[rstest]
#[case::beside_a_window(false)]
#[case::on_its_own(true)]
fn a_program_without_a_window_does_not_keep_the_server_awake(#[case] alone: bool) {
    let mut attached = Attached::new();
    let _program = attached.accept();
    if alone {
        attached.server.remove(1);
    }
    attached.server.draw();
    let now = Instant::now();

    let wait = attached.server.next_frame(now);

    assert!(!attached.server.due(now) && wait.is_none_or(|wait| wait > FRAME), "{wait:?}");
}

#[test]
fn a_draw_that_panics_is_not_tried_again_at_once() {
    let mut attached = Attached::new();

    attached.server.contain(Step::Draw, |server: &mut Server, _| -> ControlFlow<()> {
        server.clients.iter_mut().for_each(|client| client.behind = true);
        panic!("a bug while drawing")
    });

    let wait = attached.server.next_frame(Instant::now());
    assert!(wait.is_none_or(|wait| wait > FRAME), "{wait:?}");
}

#[test]
fn a_window_that_turns_out_to_answer_is_asked_from_then_on() {
    let mut attached = Attached::new();
    let mut late = attached.join_hello(hello(HostTheme::default()));
    let much = vec![b' '; 64 * 1024];

    let _ = attached.server.handle(ServerEvent::Shown(late.id, Instant::now()));
    attached.server.client_mut(late.id).expect("the window").write(&much);
    everything(&mut attached, &mut late);

    assert_eq!(late.count(ASK), 1);
}
