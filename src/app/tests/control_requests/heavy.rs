use rstest::rstest;

use super::*;
use crate::os::memory::Memory;
use crate::text::GB;

const FIRST: u64 = 41;
const SECOND: u64 = 42;
const THIRD: u64 = 43;

fn app() -> (App, Receiver<AppEvent>, TempDir) {
    let config = TempDir::new();
    let (mut app, rx) = new_app_with_shell(SHELL, config.path().join("config.json"));
    app.machines.memory.read = || Ok(Memory { total: 64 * GB, available: 48 * GB });
    app.machines.heavy.measure = |roots| roots.iter().map(|(turn, _)| (*turn, Some(GB))).collect();
    (app, rx, config)
}

const SHELL: &str = if cfg!(windows) { "cmd.exe" } else { "/bin/sh" };

fn asked(app: &mut App, client: u64, args: &Value) -> std::result::Result<Value, Refused> {
    let text = json!({"contract": 1, "command": "heavy", "args": args}).to_string();
    app.request(client, &text, Some(AREA), Instant::now());
    let mut answers = app.take_answers();
    let mine = answers.iter().position(|(who, _)| *who == client).expect("an answer at once");
    reply_of(&answers.remove(mine).1)
}

fn take(app: &mut App, client: u64, extra: &Value) -> Value {
    let mut entry = json!({"command": ["sh", "-c", "sleep 5"], "pid": 4242});
    entry.as_object_mut().expect("entry").extend(extra.as_object().expect("extra").clone());
    asked(app, client, &json!({"action": "take", "entry": entry}))
        .unwrap_or_else(|e| panic!("take refused: {} {}", e.code, e.message))
}

fn first_then_second(app: &mut App) {
    take(app, FIRST, &json!({}));
    take(app, SECOND, &json!({}));
}

fn pushed_to(app: &mut App, client: u64) -> Vec<Value> {
    app.take_events()
        .into_iter()
        .filter(|(who, _)| *who == client)
        .filter_map(|(_, streamed)| match streamed {
            Streamed::Event(text) => Some(reply_of(&text).expect("a line")),
            Streamed::Snapshot(_) | Streamed::End => None,
        })
        .collect()
}

mod taking {
    use super::*;

    #[test]
    fn the_first_turn_runs_at_once_at_a_lower_priority() {
        let (mut app, _rx, _config) = app();

        assert_eq!(take(&mut app, FIRST, &json!({})), json!({"turn": 1, "state": "running", "lower": true}));
    }

    #[test]
    fn the_setting_keeps_the_priority() {
        let (mut app, _rx, _config) = app();
        app.config.heavy_low_priority = false;

        assert_eq!(take(&mut app, FIRST, &json!({})), json!({"turn": 1, "state": "running"}));
    }

    #[test]
    fn a_second_turn_waits_while_the_first_settles_and_says_why() {
        let (mut app, _rx, _config) = app();
        take(&mut app, FIRST, &json!({}));

        let line = take(&mut app, SECOND, &json!({}));

        assert_eq!(line["state"], "waiting");
        assert!(line["waiting"].as_str().expect("why").contains("1st in line"), "{line}");
    }

    #[test]
    fn when_the_free_memory_is_unknown_it_starts() {
        let (mut app, _rx, _config) = app();
        app.machines.memory.read = || Err(std::io::Error::other("no reading"));
        take(&mut app, FIRST, &json!({}));

        assert_eq!(take(&mut app, SECOND, &json!({}))["state"], "running");
    }

    #[test]
    fn a_turn_that_ends_lets_the_next_start() {
        let (mut app, _rx, _config) = app();
        first_then_second(&mut app);
        app.take_events();

        app.forget(FIRST);

        assert_eq!(pushed_to(&mut app, SECOND), [json!({"turn": 2, "state": "running", "lower": true})]);
    }

    #[test]
    fn a_turn_that_leaves_while_waiting_is_forgotten() {
        let (mut app, _rx, _config) = app();
        first_then_second(&mut app);

        app.forget(SECOND);

        let list = asked(&mut app, THIRD, &json!({"action": "list"})).expect("a list");
        assert_eq!(list["turns"].as_array().map(Vec::len), Some(1), "{list}");
    }

