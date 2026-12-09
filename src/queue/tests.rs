use super::*;
use crate::persist;
use crate::test_util::{TempDir, fixture};

const LONG: &str = "Review the open pull requests and fix the failing checks on main, then write a short summary of what changed and what is left for tomorrow.";

fn task(at: i64) -> Task {
    Task { at, prompt: "fix the login".into(), zone: "UTC".into(), ..Task::default() }
}

mod scheduling {
    use super::*;

    #[test]
    fn starts_every_due_entry_in_time_then_insertion_order() {
        let mut queue = Queue::default();
        let later = queue.add(task(120)).expect("add later");
        let first = queue.add(task(100)).expect("add first");
        let second = queue.add(task(100)).expect("add second");
        assert_eq!(queue.next(90), Some(Duration::from_secs(10)));
        assert_eq!(queue.due(99), [] as [u64; 0]);
        assert_eq!(queue.due(100), [first, second]);
        assert_eq!(queue.entries.iter().map(|entry| entry.id).collect::<Vec<_>>(), [first, second, later]);
    }

    #[test]
    fn marks_late_entries_missed_and_keeps_the_grace_boundary_due() {
        let mut queue = Queue::default();
        let missed = queue.add(task(99)).expect("add missed");
        let grace = queue.add(task(100)).expect("add grace");
        assert_eq!(queue.due(100 + GRACE), [grace]);
        assert_eq!(queue.entry(missed).expect("missed entry").state, State::Missed);
        assert_eq!(queue.pending(), 1);
    }

    #[test]
    fn editing_a_missed_entry_reschedules_it_and_removing_cancels_it() {
        let mut queue = Queue::default();
        let id = queue.add(task(100)).expect("add");
        queue.due(100 + GRACE + 1);
        queue.edit(id, task(1000)).expect("reschedule");
        assert_eq!(queue.entry(id).expect("entry").state, State::Pending);
        queue.remove(id).expect("cancel");
        assert_eq!(queue.next(100), None);
        assert_eq!(queue.due(1000), [] as [u64; 0]);
    }

    #[test]
    fn clears_only_started_entries_and_rejects_editing_them() {
        let mut queue = Queue::default();
        let id = queue.add(task(100)).expect("add");
        queue.entry_mut(id).expect("entry").state = State::Started { pane: 7, server: "old".into() };
        let pending = queue.add(task(200)).expect("add pending");
        assert!(queue.edit(id, task(300)).is_err());
        queue.clear_started();
        assert_eq!(queue.entries[0].id, pending);
    }
}

mod names {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::a_short_prompt("fix the login", "fix the login")]
    #[case::a_paragraph(LONG, "Review the open pull requests and fix…")]
    #[case::blank_lines_first("\n   \nFix the login form\n\nand add a test", "Fix the login form")]
    #[case::a_tab_between_words("Fix\tthe   login", "Fix the login")]
    #[case::nothing("", "")]
    fn a_prompt_names_its_entry_with_its_first_words(#[case] prompt: &str, #[case] name: &str) {
        assert_eq!(prompt_name(prompt), name);
    }
}

mod persistence {
    use super::*;

