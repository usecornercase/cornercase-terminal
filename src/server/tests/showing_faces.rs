use super::a_bug::{Attached, hello};
use super::*;
use crate::bots::{folder, sample};

const QUICK: Duration = Duration::from_millis(1);

fn draw(server: &mut Server) {
    server.draw();
    server.deliver();
}

fn on_a_chat(truecolor: bool) -> Attached {
    let mut attached = Attached::new();
    let bots = attached.dir().join("bots");
    folder::create(&bots, &sample("prs", "PRs"), "").expect("create a bot");
    let hello = Hello { cols: 140, rows: 40, ..hello(HostTheme { truecolor, ..HostTheme::default() }) };
    let _window = attached.join_hello(hello);
    let server = &mut attached.server;
    server.app.set_bots_dir(&bots);
    server.area = Some(Rect::new(0, 0, 140, 40));
    let show = r#"{"command":"bot","args":{"action":"show","entry":{"bot":"prs"}}}"#;
    server.app.request(1, show, server.area, Instant::now());
    let answers = server.app.take_answers();
    assert!(answers.iter().any(|(_, answer)| answer.contains(r#""bot":"prs""#)), "{answers:?}");
    draw(server);
    server.app.fail_the_first_bot();
    attached
}

fn rests(attached: &mut Attached) -> bool {
    let server = &mut attached.server;
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        draw(server);
        if !server.app.faces_awake() {
            return true;
        }
        thread::sleep(QUICK);
    }
    false
}

#[test]
fn a_face_that_moves_is_drawn_thirty_times_a_second_and_then_no_more() {
    let mut attached = on_a_chat(true);
    draw(&mut attached.server);
    let now = attached.server.drawn.expect("a frame was drawn");
    let server = &attached.server;
    assert!(server.app.faces_awake());
    assert_eq!((server.due(now), server.due(now + FACE), server.next_frame(now)), (false, true, Some(FACE)));

    assert!(rests(&mut attached));
    let server = &attached.server;
    let now = server.drawn.expect("a frame was drawn");
    assert_eq!((server.due(now + FACE), server.due(now + TICK), server.next_frame(now)), (false, true, None));
}

#[test]
fn a_window_without_all_colours_draws_no_extra_frames() {
    let mut attached = on_a_chat(false);
    draw(&mut attached.server);
    let server = &attached.server;
    let now = server.drawn.expect("a frame was drawn");
    assert_eq!((server.due(now + FACE), server.next_frame(now)), (false, None));
}

#[test]
fn a_face_left_moving_by_a_window_that_closed_draws_no_extra_frames() {
    let mut attached = on_a_chat(true);
    draw(&mut attached.server);
    assert!(attached.server.app.faces_awake());
    let last = attached.server.clients.last().expect("the window").id;
    attached.server.remove(last);
    let server = &attached.server;
    let now = server.drawn.expect("a frame was drawn");
    assert_eq!(server.next_frame(now), None);
}