    #[test]
    fn a_call_inside_a_running_turn_runs_in_it() {
        let (mut app, _rx, _config) = app();
        take(&mut app, FIRST, &json!({}));

        let line = take(&mut app, SECOND, &json!({"inside": 1}));

        assert_eq!(line, json!({"turn": 1, "state": "running", "nested": true}));
    }

    #[test]
    fn a_connection_holds_one_turn() {
        let (mut app, _rx, _config) = app();
        take(&mut app, FIRST, &json!({}));

        let args = json!({"action": "take", "entry": {"command": ["sh"], "pid": 4242}});
        let refused = asked(&mut app, FIRST, &args).expect_err("refused");

        assert_eq!(refused.code, "conflict");
    }

    #[rstest]
    #[case::no_command(json!({"action": "take", "entry": {"command": [], "pid": 4242}}))]
    #[case::no_pid(json!({"action": "take", "entry": {"command": ["sh"], "pid": 0}}))]
    fn a_take_needs_a_command_and_a_pid(#[case] args: Value) {
        let (mut app, _rx, _config) = app();

        assert_eq!(asked(&mut app, FIRST, &args).expect_err("refused").code, "malformed");
    }
}

mod by_hand {
    use super::*;

    fn waiting() -> (App, Receiver<AppEvent>, TempDir) {
        let (mut app, rx, config) = app();
        take(&mut app, FIRST, &json!({}));
        take(&mut app, SECOND, &json!({"memory": GB}));
        app.take_events();
        (app, rx, config)
    }

    #[test]
    fn the_list_names_the_running_turn_then_the_waiting_one() {
        let (mut app, _rx, _config) = waiting();

        let list = asked(&mut app, THIRD, &json!({"action": "list"})).expect("a list");

        let states: Vec<_> = list["turns"].as_array().expect("turns").iter().map(|t| t["state"].clone()).collect();
        assert_eq!(states, [json!("running"), json!("waiting")]);
        assert_eq!(list["turns"][1]["needs"], GB);
        assert_eq!(list["turns"][1]["position"], 1);
        assert_eq!(list["turns"][1]["place"], "outside cornercase");
    }

    #[test]
    fn starting_a_waiting_turn_runs_it_and_tells_its_command() {
        let (mut app, _rx, _config) = waiting();

        let started = asked(&mut app, THIRD, &json!({"action": "start", "entry": {"turn": 2}})).expect("started");

        assert_eq!(started["state"], "running");
        assert_eq!(pushed_to(&mut app, SECOND), [json!({"turn": 2, "state": "running", "lower": true})]);
    }

    #[rstest]
    #[case::running(1, "conflict")]
    #[case::unknown(9, "not-found")]
    fn only_a_waiting_turn_can_be_started(#[case] turn: u64, #[case] code: &str) {
        let (mut app, _rx, _config) = waiting();

        let refused =
            asked(&mut app, THIRD, &json!({"action": "start", "entry": {"turn": turn}})).expect_err("refused");

        assert_eq!(refused.code, code);
    }

    #[rstest]
    #[case::a_waiting_one(2, "started turn 2 now", ui::ToastIcon::Check)]
    #[case::a_running_one(1, "turn 1 is already running", ui::ToastIcon::Bug)]
    fn start_now_in_processes_says_how_it_went(#[case] turn: u64, #[case] message: &str, #[case] icon: ui::ToastIcon) {
        let (mut app, _rx, _config) = waiting();

        app.start_turn_from_processes(turn);

        let toast = app.messages.toast.as_ref().expect("a toast");
        assert_eq!((toast.message.as_str(), toast.icon), (message, icon));
    }

    #[test]
    fn the_list_tells_what_a_running_turn_uses_and_when_it_started() {
        let (mut app, _rx, _config) = waiting();
        app.machines.heavy.turns.measured(1, Some(2 * GB), Instant::now());

        let list = asked(&mut app, THIRD, &json!({"action": "list"})).expect("a list");

        assert_eq!(list["turns"][0]["memory"], 2 * GB);
        assert!(list["turns"][0]["started"].is_string(), "{list}");
        assert_eq!(list["turns"][1]["memory"], Value::Null);
        assert_eq!(list["turns"][1]["started"], Value::Null);
    }
}