    #[test]
    fn a_name_older_releases_took_from_the_whole_first_line_is_cut_on_load() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let cases = [
            (LONG, LONG, "Review the open pull requests and fix…"),
            ("nightly review", LONG, "nightly review"),
            ("#7 Fix login", "Work on https://github.com/acme/shop/issues/7", "#7 Fix login"),
            ("", "\nFix the login", "Fix the login"),
        ];
        let ids: Vec<u64> = cases
            .iter()
            .map(|(label, prompt, _)| {
                queue.add(Task { label: (*label).into(), prompt: (*prompt).into(), ..task(1000) }).expect("add")
            })
            .collect();
        let mut saved = queue.saved();
        saved.names = 0;
        persist::save(&path, &saved).expect("save");
        let restored = load(&path, 0);
        for (id, (_, _, name)) in ids.iter().zip(cases) {
            assert_eq!(restored.entry(*id).expect("entry").task.label, name);
        }
    }

    #[test]
    fn a_file_this_release_wrote_keeps_a_name_written_equal_to_a_long_first_line() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = queue.add(Task { label: LONG.into(), prompt: LONG.into(), ..task(1000) }).expect("add");
        persist::save(&path, &queue.saved()).expect("save");
        assert_eq!(load(&path, 0).entry(id).expect("entry").task.label, LONG);
    }

    #[test]
    fn round_trips_states_targets_and_ids_without_reusing_removed_ids() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = queue.add(task(1000)).expect("add");
        queue.entry_mut(id).expect("entry").state = State::Failed { reason: "missing agent".into() };
        let removed = queue.add(task(2000)).expect("add removed");
        queue.remove(removed).expect("remove");
        persist::save(&path, &queue.saved()).expect("save");
        let mut restored = load(&path, 0);
        assert_eq!(restored.saved(), queue.saved());
        assert!(restored.add(task(3000)).expect("next id") > removed);
    }

    #[test]
    fn restores_missed_entries_without_starting_them() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = queue.add(task(100)).expect("add");
        persist::save(&path, &queue.saved()).expect("save");
        let mut restored = load(&path, 100 + GRACE + 1);
        assert_eq!(restored.entry(id).expect("entry").state, State::Missed);
        assert_eq!(restored.due(1000), [] as [u64; 0]);
    }

    #[test]
    fn a_file_of_every_version_it_knows_is_read() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        for version in 1..=VERSION {
            std::fs::write(&path, format!(r#"{{"version":{version},"next_id":1,"entries":[]}}"#)).expect("write");
            assert!(read_saved(&path).is_some(), "version {version}");
        }
    }

    #[test]
    fn missing_corrupt_and_other_version_files_are_empty() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        assert_eq!(load(&path, 0).entries, []);
        for text in ["{", r#"{"version":99,"next_id":1,"entries":[]}"#] {
            std::fs::write(&path, text).expect("write corrupt file");
            assert_eq!(load(&path, 0).entries, []);
        }
    }
}

#[test]
fn duplicate_or_zero_ids_make_a_saved_queue_corrupt() {
    let dir = TempDir::new();
    let path = dir.path().join("queue.json");
    let mut queue = Queue::default();
    queue.add(task(1000)).expect("add");
    let mut saved = queue.saved();
    saved.entries.push(saved.entries[0].clone());
    persist::save(&path, &saved).expect("save duplicate");
    assert_eq!(load(&path, 0).entries, []);
    saved.entries.pop();
    saved.entries[0].id = 0;
    persist::save(&path, &saved).expect("save zero");
    assert_eq!(load(&path, 0).entries, []);
}

mod accounts {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn an_entry_without_accounts_is_written_as_before() {
        let text = serde_json::to_string(&task(100)).expect("json");
        assert!(!text.contains("accounts"), "{text}");
    }

    #[test]
    fn accounts_and_their_absence_round_trip() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let chosen = BTreeMap::from([("claude".to_string(), "home".to_string()), ("codex".into(), String::new())]);
        let mut queue = Queue::default();
        queue.add(task(100)).expect("without");
        queue.add(Task { accounts: chosen.clone(), ..task(200) }).expect("with");
        persist::save(&path, &queue.saved()).expect("save");
        let read = load(&path, 0);
        let accounts: Vec<_> = read.entries.iter().map(|entry| entry.task.accounts.clone()).collect();
        assert_eq!(accounts, [BTreeMap::new(), chosen]);
    }
}

mod fresh {
    use super::*;

    #[test]
    fn an_entry_without_a_choice_is_written_as_before() {
        let text = serde_json::to_string(&task(100)).expect("json");
        assert!(!text.contains("fresh"), "{text}");
    }

    #[test]
    fn a_choice_round_trips_and_leaves_the_version_alone() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        queue.add(Task { fresh: Some(true), ..task(100) }).expect("chosen");
        queue.add(Task { fresh: Some(false), ..task(200) }).expect("head");
        queue.add(task(300)).expect("left to the setting");
        assert_eq!(queue.saved().version, 1);
        persist::save(&path, &queue.saved()).expect("save");
        let read = load(&path, 0);
        let chosen: Vec<_> = read.entries.iter().map(|entry| entry.task.fresh).collect();
        assert_eq!(chosen, [Some(true), Some(false), None]);
    }
}

