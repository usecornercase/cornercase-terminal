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

mod learning {
    use super::*;
    use crate::heavy::learned;
    use crate::test_util::{git, git_repo};

    const MEASURED: u64 = GB + GB / 5;

    fn command(words: &[&str]) -> Value {
        json!({ "command": words })
    }

    fn run(app: &mut App, extra: &Value, ok: bool) {
        let turn = take(app, FIRST, extra)["turn"].as_u64().expect("a turn");
        app.machines.heavy.turns.measured(turn, Some(GB), Instant::now());
        let ended = asked(app, FIRST, &json!({"action": "end", "entry": {"ok": ok}})).expect("ended");
        assert_eq!(ended, json!({"ended": turn}));
    }

    fn runs(app: &mut App, extra: &Value, times: usize) {
        for _ in 0..times {
            run(app, extra, true);
        }
    }

    fn waiting_info(app: &mut App, extra: &Value) -> Value {
        take(app, SECOND, &json!({"command": ["./other"]}));
        take(app, THIRD, extra);
        let list = asked(app, 50, &json!({"action": "list"})).expect("a list");
        list["turns"][1].clone()
    }

    #[test]
    fn after_a_few_runs_a_command_counts_what_it_measured() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);

        let info = waiting_info(&mut app, &json!({}));

        assert_eq!((info["source"].clone(), info["needs"].clone()), (json!("measured"), json!(MEASURED)), "{info}");
        assert_eq!(info["takes"], 1, "a run shorter than a second reads as one: {info}");
        let rows = app.heavy_rows(Instant::now());
        assert!(rows[1].text.ends_with("· outside cornercase · needs 1.2 GB (measured), about 1s"), "{}", rows[1].text);
        assert!(rows[1].learned);
    }

    #[test]
    fn runs_that_failed_or_were_cut_leave_the_default() {
        let (mut app, _rx, _config) = app();
        for _ in 0..learned::RUNS_ENOUGH {
            run(&mut app, &json!({}), false);
            let turn = take(&mut app, FIRST, &json!({}))["turn"].as_u64().expect("a turn");
            app.machines.heavy.turns.measured(turn, Some(GB), Instant::now());
            app.forget(FIRST);
        }

        let info = waiting_info(&mut app, &json!({}));

        assert_eq!(info["source"], "default", "{info}");
        assert!(!app.heavy_rows(Instant::now())[1].learned);
    }

    #[test]
    fn another_worktree_of_the_project_uses_what_was_learned() {
        let repo = git_repo(&[]);
        let tmp = TempDir::new();
        let worktree = tmp.path().join("wt");
        git(repo.path(), &["worktree", "add", "--quiet", "-b", "wt", &worktree.display().to_string()]);
        let other = git_repo(&[]);
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({"folder": repo.path()}), learned::RUNS_ENOUGH);

        assert_eq!(waiting_info(&mut app, &json!({"folder": worktree}))["source"], "measured");
        app.forget(THIRD);
        take(&mut app, THIRD, &json!({"folder": other.path()}));
        let list = asked(&mut app, 50, &json!({"action": "list"})).expect("a list");
        assert_eq!(list["turns"][1]["source"], "default", "{list}");
    }

    #[rstest]
    #[case::one_word_more(command(&["sh", "-c", "sleep 5", "again"]), "similar")]
    #[case::memory_given(json!({"memory": GB}), "given")]
    fn the_figures_say_where_they_come_from(#[case] extra: Value, #[case] source: &str) {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);

        assert_eq!(waiting_info(&mut app, &extra)["source"], source);
    }

    #[test]
    fn an_end_lets_the_next_start_once_and_a_later_close_changes_nothing() {
        let (mut app, _rx, _config) = app();
        first_then_second(&mut app);
        app.take_events();

        asked(&mut app, FIRST, &json!({"action": "end", "entry": {"ok": true}})).expect("ended");
        app.forget(FIRST);

        assert_eq!(pushed_to(&mut app, SECOND), [json!({"turn": 2, "state": "running", "lower": true})]);
        let refused = asked(&mut app, FIRST, &json!({"action": "end", "entry": {"ok": true}})).expect_err("no turn");
        assert_eq!(refused.code, "not-found");
    }

    #[test]
    fn forget_drops_one_command_or_all() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);
        runs(&mut app, &command(&["./other"]), learned::RUNS_ENOUGH);

        let one = json!({"action": "forget", "entry": {"command": ["./other"]}});
        assert_eq!(asked(&mut app, THIRD, &one).expect("forgot"), json!({"forgotten": 1}));
        assert_eq!(asked(&mut app, THIRD, &one).expect("forgot"), json!({"forgotten": 0}));
        let all = json!({"action": "forget", "entry": {}});
        assert_eq!(asked(&mut app, THIRD, &all).expect("forgot"), json!({"forgotten": 1}));
    }

    #[test]
    fn forget_in_processes_says_how_it_went() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);
        let turn = waiting_info(&mut app, &json!({}))["turn"].as_u64().expect("a turn");
        let toasted = |app: &App| app.messages.toast.as_ref().map(|toast| (toast.message.clone(), toast.icon));

        app.forget_turn_from_processes(turn);
        let forgot = "forgot what was measured for sh -c sleep 5".to_string();
        assert_eq!(toasted(&app), Some((forgot, ui::ToastIcon::Check)));
        let listed = asked(&mut app, 50, &json!({"action": "list"})).expect("a list");
        assert_eq!(
            (listed["turns"][1]["source"].clone(), listed["turns"][1]["needs"].clone()),
            (json!("default"), json!(3 * GB))
        );
        let row = app.heavy_rows(Instant::now()).remove(1);
        assert!(row.text.ends_with("needs 3 GB (default)") && !row.learned, "{row:?}");

        app.forget_turn_from_processes(turn);
        assert_eq!(toasted(&app), Some(("nothing was measured for sh -c sleep 5".to_string(), ui::ToastIcon::Bug)));
    }

    #[test]
    fn forgetting_a_similar_command_says_so_and_leaves_the_default() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &command(&["make", "test"]), learned::RUNS_ENOUGH);
        let turn = waiting_info(&mut app, &command(&["make", "test", "unit"]))["turn"].as_u64().expect("a turn");

        app.forget_turn_from_processes(turn);

        let toast = app.messages.toast.as_ref().expect("a toast");
        assert!(
            toast.message.starts_with("forgot what was measured for a command similar to make"),
            "{}",
            toast.message
        );
        let listed = asked(&mut app, 50, &json!({"action": "list"})).expect("a list");
        assert_eq!(listed["turns"][1]["source"], "default", "{listed}");
    }

    #[test]
    fn a_running_turn_keeps_its_figures_but_offers_no_forget_once_forgotten() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);
        take(&mut app, FIRST, &json!({}));
        assert!(app.heavy_rows(Instant::now())[0].learned);

        asked(&mut app, THIRD, &json!({"action": "forget", "entry": {}})).expect("forgot");

        let row = app.heavy_rows(Instant::now()).remove(0);
        assert!(row.text.contains("(measured)") && !row.learned, "{row:?}");
    }

    #[test]
    fn a_running_turn_forgets_only_the_command_its_figures_came_from() {
        let (mut app, _rx, _config) = app();
        let (short, long) = (command(&["make", "test"]), command(&["make", "test", "unit"]));
        runs(&mut app, &short, learned::RUNS_ENOUGH);
        runs(&mut app, &long, learned::RUNS_ENOUGH);
        let turn = take(&mut app, FIRST, &long)["turn"].as_u64().expect("a turn");
        let forget = json!({"action": "forget", "entry": {"command": ["make", "test", "unit"]}});
        assert_eq!(asked(&mut app, THIRD, &forget).expect("forgot"), json!({"forgotten": 1}));

        assert!(!app.heavy_rows(Instant::now())[0].learned);
        app.forget_turn_from_processes(turn);

        app.forget(FIRST);
        assert_eq!(waiting_info(&mut app, &short)["source"], "measured");
    }

    #[test]
    fn a_run_that_used_more_raises_what_the_next_one_waiting_needs() {
        let (mut app, _rx, _config) = app();
        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);
        let first = take(&mut app, FIRST, &json!({}))["turn"].as_u64().expect("a turn");
        take(&mut app, SECOND, &command(&["./other"]));
        let next = take(&mut app, THIRD, &json!({}))["turn"].as_u64().expect("a waiting turn");
        app.machines.heavy.turns.measured(first, Some(8 * GB), Instant::now());

        asked(&mut app, FIRST, &json!({"action": "end", "entry": {"ok": true}})).expect("ended");

        let listed = asked(&mut app, 50, &json!({"action": "list"})).expect("a list");
        let turns = listed["turns"].as_array().expect("turns");
        let found = turns.iter().find(|turn| turn["turn"] == next).expect("the next one");
        assert_eq!(found["needs"], json!(8 * GB + 8 * GB / 5), "{found}");
    }

    #[test]
    fn a_change_made_while_a_save_runs_is_written_when_the_server_stops() {
        let (mut app, _rx, config) = app();
        let path = config.path().join("heavy.json");
        app.set_heavy_learned(path.clone());
        run(&mut app, &json!({}), true);
        wait_until("the first save is written", || path.exists());

        asked(&mut app, THIRD, &json!({"action": "forget", "entry": {}})).expect("forgot");
        app.flush_heavy_learned();

        assert_eq!(learned::load(&path), learned::Learned::default());
    }

    #[test]
    fn a_save_that_failed_is_written_again_when_the_server_stops() {
        let (mut app, rx, config) = app();
        let blocker = config.path().join("blocker");
        std::fs::write(&blocker, "").expect("a file in the way");
        let path = blocker.join("heavy.json");
        app.set_heavy_learned(path.clone());
        run(&mut app, &json!({}), true);
        loop {
            let event = rx.recv_timeout(Duration::from_secs(10)).expect("the save ends");
            let saved = matches!(event, AppEvent::Heavy(crate::app::heavy::HeavyEvent::Saved(false)));
            app.handle_event(event, AREA).expect("handle event");
            if saved {
                break;
            }
        }
        std::fs::remove_file(&blocker).expect("the way cleared");

        app.flush_heavy_learned();

        assert_ne!(learned::load(&path), learned::Learned::default());
    }

    #[test]
    fn what_was_learned_is_saved_beside_the_session() {
        let (mut app, rx, config) = app();
        let path = config.path().join("heavy.json");
        app.set_heavy_learned(path.clone());

        runs(&mut app, &json!({}), learned::RUNS_ENOUGH);

        let key = app.heavy_key(&["sh".into(), "-c".into(), "sleep 5".into()], None, None);
        let saved = |app: &mut App| {
            drain(app, &rx);
            learned::load(&path).figures(&key, None, 3 * GB)
        };
        wait_until("the last run is saved", || saved(&mut app).source == learned::Source::Measured);
        assert_eq!(saved(&mut app).needs, MEASURED);
    }
}
