use rstest::rstest;
use serde_json::json;

use super::*;
use crate::control::{Command, Request};
use crate::test_util::fixture;

mod the_stream {
    use super::*;

    fn line(state: &str, waiting: Option<&str>, lower: bool, nested: bool) -> TurnLine {
        TurnLine { turn: 8, state: state.into(), waiting: waiting.map(str::to_string), lower, nested }
    }

    #[rstest]
    #[case::waiting(line(WAITING, Some("2nd in line, needs 3 GB, 1.2 GB free"), false, false),
        fixture!("control/heavy/v1/waiting.json"))]
    #[case::running(line(RUNNING, None, true, false), fixture!("control/heavy/v1/running.json"))]
    #[case::nested(line(RUNNING, None, false, true), fixture!("control/heavy/v1/nested.json"))]
    fn is_pinned_by_its_fixtures(#[case] line: TurnLine, #[case] fixture: &str) {
        let written = serde_json::to_string_pretty(&line).expect("json");
        let read: TurnLine = serde_json::from_str(fixture).expect("line");

        assert_eq!(written, fixture.trim_end());
        assert_eq!(read, line);
    }

    #[test]
    fn only_a_running_line_gives_the_turn() {
        assert!(line(RUNNING, None, false, false).running());
        assert!(!line(WAITING, Some("1st in line"), false, false).running());
    }
}

mod the_request {
    use super::*;

    fn parsed(args: &serde_json::Value) -> Command {
        let request: Request =
            serde_json::from_value(json!({"command": "heavy", "args": args})).expect("a heavy request");
        request.command
    }

    #[test]
    fn take_carries_the_command_and_who_asks() {
        let command = parsed(&json!({"action": "take", "entry": {"command": ["sh", "-c", "x"], "memory": 1024,
            "pid": 42, "folder": "/work", "inside": 3}}));

        let take = HeavyTake {
            command: vec!["sh".into(), "-c".into(), "x".into()],
            memory: Some(1024),
            pid: 42,
            folder: Some("/work".into()),
            inside: Some(3),
        };
        assert_eq!(command, Command::Heavy(HeavyRequest::Take(take)));
        assert_eq!(command.name(), "heavy");
    }

    #[rstest]
    #[case::list(json!({"action": "list"}), HeavyRequest::List)]
    #[case::start(json!({"action": "start", "entry": {"turn": 3}}), HeavyRequest::Start(HeavyTurn { turn: 3 }))]
    fn list_and_start_are_actions(#[case] args: serde_json::Value, #[case] expected: HeavyRequest) {
        assert_eq!(parsed(&args), Command::Heavy(expected));
    }

    #[rstest]
    #[case::end(json!({"action": "end", "entry": {"ok": false}}), HeavyRequest::End(HeavyEnd { ok: false }))]
    #[case::forget_all(json!({"action": "forget", "entry": {}}), HeavyRequest::Forget(HeavyForget::default()))]
    #[case::forget_one(
        json!({"action": "forget", "entry": {"command": ["./test"], "folder": "/work"}}),
        HeavyRequest::Forget(HeavyForget { command: vec!["./test".into()], folder: Some("/work".into()) })
    )]
    fn end_and_forget_are_actions(#[case] args: serde_json::Value, #[case] expected: HeavyRequest) {
        assert_eq!(parsed(&args), Command::Heavy(expected));
    }

    #[test]
    fn the_log_never_holds_the_words_to_forget() {
        let forget = HeavyForget { command: vec!["TOKEN=secret-value".into(), "run".into()], folder: None };

        let fields = Command::Heavy(HeavyRequest::Forget(forget)).fields();

        assert!(fields.iter().all(|(_, value)| !value.contains("secret")), "{fields:?}");
        assert!(fields.contains(&("words", "2".to_string())), "{fields:?}");
    }

    #[test]
    fn a_turn_from_an_older_server_reads_without_its_source() {
        let info: TurnInfo = serde_json::from_value(json!({"turn": 1, "state": "waiting", "command": ["x"],
            "needs": 1, "since": "now", "place": "here"}))
        .expect("info");

        assert_eq!((info.source.as_str(), info.takes), ("", None));
    }

    #[test]
    fn the_log_never_holds_the_command() {
        let take = HeavyTake {
            command: vec!["sh".into(), "-c".into(), "TOKEN=secret-value run".into()],
            memory: Some(1024),
            pid: 42,
            ..HeavyTake::default()
        };

        let fields = Command::Heavy(HeavyRequest::Take(take)).fields();

        assert!(fields.iter().all(|(_, value)| !value.contains("secret")), "{fields:?}");
        assert!(fields.contains(&("words", "3".to_string())), "{fields:?}");
        assert!(fields.contains(&("pid", "42".to_string())), "{fields:?}");
    }
}