mod routines {
    use super::*;
    use crate::queue::repeat::Repeat;

    const START: i64 = 1_760_000_000;

    fn routine(at: i64, every: &str) -> Task {
        Task { repeat: Some(Repeat::parse(every, "UTC", START).expect("repeat")), label: "morning".into(), ..task(at) }
    }

    fn runs(queue: &Queue, id: u64) -> Vec<(i64, State)> {
        let mut runs: Vec<_> = queue.runs_of(id).map(|run| (run.task.at, run.state.clone())).collect();
        runs.sort_by_key(|(at, _)| *at);
        runs
    }

    #[test]
    fn a_due_routine_adds_one_pending_run_and_moves_on() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        assert_eq!(queue.fire(START + 5), [] as [u64; 0]);
        assert_eq!(runs(&queue, id), [(START, State::Pending)]);
        assert_eq!(queue.entry(id).expect("routine").task.at, START + 7200);
        assert_eq!(queue.entry(id).expect("routine").state, State::Pending);
        let run = queue.runs_of(id).next().cloned().expect("run");
        assert_eq!((run.task.routine, run.task.repeat), (Some(id), None));
        assert_eq!(queue.due(START + 5), [run.id]);
    }

    #[test]
    fn a_week_down_records_one_missed_run_and_lands_after_now() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let now = START + 7 * 86_400 + 3000;
        let missed = queue.fire(now);
        assert_eq!(missed.len(), 1);
        assert_eq!(runs(&queue, id), [(START, State::Missed)]);
        assert!(queue.entry(id).expect("routine").task.at > now);
    }

    #[test]
    fn down_for_a_gap_but_within_grace_runs_the_last_occurrence() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        queue.fire(START + 3 * 7200 + 60);
        assert_eq!(runs(&queue, id), [(START, State::Missed), (START + 3 * 7200, State::Pending)]);
        assert_eq!(queue.entry(id).expect("routine").task.at, START + 4 * 7200);
    }

    #[test]
    fn a_paused_routine_never_fires_and_resumes_on_its_grid() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        queue.pause(id, true, START - 10).expect("pause");
        assert_eq!(queue.next(START), None);
        assert_eq!(queue.fire(START + 90_000), [] as [u64; 0]);
        assert_eq!(queue.runs_of(id).count(), 0);
        let now = START + 7200 + 100;
        queue.pause(id, false, now).expect("resume");
        assert_eq!(queue.entry(id).expect("routine").task.at, START + 14_400);
        assert!(Listed::from(queue.entry(id).expect("routine")).next.is_some());
    }

    #[test]
    fn start_now_leaves_the_schedule_alone() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START + 5000, "2h")).expect("add");
        let run = queue.run_now(id, START).expect("run");
        assert_eq!(queue.entry(run).expect("run").task.at, START);
        assert_eq!(queue.entry(id).expect("routine").task.at, START + 5000);
        assert!(queue.run_now(run, START).is_err());
    }

    #[test]
    fn only_the_last_ten_runs_stay_and_never_a_starting_one() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "30m")).expect("add");
        let first = queue.run_now(id, START).expect("first");
        queue.entry_mut(first).expect("first").state = State::Starting;
        for step in 1..=14 {
            let run = queue.run_now(id, START + step).expect("run");
            queue.entry_mut(run).expect("run").state = State::Removed;
        }
        assert_eq!(queue.runs_of(id).count(), RUNS_KEPT);
        assert!(queue.entry(first).is_some());
    }

    #[test]
    fn removing_a_routine_removes_its_runs_and_restore_brings_them_back() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let one_off = queue.add(task(START)).expect("one-off");
        queue.run_now(id, START).expect("run");
        let gone = queue.remove(id).expect("remove");
        assert_eq!(gone.len(), 2);
        assert_eq!(queue.entries.iter().map(|entry| entry.id).collect::<Vec<_>>(), [one_off]);
        queue.restore(gone);
        assert_eq!(queue.entries.len(), 3);
    }

    #[test]
    fn a_routine_cannot_be_removed_while_one_of_its_runs_starts() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let run = queue.run_now(id, START).expect("run");
        queue.entry_mut(run).expect("run").state = State::Starting;
        assert!(queue.remove(id).is_err());
    }

    #[test]
    fn clear_started_keeps_routines_and_starting_runs() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let started = queue.run_now(id, START).expect("started");
        queue.entry_mut(started).expect("run").state = State::Started { pane: 1, server: "s".into() };
        let removed = queue.run_now(id, START + 1).expect("removed");
        queue.entry_mut(removed).expect("run").state = State::Removed;
        let starting = queue.run_now(id, START + 2).expect("starting");
        queue.entry_mut(starting).expect("run").state = State::Starting;
        let cleared = queue.clear_started();
        assert_eq!(cleared.len(), 2);
        assert!(queue.entry(id).is_some() && queue.entry(starting).is_some());
    }

    #[test]
    fn the_last_run_of_a_routine_is_its_newest_and_a_pending_reminder_has_none() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let old = queue.run_now(id, START).expect("old");
        let new = queue.run_now(id, START + 5).expect("new");
        let routine_entry = queue.entry(id).expect("routine").clone();
        assert_eq!(queue.last_run(&routine_entry).map(|run| run.id), Some(new));
        assert_ne!(Some(old), Some(new));
        let reminder = queue.add(task(START + 9)).expect("reminder");
        let pending = queue.entry(reminder).expect("entry").clone();
        assert!(queue.last_run(&pending).is_none());
        queue.entry_mut(reminder).expect("entry").state = State::Missed;
        let missed = queue.entry(reminder).expect("entry").clone();
        assert_eq!(queue.last_run(&missed).map(|run| run.id), Some(reminder));
    }

    #[test]
    fn clear_started_where_keeps_what_it_is_not_asked_for() {
        let mut queue = Queue::default();
        let bot = Task { place: Place { bot: Some("prs".into()), ..Place::default() }, ..routine(START, "2h") };
        let id = queue.add(bot).expect("a bot routine");
        let answered = queue.run_now(id, START).expect("a run");
        queue.entry_mut(answered).expect("run").state = State::Answered { session: None };
        let project = queue.add(task(START + 5)).expect("a project entry");
        queue.entry_mut(project).expect("entry").state = State::Started { pane: 1, server: "s".into() };
        let cleared = queue.clear_started_where(|entry| !entry.is_bot());
        assert_eq!(cleared.iter().map(|entry| entry.id).collect::<Vec<_>>(), [project]);
        assert!(queue.entry(answered).is_some() && queue.entry(id).is_some());
        assert_eq!(queue.clear_started().len(), 1, "the unfiltered clear still takes the bot's run");
    }

    #[test]
    fn a_run_cannot_be_edited_nor_a_one_off_turned_into_a_routine() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("add");
        let run = queue.run_now(id, START).expect("run");
        assert!(queue.edit(run, task(START)).expect_err("run").contains("routine"));
        let one_off = queue.add(task(START)).expect("one-off");
        assert!(queue.edit(one_off, routine(START, "2h")).is_err());
        assert!(queue.edit(id, task(START)).is_err());
        assert!(queue.edit(id, routine(START + 1, "3h")).is_ok());
    }

    #[test]
    fn the_file_is_version_one_without_routines_and_two_with_them() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        queue.add(task(100)).expect("one-off");
        assert_eq!(queue.saved().version, 1);
        let id = queue.add(routine(START, "2h")).expect("routine");
        queue.run_now(id, START).expect("run");
        assert_eq!(queue.saved().version, 2);
        persist::save(&path, &queue.saved()).expect("save");
        let read = load(&path, 0);
        assert_eq!(read.saved(), queue.saved());
        assert!(read.entry(id).expect("routine").is_routine());
    }

    #[test]
    fn a_routine_is_never_marked_missed_by_due_and_load_does_not_fire() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("routine");
        persist::save(&path, &queue.saved()).expect("save");
        let mut read = load(&path, START + 10 * 86_400);
        assert_eq!(read.entry(id).expect("routine").state, State::Pending);
        assert_eq!(read.runs_of(id).count(), 0);
        assert_eq!(read.due(START + 10 * 86_400), [] as [u64; 0]);
    }

    #[test]
    fn only_an_unpaused_routine_lists_its_next_time() {
        let mut queue = Queue::default();
        let id = queue.add(routine(START, "2h")).expect("routine");
        let one_off = queue.add(task(START)).expect("one-off");
        assert_eq!(Listed::from(queue.entry(id).expect("routine")).next, Some(START));
        assert_eq!(Listed::from(queue.entry(one_off).expect("entry")).next, None);
        queue.pause(id, true, START - 1).expect("pause");
        assert_eq!(Listed::from(queue.entry(id).expect("routine")).next, None);
        let text = serde_json::to_value(Listed::from(queue.entry(id).expect("routine"))).expect("json");
        assert_eq!(text["repeat"], "2h");
        assert_eq!(text["paused"], true);
    }
}

