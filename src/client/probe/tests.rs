#![cfg(unix)]

use std::os::unix::net::UnixStream;

use super::*;

#[test]
fn a_reply_queued_when_the_deadline_passes_never_reaches_a_pane() {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    theirs.write_all(b"\x1b_Gi=31;OK\x1b\\").expect("write the late reply");
    let probe = listen(&ours, Duration::ZERO);
    assert!(!probe.is_done());
    assert!(!readable(&ours, Duration::ZERO), "the late reply would reach a pane");
}

#[test]
fn a_key_held_down_does_not_keep_it_waiting_past_the_deadline() {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    let started = Instant::now();
    let held =
        thread::spawn(move || while started.elapsed() < DRAIN_LIMIT * 4 && theirs.write_all(&[b'x'; 4096]).is_ok() {});

    let probe = listen(&ours, DRAIN_QUIET);

    let took = started.elapsed();
    drop(ours);
    held.join().expect("the keys stop when nobody reads them");
    assert!(!probe.is_done() && took < DRAIN_LIMIT * 3, "it took {took:?}");
}

#[test]
fn a_silence_is_not_waited_for_past_the_limit() {
    let (ours, _theirs) = UnixStream::pair().expect("a socket pair");
    let started = Instant::now();

    hear_for(&ours, DRAIN_QUIET, DRAIN_LIMIT * 5, &mut ThemeProbe::default());

    assert!(started.elapsed() < DRAIN_LIMIT * 4);
}

#[test]
fn answers_that_come_right_after_the_deadline_count() {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    theirs.write_all(b"\x1b[?69;2$y\x1b[0n\x1b[?62;22c").expect("write the late answers");
    let mut probe = ThemeProbe::default();

    drain(&ours, &mut probe);

    assert!(probe.is_done());
    let (_, replies) = probe.finish();
    assert!(replies.status && replies.margins);
}

#[test]
fn a_probe_that_ends_on_its_marker_waits_for_nothing_more() {
    let (ours, mut theirs) = UnixStream::pair().expect("a socket pair");
    theirs.write_all(b"\x1bP>|ghostty 1.3.1\x1b\\\x1b[?62;22;52c").expect("write the replies");
    let started = Instant::now();

    let probe = listen(&ours, THEME_QUERY_TIMEOUT);

    assert!(probe.is_done() && started.elapsed() < DRAIN_QUIET);
}
