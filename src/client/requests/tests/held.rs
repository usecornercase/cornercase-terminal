use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::super::{Link, TOLD_WITHIN, tell_held};
use crate::control::Command;
use crate::control::heavy::{HeavyEnd, HeavyRequest};
use crate::os::socket::UnixStream;

#[test]
fn a_server_that_never_answers_an_end_does_not_hold_the_command_s_exit() {
    let (ours, theirs) = UnixStream::pair().expect("a socket pair");
    let (told, done) = mpsc::channel();
    thread::spawn(move || {
        let mut link = Link::socket(ours).expect("a link");
        tell_held(&mut link, "heavy", Command::Heavy(HeavyRequest::End(HeavyEnd { ok: true })));
        let _ = told.send(());
    });

    let returned = done.recv_timeout(TOLD_WITHIN + Duration::from_secs(10));

    assert!(returned.is_ok(), "tell_held waited past its limit");
    drop(theirs);
}