mod trimming {
    use super::*;
    use crate::queue::repeat::Repeat;

    #[test]
    fn a_started_run_whose_cleanup_still_counts_is_not_dropped_but_one_of_an_old_server_is() {
        let mut queue = Queue::default();
        let repeat = Repeat::parse("30m", "UTC", 0).expect("repeat");
        let id = queue.add(Task { repeat: Some(repeat), cleanup: true, ..task(100) }).expect("routine");
        let mine = State::Started { pane: 1, server: crate::control::server_token().into() };
        let first = queue.run_now(id, 1).expect("first");
        queue.entry_mut(first).expect("run").state = mine;
        let old = queue.run_now(id, 2).expect("old");
        queue.entry_mut(old).expect("run").state = State::Started { pane: 2, server: "gone".into() };
        for at in 3..=14 {
            let run = queue.run_now(id, at).expect("run");
            queue.entry_mut(run).expect("run").state = State::Removed;
        }
        assert!(queue.entry(first).is_some());
        assert!(queue.entry(old).is_none());
    }
}

mod capped_trimming {
    use super::*;
    use crate::queue::repeat::Repeat;

    #[test]
    fn runs_that_keep_their_place_stop_at_twice_the_history() {
        let mut queue = Queue::default();
        let repeat = Repeat::parse("30m", "UTC", 0).expect("repeat");
        let id = queue.add(Task { repeat: Some(repeat), cleanup: true, ..task(100) }).expect("routine");
        for at in 1..=40 {
            let run = queue.run_now(id, at).expect("run");
            queue.entry_mut(run).expect("run").state =
                State::Started { pane: 1, server: crate::control::server_token().into() };
        }
        assert_eq!(queue.runs_of(id).count(), RUNS_KEPT * 2);
    }
}

