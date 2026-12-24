use std::path::PathBuf;

use super::*;

#[test]
fn an_input_thread_that_unwinds_tells_the_window_it_ended() {
    let (tx, rx) = mpsc::channel();
    crate::panics::contain(|| {
        let _ended = InputEnd(tx);
        panic!("an input thread bug");
    });
    assert!(matches!(rx.try_recv(), Ok(Incoming::InputEnded)));
}

mod restart {
    use super::*;

    fn restart() -> Received {
        Received::Message(ServerMessage::Restart(PathBuf::from("/tmp/not-cornercase")))
    }

    #[test]
    fn starts_this_binary_again_and_never_the_path_the_server_sends() {
        assert!(matches!(next(restart(), false), Ok(Next::End(Ending::Restart))));
    }

    #[test]
    fn reconnects_to_a_remote_server() {
        assert!(matches!(next(restart(), true), Ok(Next::Reconnect)));
    }
}

mod connection {
    use super::*;

    #[test]
    fn a_local_server_that_goes_away_ends_the_window() {
        assert!(matches!(next(Received::Ended, false), Ok(Next::End(Ending::Detached))));
    }

    #[test]
    fn a_remote_one_is_reconnected() {
        assert!(matches!(next(Received::Ended, true), Ok(Next::Reconnect)));
    }

    #[test]
    fn quit_ends_a_remote_window_too() {
        assert!(matches!(next(Received::Message(ServerMessage::Detached), true), Ok(Next::End(Ending::Detached))));
    }

    #[test]
    fn a_rejection_is_never_retried() {
        assert!(next(Received::Message(ServerMessage::Rejected("no".into())), true).is_err());
    }
}

mod first_trip {
    use super::*;
    use crate::machines;

    const TRIP: Option<Duration> = Some(Duration::from_millis(80));

    #[test]
    fn a_server_beside_the_terminal_is_told_how_far_it_is() {
        assert_eq!(trip_to(&Target::Local, TRIP), TRIP);
    }

    #[test]
    fn a_server_reached_through_ssh_is_not_told_what_only_the_near_half_took() {
        let there = Target::Remote(machines::machine("x", "devbox").remote());

        assert_eq!(trip_to(&there, TRIP), None);
    }
}

mod sound {
    use super::*;
    use crate::host::sound::Kind;

    fn sound() -> Received {
        Received::Message(ServerMessage::Sound(Cue { kind: Kind::Finished, path: String::new() }))
    }

    #[test]
    fn plays_without_ending_a_local_window() {
        assert!(matches!(next(sound(), false), Ok(Next::Sound(cue)) if cue.kind == Kind::Finished));
    }

    #[test]
    fn plays_without_ending_a_remote_window() {
        assert!(matches!(next(sound(), true), Ok(Next::Sound(_))));
    }
}

mod tunnelling {
    use super::*;
    use crate::protocol::TunnelOrder;

    #[test]
    fn a_tunnel_order_reaches_the_window_without_ending_it() {
        let order = Received::Message(ServerMessage::Tunnel(TunnelOrder::Open(5173)));

        assert!(matches!(next(order, true), Ok(Next::Tunnel(TunnelOrder::Open(5173)))));
    }
}

mod opening {
    use super::*;
    use crate::host::open::{Open, Opener};

    fn open() -> Received {
        Received::Message(ServerMessage::Open(Open { opener: Opener::Vscode, path: "/work".into(), line: None }))
    }

    #[test]
    fn opens_without_ending_a_local_window() {
        assert!(matches!(next(open(), false), Ok(Next::Open(order)) if order.opener == Opener::Vscode));
    }

    #[test]
    fn opens_without_ending_a_remote_window() {
        assert!(matches!(next(open(), true), Ok(Next::Open(_))));
    }

    fn link() -> Received {
        Received::Message(ServerMessage::Link(crate::host::open::Link { url: "https://example.com".into() }))
    }

    #[test]
    fn a_link_reaches_a_local_or_a_remote_window_without_ending_it() {
        assert!(matches!(next(link(), false), Ok(Next::Link(link)) if link.url == "https://example.com"));
        assert!(matches!(next(link(), true), Ok(Next::Link(_))));
    }
}

mod reconnecting {
    use super::*;

    #[test]
    fn a_link_that_showed_the_screen_reconnects_at_once() {
        let mut retries = Retries::default();
        retries.linked();
        retries.showed();

        assert_eq!(retries.lost(), Duration::ZERO);
    }

    #[test]
    fn a_link_that_ends_before_its_first_frame_waits_longer_each_time() {
        let mut retries = Retries::default();
        let waits: Vec<Duration> = (0..3)
            .map(|_| {
                retries.linked();
                retries.lost()
            })
            .collect();

        assert_eq!(waits, [SECOND, SECOND * 2, SECOND * 4]);
    }

    #[test]
    fn failed_attempts_and_early_ends_add_up() {
        let mut retries = Retries::default();
        retries.linked();
        retries.showed();
        retries.lost();
        retries.failed();
        retries.linked();

        assert_eq!(retries.lost(), SECOND * 2);
    }

    #[test]
    fn counts_down_in_whole_seconds() {
        assert_eq!(seconds(Duration::from_millis(3400)), 4);
        assert_eq!(seconds(Duration::ZERO), 0);
        assert_eq!(until_next_second(Duration::from_millis(3400)), Duration::from_millis(400));
        assert_eq!(until_next_second(Duration::from_secs(3)), SECOND);
    }
}

#[cfg(windows)]
mod console {
    use rstest::rstest;
    use windows_sys::Win32::System::Console::{
        CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    };

    use super::imp::{Size, ctrl_incoming};
    use super::*;

    #[rstest]
    #[case::ctrl_c_sent_by_another_program(CTRL_C_EVENT)]
    #[case::ctrl_break(CTRL_BREAK_EVENT)]
    #[case::the_window_closed(CTRL_CLOSE_EVENT)]
    #[case::logging_off(CTRL_LOGOFF_EVENT)]
    #[case::shutting_down(CTRL_SHUTDOWN_EVENT)]
    fn a_console_signal_ends_the_window_as_a_unix_signal_does(#[case] event: u32) {
        assert!(matches!(ctrl_incoming(event), Some(Incoming::Signal)));
    }

    #[rstest]
    #[case::unused(3)]
    #[case::unknown(7)]
    fn other_console_events_are_left_to_the_next_handler(#[case] event: u32) {
        assert!(ctrl_incoming(event).is_none());
    }

    #[test]
    fn a_new_size_is_a_resize_once() {
        let mut size = Size(Some((80, 24)));
        assert_eq!(size.changed(Some((80, 24))), None);
        assert_eq!(size.changed(Some((100, 30))), Some(Event::Resize(100, 30)));
        assert_eq!(size.changed(Some((100, 30))), None);
    }

    #[test]
    fn a_size_that_cannot_be_read_keeps_the_last_one() {
        let mut size = Size(Some((80, 24)));
        assert_eq!(size.changed(None), None);
        assert_eq!(size.changed(Some((80, 24))), None);
    }

    #[test]
    fn the_first_size_read_after_an_unknown_one_is_sent() {
        let mut size = Size::default();
        assert_eq!(size.changed(Some((80, 24))), Some(Event::Resize(80, 24)));
    }
}
