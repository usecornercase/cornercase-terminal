use rstest::rstest;
use serde_json::json;

use super::*;

fn listed(turns: &Value) -> TurnList {
    serde_json::from_value(json!({ "turns": turns })).expect("a list")
}

fn running() -> Value {
    json!({
        "turn": 4, "state": "running", "command": ["sh", "-c", "sleep 5"], "needs": 3_221_225_472_u64,
        "memory": 1_073_741_824_u64, "since": "2026-12-10T10:00:00Z", "started": "2026-12-10T10:00:01Z",
        "place": "shop › fix-login › zsh"
    })
}

fn waiting() -> Value {
    json!({
        "turn": 5, "state": "waiting", "command": ["./build"], "needs": 3_221_225_472_u64,
        "since": "2026-12-10T10:00:02Z", "waiting": "1st in line, needs 3 GB, 1.2 GB free", "position": 1,
        "place": "outside cornercase"
    })
}

mod listing {
    use super::*;

    #[test]
    fn an_empty_list_says_so() {
        assert_eq!(list_text(&listed(&json!([]))), NOTHING);
    }

    #[test]
    fn a_running_turn_shows_what_it_uses_and_a_waiting_one_what_it_needs_and_why() {
        let text = list_text(&listed(&json!([running(), waiting()])));

        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            [
                "4  running  1 GB  shop › fix-login › zsh  sh -c sleep 5",
                "5  waiting  3 GB  outside cornercase  build  1st in line, needs 3 GB, 1.2 GB free",
            ]
        );
    }
}

mod learned {
    use super::*;

    fn with(info: Value, extra: &Value) -> TurnInfo {
        let mut info = info;
        info.as_object_mut().expect("info").extend(extra.as_object().expect("extra").clone());
        serde_json::from_value(info).expect("info")
    }

    #[test]
    fn a_waiting_turn_says_where_its_figure_comes_from_and_how_long_it_takes() {
        let info = with(waiting(), &json!({"source": "similar", "takes": 40}));

        assert_eq!(
            turn_text(&info),
            "5  waiting  3 GB (similar command)  outside cornercase  build  about 40s  1st in line, needs 3 GB, 1.2 GB free"
        );
    }

    #[test]
    fn a_running_turn_shows_what_it_uses_without_a_source() {
        let info = with(running(), &json!({"source": "measured", "takes": 65}));

        assert_eq!(turn_text(&info), "4  running  1 GB  shop › fix-login › zsh  sh -c sleep 5  about 1m 5s");
    }

    #[rstest]
    #[case::none(0, "nothing was measured")]
    #[case::one(1, "forgot what was measured for 1 command")]
    #[case::three(3, "forgot what was measured for 3 commands")]
    fn forgetting_says_how_many(#[case] forgotten: usize, #[case] expected: &str) {
        assert_eq!(forgot_text(forgotten), expected);
    }
}

mod events {
    use super::*;

    #[rstest]
    #[case::running("running", None, "heavy 4  running  sh -c sleep 5")]
    #[case::waiting("waiting", Some("needs 3 GB"), "heavy 4  waiting  sh -c sleep 5  needs 3 GB")]
    fn a_line_names_the_turn_its_state_and_its_command(
        #[case] state: &str,
        #[case] waiting: Option<&str>,
        #[case] expected: &str,
    ) {
        let command = ["sh", "-c", "sleep 5"].map(String::from);
        assert_eq!(event_line(4, state, &command, waiting), expected);
    }
}

mod without_a_turn {
    use super::*;

    #[test]
    fn a_failure_says_the_command_runs_anyway() {
        let said = without_turn(&Error::Control("refused".into()));

        assert!(said.contains("refused"), "{said}");
        assert!(said.ends_with("running it without a turn"), "{said}");
    }

    #[rstest]
    #[case::the_stream_ended(None)]
    #[case::the_server_was_lost(Some(Error::ServerLost))]
    fn a_server_that_goes_away_while_waiting_is_said_to_have_stopped(#[case] error: Option<Error>) {
        assert_eq!(not_given(error), STOPPED);
    }
}

mod asking {
    use super::*;

    #[test]
    fn the_request_carries_the_words_this_process_and_its_folder() {
        let asked = request(&["sh".into(), "-c".into(), "x".into()], Some(512));

        assert_eq!(asked.command, ["sh", "-c", "x"]);
        assert_eq!(asked.memory, Some(512));
        assert_eq!(asked.pid, i32::try_from(std::process::id()).expect("pid fits"));
        assert!(asked.folder.is_some());
    }

    #[test]
    fn no_words_make_no_process() {
        assert!(process_of(&[]).is_none());
    }
}