mod results {
    use super::*;
    use crate::queue::outcome::{Outcome, Pull};

    fn finished(queue: &mut Queue) -> u64 {
        let id = queue.add(task(100)).expect("add");
        let entry = queue.entry_mut(id).expect("entry");
        entry.state = State::Started { pane: 3, server: "s".into() };
        entry.started = Some(150);
        entry.result = Some(Outcome {
            at: 200,
            text: "Reviewed it.".into(),
            agent: Some("claude".into()),
            pull_request: Some(Pull { number: 4, title: "Fix".into(), ..Pull::default() }),
            ..Outcome::default()
        });
        id
    }

    #[test]
    fn a_result_and_its_start_round_trip_and_leave_the_version_alone() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        finished(&mut queue);
        assert_eq!(queue.saved().version, 1);
        persist::save(&path, &queue.saved()).expect("save");
        assert_eq!(load(&path, 0).saved(), queue.saved());
        assert!(load(&path, 0).entries[0].result.is_some());
    }

    #[test]
    fn an_entry_without_a_result_is_written_as_before() {
        let mut queue = Queue::default();
        queue.add(task(100)).expect("add");
        let text = serde_json::to_string(&queue.saved()).expect("serialize");
        assert!(!text.contains("result") && !text.contains("started"), "{text}");
    }

    #[test]
    fn a_file_from_before_results_reads_as_before() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let before = r#"{"version":1,"next_id":1,"entries":[{"id":1,"at":100,"zone":"UTC","label":"","agent":"claude","command":"claude","program":"claude","mode":null,"prompt":"fix","submit":true,"place":{"project":"/p","workspace":null,"workspace_name":null,"workspace_id":null,"server":"","branch":null},"state":"started","pane":2,"server":"old"}]}"#;
        std::fs::write(&path, before).expect("write");
        let queue = load(&path, 0);
        let entry = &queue.entries[0];
        assert_eq!((entry.started, entry.result.clone()), (None, None));
        let written = serde_json::to_value(queue.saved()).expect("serialize");
        let mut expected = serde_json::from_str::<serde_json::Value>(before).expect("json");
        expected["names"] = 1.into();
        assert_eq!(written, expected);
    }

    #[test]
    fn listing_leaves_the_text_out_and_says_when_it_changed() {
        let mut queue = Queue::default();
        let id = finished(&mut queue);
        let value = serde_json::to_value(Listed::from(queue.entry(id).expect("entry"))).expect("serialize");
        assert_eq!(value["result_at"], 200);
        assert_eq!(value["started"], 150);
        assert!(value.get("result").is_none(), "{value}");
    }

    #[test]
    fn an_agent_kind_this_release_does_not_know_leaves_the_queue_whole() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = finished(&mut queue);
        let mut value = serde_json::to_value(queue.saved()).expect("serialize");
        value["entries"][0]["result"]["record"] = serde_json::json!({"newagent": "/x"});
        std::fs::write(&path, value.to_string()).expect("write");

        let restored = load(&path, 0);

        let entry = restored.entry(id).expect("the entry stays");
        let result = entry.result.as_ref().expect("its result stays");
        assert_eq!((result.record.clone(), result.text.as_str()), (None, "Reviewed it."));
    }

    #[test]
    fn restoring_a_removal_brings_the_result_back() {
        let mut queue = Queue::default();
        let id = finished(&mut queue);
        let removed = queue.remove(id).expect("remove");
        queue.restore(removed);
        assert_eq!(
            queue.entry(id).and_then(|entry| entry.result.as_ref()).map(|r| r.text.as_str()),
            Some("Reviewed it.")
        );
    }
}

