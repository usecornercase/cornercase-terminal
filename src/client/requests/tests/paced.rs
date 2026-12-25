use serde_json::json;

use super::*;

fn line(n: u64) -> String {
    serde_json::to_string(&Response::Ok(json!({ "n": n }))).expect("json")
}

#[test]
fn answers_each_time_the_server_asks_once_the_line_is_out() {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    let asks = |text: String| ServerMessage::Paced { bytes: text.into_bytes(), asks: 1 };
    let all = [ServerMessage::Response(line(1)), asks(line(2)), asks(String::new()), ServerMessage::Detached];
    for message in &all {
        protocol::send(&mut theirs, message).expect("a message");
    }
    let (mut heard, mut back) = (Vec::new(), Vec::new());

    let ended = follow_on(ours, &mut back, None, None, |value| {
        heard.push(value);
        Ok(false)
    });

    assert_eq!((ended.expect("it ended"), heard), (StreamEnd::Detached, vec![json!({ "n": 1 }), json!({ "n": 2 })]));
    let mut answers = Vec::new();
    protocol::shown(&mut answers, 2).expect("two answers");
    assert_eq!(back, answers);
}

fn asked_after(first: &Value) -> Option<ClientMessage> {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    let text = serde_json::to_string(&Response::Ok(first.clone())).expect("json");
    let server = thread::spawn(move || {
        protocol::recv::<ClientMessage>(&mut theirs).expect("the request");
        protocol::send(&mut theirs, &ServerMessage::Response(text)).expect("the first line");
        protocol::send(&mut theirs, &ServerMessage::Detached).expect("the end");
        protocol::recv::<ClientMessage>(&mut theirs).expect("the connection ends")
    });
    let surface = control::Command::Surface(control::Surface::default());
    let mut link = Link::socket(ours).expect("a link");
    let ended = follow_link(&mut link, "surface", surface, true, |_| Ok(false));
    drop(link);
    assert_eq!(ended.expect("it ended"), StreamEnd::Detached);
    server.join().expect("the fake server")
}

#[test]
fn tells_a_server_that_can_wait_for_it_and_no_other() {
    assert!(matches!(asked_after(&json!({ "revision": 1, "paced": true })), Some(ClientMessage::Shown)));
    assert!(asked_after(&json!({ "revision": 1 })).is_none());
}