mod events {
    use super::*;

    const FOLLOWER: u64 = 44;

    fn told(app: &mut App) -> Vec<(u64, String)> {
        app.take_events()
            .into_iter()
            .filter(|(who, _)| *who == FOLLOWER)
            .filter_map(|(_, streamed)| match streamed {
                Streamed::Event(text) => {
                    let line = reply_of(&text).expect("an event");
                    Some((line["turn"].as_u64().expect("a turn"), line["state"].as_str().expect("a state").into()))
                }
                Streamed::Snapshot(_) | Streamed::End => None,
            })
            .collect()
    }

    #[test]
    fn a_follower_is_told_when_a_turn_waits_starts_and_ends() {
        let (mut app, _rx, _config) = app();
        let follow = json!({"contract": 1, "command": "events", "args": {}}).to_string();
        app.request(FOLLOWER, &follow, Some(AREA), Instant::now());
        app.take_answers();
        first_then_second(&mut app);

        app.forget(FIRST);

        let expected = [(1, "running"), (2, "waiting"), (1, "ended"), (2, "running")];
        assert_eq!(told(&mut app), expected.map(|(turn, state)| (turn, state.to_string())));
    }
}

mod over_time {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::heavy::{REMIND, SAMPLE, SETTLE_LIMIT};

    fn second_waits() -> (App, Receiver<AppEvent>, TempDir, Instant) {
        let (mut app, rx, config) = app();
        let asked = Instant::now();
        first_then_second(&mut app);
        app.take_events();
        (app, rx, config, asked)
    }

    fn growing_until(app: &mut App, asked: Instant, until: Duration) {
        let step = Duration::from_secs(5);
        let mut at = Duration::ZERO;
        let mut used = GB;
        while at <= until {
            app.machines.heavy.turns.measured(1, Some(used), asked + at);
            at += step;
            used += GB;
        }
    }

    #[test]
    fn a_first_turn_that_never_settles_holds_the_next_only_until_the_limit() {
        let (mut app, _rx, _config, asked) = second_waits();
        let late = SETTLE_LIMIT + Duration::from_secs(1);
        growing_until(&mut app, asked, late);

        app.decide_heavy(asked + SETTLE_LIMIT / 2, None);
        assert_eq!(pushed_to(&mut app, SECOND), Vec::<Value>::new());

        app.decide_heavy(asked + late, None);
        assert_eq!(pushed_to(&mut app, SECOND), [json!({"turn": 2, "state": "running", "lower": true})]);
    }

    static READS: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn the_loop_reads_the_memory_for_a_waiting_turn_once_per_sample() {
        let (mut app, _rx, _config, asked) = second_waits();
        growing_until(&mut app, asked, Duration::from_secs(10));
        app.machines.memory.read = || {
            READS.fetch_add(1, Ordering::SeqCst);
            Ok(Memory { total: 64 * GB, available: 48 * GB })
        };

        app.drive_heavy(asked + Duration::from_secs(1));
        app.drive_heavy(asked + Duration::from_secs(2));
        app.drive_heavy(asked + Duration::from_millis(2900));
        assert_eq!(READS.load(Ordering::SeqCst), 1);

        app.drive_heavy(asked + Duration::from_secs(1) + SAMPLE);
        assert_eq!(READS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_waiting_turn_is_told_again_after_the_reminder_and_not_before() {
        let (mut app, _rx, _config, asked) = second_waits();
        growing_until(&mut app, asked, REMIND + Duration::from_secs(1));

        app.drive_heavy(asked + REMIND / 2);
        assert_eq!(pushed_to(&mut app, SECOND), Vec::<Value>::new());

        app.drive_heavy(asked + REMIND + Duration::from_secs(1));
        let told = pushed_to(&mut app, SECOND);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(told[0]["state"], "waiting");
    }

    #[test]
    fn an_unknown_turn_named_inside_is_a_new_turn() {
        let (mut app, _rx, _config) = app();

        assert_eq!(take(&mut app, FIRST, &json!({"inside": 7})), json!({"turn": 1, "state": "running", "lower": true}));
    }
}