mod bot_entries {
    use super::*;
    use crate::queue::repeat::Repeat;

    const START: i64 = 1_700_000_000;

    fn bot_task(at: i64) -> Task {
        Task { place: Place { bot: Some("prs".into()), ..Place::default() }, ..task(at) }
    }

    fn bot_routine(at: i64) -> Task {
        let repeat = Repeat::parse("2h", "UTC", START).expect("repeat");
        Task { repeat: Some(repeat), ..bot_task(at) }
    }

    fn bytes(queue: &Queue, path: &Path) -> Vec<u8> {
        persist::save(path, &queue.saved()).expect("save");
        std::fs::read(path).expect("read")
    }

    #[test]
    fn the_file_is_version_three_only_with_a_bot_entry_or_an_answered_state() {
        let mut queue = Queue::default();
        let routine =
            queue.add(Task { repeat: Repeat::parse("2h", "UTC", START).ok(), ..task(START) }).expect("routine");
        assert_eq!(queue.saved().version, 2);
        let reminder = queue.add(bot_task(START)).expect("reminder");
        assert_eq!(queue.saved().version, 3);
        queue.remove(reminder).expect("remove");
        assert_eq!(queue.saved().version, 2);
        let run = queue.run_now(routine, START).expect("run");
        queue.entry_mut(run).expect("run").state = State::Answered { session: None };
        assert_eq!(queue.saved().version, 3);
    }

    #[rstest::rstest]
    #[case::version_one(fixture!("queue/v1.json"), 1)]
    #[case::version_two(fixture!("queue/v2.json"), 2)]
    fn a_file_without_a_bot_entry_is_written_back_byte_for_byte(#[case] text: &str, #[case] version: u32) {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        std::fs::write(&path, text).expect("write");
        let queue = load(&path, 0);
        assert_eq!(queue.saved().version, version);
        let written = String::from_utf8(bytes(&queue, &dir.path().join("back.json"))).expect("utf8");
        assert_eq!(written, text.strip_suffix('\n').expect("fixture newline"));
    }

    #[test]
    fn version_three_reads_back() {
        let dir = TempDir::new();
        let mut queue = Queue::default();
        let id = queue.add(bot_routine(START)).expect("routine");
        let run = queue.run_now(id, START).expect("run");
        queue.entry_mut(run).expect("run").state = State::Answered { session: Some("s-1".into()) };
        let path = dir.path().join("queue.json");
        let written = bytes(&queue, &path);
        assert!(String::from_utf8_lossy(&written).contains("\"version\": 3"));
        let read = load(&path, 0);
        assert_eq!(read.saved(), queue.saved());
        assert_eq!(read.entry(run).expect("run").state, State::Answered { session: Some("s-1".into()) });
    }

    #[test]
    fn a_bot_routines_runs_are_bot_entries() {
        let mut queue = Queue::default();
        let id = queue.add(bot_routine(START)).expect("routine");
        let run = queue.run_now(id, START).expect("run");
        let run = queue.entry(run).expect("run");
        assert_eq!(run.bot(), Some("prs"));
        assert_eq!(run.task.routine, Some(id));
    }

    #[test]
    fn an_answered_entry_is_cleared_and_never_edited() {
        let mut queue = Queue::default();
        let id = queue.add(bot_task(START)).expect("reminder");
        queue.entry_mut(id).expect("entry").state = State::Answered { session: None };
        assert!(queue.edit(id, bot_task(START + 10)).is_err());
        let cleared = queue.clear_started();
        assert_eq!(cleared.len(), 1);
        assert!(queue.entry(id).is_none());
    }

    #[test]
    fn an_entry_cannot_move_between_a_bot_and_a_project() {
        let mut queue = Queue::default();
        let project = queue.add(task(START)).expect("project");
        let bot = queue.add(bot_task(START)).expect("bot");
        assert!(queue.edit(project, bot_task(START)).is_err());
        assert!(queue.edit(bot, task(START)).is_err());
        let other = Task { place: Place { bot: Some("docs".into()), ..Place::default() }, ..task(START) };
        assert!(queue.edit(bot, other).is_err());
        assert!(queue.edit(bot, bot_task(START + 5)).is_ok());
    }

    #[test]
    fn removing_a_bots_entries_takes_its_routines_runs_and_reminders() {
        let mut queue = Queue::default();
        let routine = queue.add(bot_routine(START)).expect("routine");
        queue.run_now(routine, START).expect("run");
        queue.add(bot_task(START)).expect("reminder");
        let other = queue.add(task(START)).expect("project");
        let gone = queue.remove_bot("prs");
        assert_eq!(gone.len(), 3);
        assert_eq!(queue.entries.iter().map(|entry| entry.id).collect::<Vec<_>>(), [other]);
        queue.restore(gone);
        assert_eq!(queue.entries.len(), 4);
    }

    #[test]
    fn a_bot_run_left_starting_says_the_bot_was_answering_it() {
        let dir = TempDir::new();
        let mut queue = Queue::default();
        let bot = queue.add(bot_task(START)).expect("bot");
        let project = queue.add(task(START)).expect("project");
        for id in [bot, project] {
            queue.entry_mut(id).expect("entry").state = State::Starting;
        }
        let path = dir.path().join("queue.json");
        persist::save(&path, &queue.saved()).expect("save");
        let read = load(&path, 0);
        let State::Failed { reason } = &read.entry(bot).expect("bot").state else { panic!("not failed") };
        assert_eq!(reason, "the server stopped while the bot answered it");
        let State::Failed { reason } = &read.entry(project).expect("project").state else { panic!("not failed") };
        assert!(reason.contains("check its workspace"));
    }
}

mod unsent {
    use super::*;

    #[test]
    fn an_entry_that_is_not_unsent_is_written_as_before() {
        let entry = Entry::new(1, task(100), State::Pending);
        assert!(!serde_json::to_string(&entry).expect("json").contains("unsent"));
    }

    #[test]
    fn unsent_round_trips_and_a_listing_keeps_it() {
        let entry = Entry { unsent: true, ..Entry::new(1, task(100), State::Started { pane: 3, server: "s".into() }) };
        let text = serde_json::to_string(&entry).expect("json");
        assert!(text.contains("\"unsent\":true"), "{text}");
        let read: Entry = serde_json::from_str(&text).expect("entry");
        assert!(read.unsent && Listed::from(&read).entry.unsent);
    }
}

mod waiting_for_room {
    use super::*;

    fn free(at: i64) -> Task {
        Task { wait: Some(Wait::Free), machine: Some("auto".into()), ..task(at) }
    }

    #[test]
    fn is_never_started_by_the_clock() {
        let mut queue = Queue::default();
        let id = queue.add(free(100)).expect("add");

        assert_eq!((queue.due(100 + GRACE + 10), queue.next(0)), (Vec::new(), None));
        assert_eq!(queue.entry(id).expect("entry").state, State::Pending);
        assert_eq!(queue.waiting(), [id]);
    }

    #[test]
    fn takes_turns_in_the_order_they_joined_and_first_puts_one_at_the_head() {
        let mut queue = Queue::default();
        let one = queue.add(free(100)).expect("one");
        let two = queue.add(free(200)).expect("two");
        let three = queue.add(free(300)).expect("three");
        queue.add(task(50)).expect("a timed entry");
        assert_eq!(queue.waiting(), [one, two, three]);

        queue.put_first(three).expect("three first");
        queue.put_first(two).expect("two first");

        assert_eq!(queue.waiting(), [two, three, one]);
    }

    #[test]
    fn first_refuses_an_entry_that_does_not_wait() {
        let mut queue = Queue::default();
        let timed = queue.add(task(100)).expect("timed");
        let started = queue.add(free(100)).expect("started");
        queue.entry_mut(started).expect("entry").state = State::Started { pane: 1, server: "s".into() };

        assert!(queue.put_first(timed).is_err());
        assert!(queue.put_first(started).is_err());
        assert!(queue.put_first(99).is_err());
    }

    #[test]
    fn moves_the_file_to_the_next_version_only_while_it_holds_one() {
        let mut queue = Queue::default();
        queue.add(task(100)).expect("timed");
        assert_eq!(queue.saved().version, 1);

        let id = queue.add(free(100)).expect("free");
        assert_eq!(queue.saved().version, VERSION);

        queue.remove(id).expect("remove");
        assert_eq!(queue.saved().version, 1);
    }

    #[test]
    fn a_flow_without_a_repeat_needs_the_new_version_too() {
        let mut queue = Queue::default();
        queue.add(Task { flow: Some("review".into()), ..task(100) }).expect("one-off flow");

        assert_eq!(queue.saved().version, VERSION);
    }

    #[test]
    fn a_run_started_on_a_machine_keeps_where_across_a_restart() {
        let dir = TempDir::new();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::default();
        let id = queue.add(free(100)).expect("add");
        let entry = queue.entry_mut(id).expect("entry");
        entry.state = State::Started { pane: 4, server: "torre-1".into() };
        entry.there = Some(There { machine: "torre".into(), workspace: Some(2), tab: Some(3) });
        let waiting = queue.add(free(200)).expect("waiting");
        persist::save(&path, &queue.saved()).expect("save");

        let restored = load(&path, 100 + GRACE * 10);

        assert_eq!(restored.saved(), queue.saved());
        assert_eq!(restored.waiting(), [waiting]);
        assert_eq!(
            restored.entry(id).and_then(|entry| entry.there.clone()).map(|there| there.machine).as_deref(),
            Some("torre")
        );
    }

    #[test]
    fn a_list_carries_what_it_waits_for_only_when_told() {
        let mut queue = Queue::default();
        let id = queue.add(free(100)).expect("add");

        let listed = serde_json::to_value(Listed::from(queue.entry(id).expect("entry"))).expect("json");

        assert_eq!(
            (&listed["wait"], &listed["machine"], listed.get("waiting")),
            (&serde_json::json!("free"), &serde_json::json!("auto"), None)
        );
    }
}

mod a_workspace_name {
    use super::*;

    #[test]
    fn is_left_out_when_there_is_none_and_read_back_when_there_is() {
        let plain = serde_json::to_value(Task::default()).expect("json");
        assert_eq!(plain.get("workspace_name"), None);
        assert_eq!(serde_json::from_value::<Task>(plain).expect("an older entry").workspace_name, None);

        let named = Task { workspace_name: Some("Login".into()), ..Task::default() };
        let written = serde_json::to_value(&named).expect("json");

        assert_eq!(serde_json::from_value::<Task>(written).expect("a task"), named);
    }
}
