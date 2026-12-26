use std::io::Write;

use rstest::rstest;

use super::*;
#[cfg(unix)]
use crate::agents::Known;
#[cfg(unix)]
use crate::agents::codex::fake::FakeCodex;
#[cfg(unix)]
use crate::agents::context::Pane;
#[cfg(unix)]
use crate::agents::context::tests::pane_look;
use crate::test_util::TempDir;
#[cfg(unix)]
use crate::test_util::{Running, Sleeper, fake_agent, wait_until, write_executable};

const ID: &str = "019a1234-5678-7000-8000-000000000001";
const CONTEXT: &str = crate::test_util::fixture!("codex/0.160.0/context.jsonl");
const MODEL_CHANGE: &str = crate::test_util::fixture!("codex/0.160.0/model-change.jsonl");
const COMPACTED: &str = crate::test_util::fixture!("codex/0.160.0/compacted.jsonl");
const UNAVAILABLE: &str = crate::test_util::fixture!("codex/0.160.0/unavailable.jsonl");
const MALFORMED: &str = crate::test_util::fixture!("codex/0.160.0/malformed.jsonl");
const VSCODE: &str = crate::test_util::fixture!("codex/0.160.0/vscode-context.jsonl");
const STARTED: &str = crate::test_util::fixture!("codex/0.160.0/turn-started.jsonl");
const COMPLETE: &str = crate::test_util::fixture!("codex/0.160.0/turn-complete.jsonl");
const ABORTED: &str = crate::test_util::fixture!("codex/0.160.0/turn-aborted.jsonl");
const USER_MESSAGE: &str = crate::test_util::fixture!("codex/0.160.0/user-message.jsonl");

struct Written {
    _dir: TempDir,
    rollout: Rollout,
}

impl Written {
    fn new(text: &str) -> Self {
        let dir = TempDir::new();
        let path = dir.path().join(format!("rollout-2026-10-05T12-00-00-{ID}.jsonl"));
        std::fs::write(&path, text).expect("write rollout");
        let mut rollout = Rollout::new(path);
        rollout.update();
        Self { _dir: dir, rollout }
    }

    fn append(&mut self, text: &str) -> Option<Context> {
        let mut file = std::fs::OpenOptions::new().append(true).open(&self.rollout.path).expect("open rollout");
        file.write_all(text.as_bytes()).expect("append rollout");
        self.rollout.update();
        self.rollout.context()
    }
}

fn shown(model: &str, percent: Option<u16>) -> Context {
    Context { model: model.into(), percent }
}

#[test]
fn the_versioned_fixture_uses_current_context_instead_of_lifetime_or_cached_totals() {
    let file = Written::new(CONTEXT);

    assert_eq!(file.rollout.context(), Some(shown("gpt-5.4", Some(20))));
}

#[test]
fn the_observed_vscode_source_still_reports_its_model_and_current_usage() {
    let file = Written::new(&VSCODE.replace("01a10c4c-92a4-7f13-b88b-2799ce5d8fcf", ID));

    assert_eq!(file.rollout.context(), Some(shown("gpt-6.1-sol", Some(6))));
}

#[rstest]
#[case::model_change(MODEL_CHANGE, "gpt-5.4-mini")]
#[case::compaction(COMPACTED, "gpt-5.4")]
#[case::missing_window(UNAVAILABLE, "gpt-5.4")]
#[case::malformed(MALFORMED, "gpt-5.4")]
fn the_versioned_changes_discard_the_obsolete_percentage(#[case] text: &str, #[case] model: &str) {
    let mut file = Written::new(CONTEXT);

    assert_eq!(file.append(text), Some(shown(model, None)));
}

#[rstest]
#[case::zero_window("0", "50000", None)]
#[case::negative_window("-1", "50000", None)]
#[case::string_window("\"250000\"", "50000", None)]
#[case::negative_tokens("250000", "-1", None)]
#[case::missing_tokens("250000", "null", None)]
#[case::empty_context("250000", "0", Some(0))]
#[case::full_context("250000", "999999", Some(100))]
fn only_valid_reported_numbers_give_a_percentage(
    #[case] window: &str,
    #[case] tokens: &str,
    #[case] expected: Option<u16>,
) {
    let mut file = Written::new(CONTEXT);
    let event = format!(
        "{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"last_token_usage\":{{\"total_tokens\":{tokens}}},\"model_context_window\":{window}}}}}}}\n"
    );

    assert_eq!(file.append(&event), Some(shown("gpt-5.4", expected)));
}

#[test]
fn rate_limit_updates_do_not_change_context_usage() {
    let mut file = Written::new(CONTEXT);

    let found = file
        .append("{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":null,\"rate_limits\":{}}}\n");

    assert_eq!(found, Some(shown("gpt-5.4", Some(20))));
}

#[test]
fn a_copied_settings_snapshot_cannot_change_this_threads_model() {
    let mut file = Written::new(CONTEXT);

    let found = file.append(&MODEL_CHANGE.replace(ID, "019a1234-5678-7000-8000-000000000002"));

    assert_eq!(found, Some(shown("gpt-5.4", Some(20))));
}

#[test]
fn partial_lines_wait_until_the_write_is_complete() {
    let mut file = Written::new(CONTEXT);
    let (head, tail) = MODEL_CHANGE.split_at(120);

    assert_eq!(file.append(head), Some(shown("gpt-5.4", Some(20))));
    assert_eq!(file.append(tail), Some(shown("gpt-5.4-mini", None)));
}

#[test]
fn a_new_usage_event_restores_the_percentage_after_compaction() {
    let mut file = Written::new(CONTEXT);
    file.append(COMPACTED);

    assert_eq!(file.append(CONTEXT.lines().last().expect("token event")), Some(shown("gpt-5.4", None)));
    assert_eq!(file.append("\n"), Some(shown("gpt-5.4", Some(20))));
}

#[test]
fn a_compaction_marks_the_rollout_with_its_time_until_the_next_usage_event() {
    let mut file = Written::new(CONTEXT);
    let at = Stamp::parse("2026-10-05T12:02:02.000Z");

    file.append(COMPACTED);
    let marked = file.rollout.compaction();
    file.append(CONTEXT.lines().last().expect("token event"));
    file.append("\n");

    assert_eq!((marked, file.rollout.compaction()), (Compaction { at, hides: true }, Compaction { at, hides: false }));
}

#[test]
fn a_compaction_and_its_usage_event_in_one_read_keep_the_time() {
    let mut file = Written::new(CONTEXT);
    let usage = CONTEXT.lines().last().expect("token event");

    file.append(&format!("{COMPACTED}{usage}\n"));

    assert_eq!(file.rollout.context(), Some(shown("gpt-5.4", Some(20))));
    assert_eq!(file.rollout.compaction(), Compaction { at: Stamp::parse("2026-10-05T12:02:02.000Z"), hides: false });
}

#[rstest]
#[case::missing_header("")]
#[case::malformed_header("{broken}\n")]
#[case::missing_model(
    "{\"type\":\"session_meta\",\"payload\":{\"id\":\"019a1234-5678-7000-8000-000000000001\",\"source\":\"cli\"}}\n"
)]
fn unavailable_rollouts_show_nothing(#[case] text: &str) {
    assert_eq!(Written::new(text).rollout.context(), None);
}

#[test]
fn subagents_and_mismatched_session_ids_are_rejected() {
    for text in [CONTEXT.replace("\"cli\"", "{\"subagent\":{}}"), CONTEXT.replace(ID, "another-thread")] {
        assert_eq!(Written::new(&text).rollout.context(), None);
    }
}

#[test]
fn truncation_and_replacement_drop_the_previous_context() {
    let mut file = Written::new(CONTEXT);
    let header = format!("{}\n", CONTEXT.lines().next().expect("header"));
    std::fs::write(&file.rollout.path, &header).expect("truncate");
    file.rollout.update();
    assert_eq!(file.rollout.context(), None);
    file.append(&CONTEXT[header.len()..]);
    let replacement = file.rollout.path.with_extension("next");
    std::fs::write(&replacement, CONTEXT.replace("gpt-5.4", "gpt-6.0")).expect("replacement");
    std::fs::rename(replacement, &file.rollout.path).expect("replace rollout");
    file.rollout.update();
    assert_eq!(file.rollout.context(), Some(shown("gpt-6.0", Some(20))));
}

#[test]
fn a_deleted_rollout_clears_the_line() {
    let mut file = Written::new(CONTEXT);
    std::fs::remove_file(&file.rollout.path).expect("remove rollout");
    file.rollout.update();

    assert_eq!(file.rollout.context(), None);
}

#[rstest]
#[case::no_turn_yet(&[], false)]
#[case::started(&[STARTED], true)]
#[case::completed(&[STARTED, COMPLETE], false)]
#[case::interrupted(&[STARTED, ABORTED], false)]
#[case::started_again(&[STARTED, COMPLETE, STARTED], true)]
fn a_turn_lasts_from_its_start_until_it_completes_or_is_aborted(#[case] events: &[&str], #[case] turn: bool) {
    let mut file = Written::new(CONTEXT);
    for event in events {
        file.append(event);
    }

    assert_eq!(file.rollout.turn(), turn);
}

#[test]
fn a_prompt_is_recorded_when_codex_takes_it() {
    let mut file = Written::new(CONTEXT);
    let before = file.rollout.prompted();

    file.append(USER_MESSAGE);

    let sent = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(1_791_201_606_291);
    assert_eq!((before, file.rollout.prompted()), (None, Some(sent)));
}

#[test]
fn a_prompt_without_a_time_counts_from_when_it_was_read() {
    let mut file = Written::new(CONTEXT);
    let untimed = USER_MESSAGE.lines().last().expect("the user message").replace("\"timestamp\"", "\"at\"");
    let read = SystemTime::now();

    file.append(&format!("{untimed}\n"));

    assert!(file.rollout.prompted().is_some_and(|at| at >= read), "{:?}", file.rollout.prompted());
}

#[test]
fn a_turn_already_running_is_found_in_the_initial_tail() {
    let file = Written::new(&format!("{CONTEXT}{STARTED}"));

    assert!(file.rollout.turn());
}

#[test]
fn a_large_append_does_not_skip_a_compaction() {
    let mut file = Written::new(CONTEXT);
    let filler = format!("{{\"type\":\"response_item\",\"payload\":\"{}\"}}\n", "x".repeat(1000));

    assert_eq!(file.append(&format!("{COMPACTED}{}", filler.repeat(1100))), Some(shown("gpt-5.4", None)));
    file.rollout.update();
    assert_eq!(file.rollout.context(), Some(shown("gpt-5.4", None)));
}

#[test]
fn an_initial_tail_without_a_model_does_not_reuse_a_percentage() {
    let filler = format!("{{\"type\":\"response_item\",\"payload\":\"{}\"}}\n", "x".repeat(1000));
    let file = Written::new(&format!("{CONTEXT}{}\n{}\n", filler.repeat(1100), CONTEXT.lines().last().expect("usage")));

    assert_eq!(file.rollout.context(), None);
}

#[cfg(unix)]
#[test]
fn the_home_is_read_from_the_agent_process() {
    let dir = TempDir::new();
    let configured = Sleeper::with_env(&[("CODEX_HOME", dir.path().to_str().expect("path")), ("HOME", "/missing")]);
    let default = Sleeper::with_env(&[("HOME", dir.path().to_str().expect("path"))]);
    std::fs::create_dir(dir.path().join(".codex")).expect("default home");

    assert_eq!(home(configured.pid()).as_deref(), Some(dir.path()));
    assert_eq!(home(default.pid()), Some(dir.path().join(".codex")));
}

#[test]
fn oversized_records_cannot_leave_an_obsolete_percentage_forever() {
    let mut file = Written::new(CONTEXT);
    let compacted = format!("{{\"type\":\"compacted\",\"payload\":{{\"message\":\"{}\"}}}}\n", "x".repeat(2_100_000));

    assert_eq!(file.append(&compacted), None);
    file.rollout.update();
    file.rollout.update();
    assert_eq!(file.rollout.context(), None);
    assert_eq!(file.append(CONTEXT), Some(shown("gpt-5.4", Some(20))));
}

#[cfg(unix)]
#[rstest]
#[case::native(false, "cli")]
#[case::wrapper(true, "cli")]
#[case::native_vscode_source(false, "vscode")]
#[case::wrapper_vscode_source(true, "vscode")]
fn a_fake_agent_is_associated_by_its_open_rollout_and_cleared_on_exit(#[case] wrapper: bool, #[case] source: &str) {
    let fake = FakeCodex::new(ID, "gpt-5.4", wrapper);
    std::fs::write(&fake.rollout, CONTEXT.replace("\"source\":\"cli\"", &format!("\"source\":\"{source}\"")))
        .expect("write the session source");
    let child =
        Running::spawn(std::process::Command::new(&fake.script).args(fake.args()).env("CODEX_HOME", fake.dir.path()));
    let pid = child.pid();
    let mut pane = Pane::default();
    wait_until("the fake agent opens its rollout", || {
        pane.update(Some(Known::Codex), &pane_look(pid));
        pane.context().is_some()
    });
    assert_eq!(pane.context().cloned(), Some(shown("gpt-5.4", Some(20))));
    fake.signal("quit", "");
    drop(child);
    wait_until("the line clears", || {
        pane.update(Some(Known::Codex), &pane_look(pid));
        pane.context().is_none()
    });
}

#[cfg(unix)]
#[test]
fn ambiguous_open_rollouts_are_hidden_and_subagent_rollouts_are_excluded() {
    let fake = FakeCodex::new(ID, "gpt-5.4", false);
    let other = fake.rollout.with_file_name("rollout-2026-10-05T12-00-00-019a1234-5678-7000-8000-000000000002.jsonl");
    let content = CONTEXT.replace(ID, "019a1234-5678-7000-8000-000000000002");
    std::fs::write(&other, &content).expect("other rollout");
    let child = Running::spawn(
        std::process::Command::new(&fake.script)
            .args([&fake.rollout, &other, &fake.home])
            .env("CODEX_HOME", &fake.home),
    );
    let pid = child.pid();
    wait_until("both rollouts are open", || process::open_files(pid).contains(&other));
    assert_eq!(rollout_path(pid, SystemTime::UNIX_EPOCH), None);

    std::fs::write(&other, content.replace("\"cli\"", "{\"subagent\":{}}")).expect("subagent metadata");
    assert_eq!(rollout_path(pid, SystemTime::UNIX_EPOCH), Some(fake.rollout.clone()));
}

#[cfg(unix)]
#[test]
fn a_codex_child_whose_home_cannot_be_read_does_not_hide_the_session() {
    let fake = FakeCodex::new(ID, "gpt-5.4", false);
    let child = fake.dir.path().join("child/codex");
    fake_agent(&child, "holds");
    let agent = Running::spawn(
        std::process::Command::new(&fake.script).args([&fake.rollout, &fake.home]).env("CODEX_HOME", &fake.home),
    );
    let pid = agent.pid();
    fake.signal("start", &child.to_string_lossy());
    wait_until("the Codex child runs without an environment", || {
        process::children(pid)
            .into_iter()
            .any(|c| process::args(c).first().is_some_and(|a| Path::new(a) == child) && home(c).is_none())
    });

    assert_eq!(rollout_path(pid, SystemTime::UNIX_EPOCH), Some(fake.rollout.clone()));
}

#[cfg(unix)]
#[test]
fn a_session_served_by_the_daemon_is_found_by_folder_once_written_after_the_agent_started() {
    let fake = FakeCodex::new(ID, "gpt-5.4", false);
    let project = TempDir::new();
    let daemon = fake.serve(project.path());
    let agent = fake.agent(project.path());
    let since = SystemTime::now();
    assert_eq!(rollout_path(agent.pid(), since), None);

    let usage = format!("{}\n", CONTEXT.lines().last().expect("usage"));
    let mut pane = Pane::default();
    wait_until("the session is written after the agent started", || {
        fake.append(&usage);
        pane.update(Some(Known::Codex), &pane_look(agent.pid()));
        pane.context().is_some()
    });
    assert_eq!(pane.context().cloned(), Some(shown("gpt-5.4", Some(20))));
    drop(daemon);
    wait_until("the line clears", || {
        pane.update(Some(Known::Codex), &pane_look(agent.pid()));
        pane.context().is_none()
    });
}

#[cfg(unix)]
#[test]
fn a_served_session_is_hidden_from_other_folders_and_while_another_agent_shares_its_folder() {
    let fake = FakeCodex::new(ID, "gpt-5.4", false);
    let project = TempDir::new();
    let _daemon = fake.serve(project.path());
    let since = SystemTime::UNIX_EPOCH;
    let elsewhere = fake.agent(fake.dir.path());
    assert_eq!(rollout_path(elsewhere.pid(), since), None);
    drop(elsewhere);

    let agent = fake.agent(project.path());
    let separate = FakeCodex::new(ID, "gpt-5.4", false);
    let _other_home = separate.agent(project.path());
    let mut fallback = Fallback::default();
    let lookup = Lookup::default();
    let mut discover = || lookup.find(agent.pid(), since, &mut fallback).map(|found| found.path);
    assert_eq!(discover(), Some(fake.rollout.clone()));
    for (cwd, during) in [(fake.dir.path(), Some(fake.rollout.clone())), (project.path(), None)] {
        let peer = fake.agent(cwd);
        assert_eq!(discover(), during);
        drop(peer);
        assert_eq!(discover(), Some(fake.rollout.clone()));
    }
}

mod counting_records {
    use super::*;
    use crate::agents::context::counting::{
        Ledger,
        tests::{since, sum},
    };

    #[test]
    fn cumulative_usage_adds_deltas_and_smaller_totals_start_a_new_baseline() {
        let records: Vec<_> = crate::test_util::fixture!("codex/0.160.0/usage.jsonl")
            .lines()
            .filter_map(|s| counted(&serde_json::from_str(s).expect("record")))
            .collect();
        let mut ledger = Ledger::default();
        ledger.apply("thread", since(), records.clone());
        assert_eq!(
            sum(ledger.take()).1,
            crate::agents::stats::Tokens { input: 180, out: 80, cache_read: 120, cache_write: 0 }
        );
        ledger.apply("thread", since(), records.clone());
        assert_eq!(sum(ledger.take()).1.out, 0);
        let mut first = Ledger::default();
        first.apply("thread", since(), records.into_iter().skip(1).take(1));
        assert_eq!(sum(first.take()).1.out, 50);
    }
}

#[cfg(unix)]
#[test]
fn the_conversation_is_the_open_rollout_at_its_path_under_sessions() {
    let fake = FakeCodex::new(ID, "gpt-5.4", false);
    let child =
        Running::spawn(std::process::Command::new(&fake.script).args(fake.args()).env("CODEX_HOME", fake.dir.path()));
    let mut pane = Pane::default();
    wait_until("the fake agent opens its rollout", || {
        pane.update(Some(Known::Codex), &pane_look(child.pid()));
        pane.conversation_files().is_some()
    });

    let files = pane.conversation_files().expect("files");

    let relative = PathBuf::from(format!("sessions/2026/10/05/rollout-2026-10-05T12-00-00-{ID}.jsonl"));
    assert_eq!(files, vec![(fake.rollout.clone(), relative)]);
    fake.signal("quit", "");
}

#[test]
fn a_rollout_outside_a_sessions_folder_has_no_conversation_to_move() {
    let record = crate::agents::context::Record::Codex(PathBuf::from("/tmp/rollout.jsonl"));

    assert_eq!(record.conversation_files(), None);
}

#[cfg(windows)]
mod on_windows {
    use super::*;
    use crate::test_util::{Running, fake_program, wait_until};

    #[rstest]
    #[case::short("")]
    #[case::long(&"a".repeat(220))]
    fn follows_the_rollout_a_process_holds_under_its_canonical_home(#[case] child: &str) {
        let home = TempDir::new();
        let sessions = home.path().join("sessions/2026/10/05").join(child);
        std::fs::create_dir_all(&sessions).expect("create sessions");
        let rollout = sessions.join(format!("rollout-2026-10-05T12-00-00-{ID}.jsonl"));
        std::fs::write(&rollout, CONTEXT).expect("write rollout");
        let executable = fake_program(home.path(), "codex");
        std::fs::write(executable.with_extension("files"), rollout.to_str().expect("rollout path"))
            .expect("file to hold");
        std::fs::write(executable.with_extension("hold"), "").expect("hold client");
        let codex = Running::spawn(std::process::Command::new(executable).env("CODEX_HOME", home.path()));
        let expected = Some(rollout.canonicalize().expect("canonical rollout"));

        wait_until("the rollout is found", || rollout_path(codex.pid(), SystemTime::UNIX_EPOCH) == expected);
    }
}

#[cfg(unix)]
mod shared_daemon {
    use super::*;
    use crate::agents::context::CodexResume;
    use crate::os::process::CommandExt;

    const B: &str = "019a1234-5678-7000-8000-000000000002";
    const C: &str = "019a1234-5678-7000-8000-000000000003";

    fn root(fake: &FakeCodex, name: &str, body: &str) -> PathBuf {
        let path = fake.rollout.with_file_name(format!("rollout-2026-10-05T12-00-00-{name}.jsonl"));
        std::fs::write(&path, body).expect("write synthetic rollout");
        path
    }

    fn discover(client: &Running, report: Option<&str>, since: SystemTime) -> Option<PathBuf> {
        let report = report.map_or(CodexResume::Unknown, |id| CodexResume::Registered(id.into()));
        Lookup { report, ..Lookup::default() }
            .find(client.pid(), since, &mut Fallback::default())
            .map(|found| found.path)
    }

    fn recorded_pid(program: &Path) -> Option<i32> {
        let line = std::fs::read_to_string(program.with_extension("pid")).ok()?;
        line.strip_suffix('\n')?.parse().ok().filter(|pid| *pid > 0)
    }

    #[rstest]
    #[case::empty("")]
    #[case::partial("12")]
    #[case::invalid("0\n")]
    fn a_pid_needs_a_complete_positive_line(#[case] text: &str) {
        let dir = TempDir::new();
        let program = dir.path().join("codex");
        std::fs::write(program.with_extension("pid"), text).expect("write sidecar");
        assert_eq!(recorded_pid(&program), None);
    }

    #[rstest]
    #[case::other_only(false)]
    #[case::both(true)]
    fn the_client_that_starts_the_daemon_uses_its_own_explicit_id(#[case] owns_a: bool) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let other = root(&fake, B, &CONTEXT.replace(ID, B));
        let mut files = vec![other.as_path()];
        files.extend(owns_a.then_some(fake.rollout.as_path()));
        let daemon = fake.prepare_daemon(project.path(), &files);
        let native = fake.native("parent");
        let client = Running::spawn(
            std::process::Command::new("/bin/sh")
                .args(["-c", "\"$1\" app-server & shift; exec \"$@\"", "launch"])
                .args([&daemon, &native])
                .args(["resume", ID])
                .env("CODEX_HOME", &fake.home),
        );
        let mut daemon_pid = None;
        wait_until("both native processes have started", || {
            daemon_pid = recorded_pid(&daemon);
            recorded_pid(&native) == Some(client.pid()) && daemon_pid.is_some()
        });
        let pid = daemon_pid.expect("the daemon's pid");
        assert_eq!(process::parent(pid), Some(client.pid()));
        fake.register_daemon(pid, &files);
        assert_eq!(discover(&client, None, SystemTime::UNIX_EPOCH), owns_a.then(|| fake.rollout.clone()));
        std::fs::remove_file(daemon.with_extension("hold")).expect("release the daemon");
        wait_until("the child closes its rollouts", || process::open_files(pid).is_empty());
    }

    #[rstest]
    #[case::login(&["login"], None)]
    #[case::update(&["update"], None)]
    #[case::profile(&["--profile=personal"], None)]
    #[case::strict(&["--strict-config"], None)]
    #[case::configuration(&["-c", "model_reasoning_effort=high"], None)]
    #[case::executor(&[], Some("CODEX_EXEC_SERVER_URL"))]
    #[case::federation_rule(&[], Some("OPENAI_FEDERATION_RULE_ID"))]
    #[case::token_file(&[], Some("OPENAI_IDENTITY_TOKEN_FILE"))]
    #[case::token_source(&[], Some("OPENAI_IDENTITY_TOKEN_SOURCE"))]
    #[case::spiffe_audience(&[], Some("OPENAI_SPIFFE_AUDIENCE"))]
    #[case::spiffe_id(&[], Some("OPENAI_SPIFFE_ID"))]
    fn incompatible_launches_can_use_direct_files_but_cannot_adopt_a_recent_daemon_root(
        #[case] args: &[&str],
        #[case] marker: Option<&str>,
    ) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let _daemon = fake.serve(project.path());
        let var = marker.map(|name| (name, "synthetic"));
        let client = fake.client_with_env(project.path(), args, var);
        assert_eq!(discover(&client, None, SystemTime::UNIX_EPOCH), None);
        let direct = Running::spawn(
            std::process::Command::new(fake.direct_client("direct"))
                .args(args)
                .current_dir(project.path())
                .env("CODEX_HOME", &fake.home)
                .envs(var),
        );
        wait_until("the client holds its own root", || {
            discover(&direct, None, SystemTime::UNIX_EPOCH).as_ref() == Some(&fake.rollout)
        });
    }
    #[test]
    fn a_standalone_client_cannot_adopt_a_daemon_held_root() {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let _daemon = fake.serve(project.path());
        let client = fake.client(project.path(), &["resume", ID, "--no-daemon"]);
        assert_eq!(discover(&client, None, SystemTime::UNIX_EPOCH), None);
    }

    #[rstest]
    #[case::literal(None, true)]
    #[case::symlink(Some(true), true)]
    #[case::unrelated_script(Some(false), false)]
    fn a_wrapper_can_use_its_native_childs_resume_but_cannot_report_for_it(
        #[case] linked_entry: Option<bool>,
        #[case] trusted_wrapper: bool,
    ) {
        let fake = FakeCodex::new(ID, "gpt-5.4", true);
        let project = TempDir::new();
        let _daemon = fake.serve(project.path());
        let native = fake.native("wrapped");
        let mut launcher = match linked_entry {
            None => std::process::Command::new(&fake.script),
            Some(linked) => node_launcher(project.path(), linked),
        };
        let client = Running::spawn(
            launcher.arg(&native).args(["resume", ID]).current_dir(project.path()).env("CODEX_HOME", &fake.home),
        );
        wait_until("the wrapper's native client is ready", || native.with_extension("pid").exists());
        let since = SystemTime::now();
        assert_eq!(discover(&client, None, since), trusted_wrapper.then(|| fake.rollout.clone()));
        assert_eq!(discover(&client, Some(ID), since), None);
        std::fs::remove_file(native.with_extension("hold")).expect("release the native client");
    }

    fn node_launcher(cwd: &Path, linked: bool) -> std::process::Command {
        let script = cwd.join("node_modules/@openai/codex/bin/codex.js");
        std::fs::create_dir_all(script.parent().expect("npm folder")).expect("create the npm package");
        std::fs::write(&script, "\"$1\" \"$2\" \"$3\" &\nwait\n").expect("write the npm script");
        let entry = cwd.join("codex");
        if linked {
            crate::os::fs::link_to(&script, entry).expect("point the npm entry at its script");
        } else {
            std::fs::copy(&script, entry).expect("copy the script outside the npm package");
        }
        let mut launcher = std::process::Command::new("/bin/sh");
        launcher.arg0("node").arg("./codex");
        launcher
    }

    #[rstest]
    #[case::mixed((Some(ID), None), (None, Some(B)), (true, true))]
    #[case::both_reported((None, Some(ID)), (None, Some(B)), (true, true))]
    #[case::both_explicit((Some(ID), None), (Some(B), None), (true, true))]
    #[case::one_proven((Some(ID), None), (None, None), (true, false))]
    #[case::neither_proven((None, None), (None, None), (false, false))]
    #[case::live_switch((Some(B), Some(ID)), (Some(ID), Some(B)), (true, true))]
    fn discovers_each_client_with_independent_evidence(
        #[case] (launch_a, report_a): (Option<&str>, Option<&str>),
        #[case] (launch_b, report_b): (Option<&str>, Option<&str>),
        #[case] (known_a, known_b): (bool, bool),
    ) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let other = root(&fake, B, &CONTEXT.replace(ID, B));
        let stale = root(&fake, C, &CONTEXT.replace(ID, C));
        let _daemon = fake.serve_roots(project.path(), &[&fake.rollout, &other, &stale]);
        let start = |id: Option<&str>| fake.client(project.path(), &id.map_or_else(Vec::new, |id| vec!["resume", id]));
        let first = start(launch_a);
        let second = start(launch_b);
        let same = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10_000);
        set_time(&fake.rollout, same);
        set_time(&other, same);
        assert_pair(
            &first,
            &second,
            (report_a, report_b),
            (known_a.then_some(&fake.rollout), known_b.then_some(&other)),
        );
        set_time(&fake.rollout, same + std::time::Duration::from_secs(5));
        assert_pair(
            &first,
            &second,
            (report_a, report_b),
            (known_a.then_some(&fake.rollout), known_b.then_some(&other)),
        );
    }

    #[test]
    fn a_switched_cross_folder_owner_does_not_lend_its_rollout() {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let other = root(&fake, B, &CONTEXT.replace(ID, B));
        let _daemon = fake.serve_roots(project.path(), &[&fake.rollout, &other]);
        let owner = fake.client(fake.dir.path(), &["resume", ID]);
        let fresh = fake.agent(project.path());
        let since = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(60);
        set_time(&fake.rollout, SystemTime::UNIX_EPOCH);
        assert_eq!(discover(&owner, Some(B), since), Some(other));
        assert_eq!(discover(&fresh, None, since), None);
    }

    #[test]
    fn a_resume_with_a_prompt_resolves_its_own_thread() {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let _daemon = fake.serve(project.path());
        let owner = fake.client(fake.dir.path(), &["resume", ID, "continue here"]);
        assert_eq!(discover(&owner, None, SystemTime::now()), Some(fake.rollout.clone()));
    }

    #[rstest]
    #[case::no_id(&[])]
    #[case::unparsed(&["resume", "--unrecognized", ID])]
    fn a_fresh_pane_cannot_take_a_rollout_from_an_unproven_peer_in_another_folder(#[case] args: &[&str]) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let _daemon = fake.serve(project.path());
        let _peer = fake.client(fake.dir.path(), args);
        let fresh = fake.agent(project.path());
        let since = SystemTime::now();
        set_time(&fake.rollout, since);
        assert_eq!(discover(&fresh, None, since), None);
    }

    #[rstest]
    #[case::in_its_folder(true)]
    #[case::elsewhere(false)]
    fn overlap_before_the_daemon_opens_a_rollout_still_prevents_later_folder_matching(#[case] here: bool) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let other = fake.agent(if here { project.path() } else { fake.dir.path() });
        let client = fake.agent(project.path());
        let since = SystemTime::now();
        set_time(&fake.rollout, since);
        let mut fallback = Fallback::default();
        let lookup = Lookup::default();
        assert!(lookup.find(client.pid(), since, &mut fallback).is_none());
        drop(other);
        let _daemon = fake.serve(project.path());
        assert_eq!(discover(&client, None, since), Some(fake.rollout.clone()));
        assert!(lookup.find(client.pid(), since, &mut fallback).is_none());
    }

    fn begin(path: &Path, at: &str) {
        let text = std::fs::read_to_string(path).expect("read rollout");
        std::fs::write(path, text.replacen("2026-10-05T12:00:00.000Z", at, 1)).expect("stamp the header");
    }

    struct Folders {
        fake: FakeCodex,
        here: TempDir,
        there: TempDir,
        other: PathBuf,
        since: SystemTime,
    }

    impl Folders {
        fn new() -> Self {
            let fake = FakeCodex::new(ID, "gpt-5.4", false);
            let other = root(&fake, B, &CONTEXT.replace(ID, B));
            let since = SystemTime::now() - std::time::Duration::from_secs(60);
            Self { fake, here: TempDir::new(), there: TempDir::new(), other, since }
        }

        fn poll(&self, client: &Running, fallback: &mut Fallback) -> Option<PathBuf> {
            Lookup::default().find(client.pid(), self.since, fallback).map(|found| found.path)
        }
    }

    #[test]
    fn two_new_chats_in_two_folders_are_each_found_and_stay_found() {
        let at = Folders::new();
        let (first, second) = (at.fake.agent(at.here.path()), at.fake.agent(at.there.path()));
        for path in [&at.fake.rollout, &at.other] {
            begin(path, "9999-01-01T00:00:00.000Z");
        }
        std::fs::write(
            &at.other,
            std::fs::read_to_string(&at.other)
                .expect("read")
                .replace("/tmp/project", &at.there.path().to_string_lossy()),
        )
        .expect("folder");
        let _daemon = at.fake.serve_roots(at.here.path(), &[&at.fake.rollout, &at.other]);
        let (mut one, mut two) = (Fallback::default(), Fallback::default());
        for _ in 0..2 {
            assert_eq!(at.poll(&first, &mut one), Some(at.fake.rollout.clone()));
            assert_eq!(at.poll(&second, &mut two), Some(at.other.clone()));
        }
    }

    #[rstest]
    #[case::alone(None, true)]
    #[case::beside_a_chat_elsewhere(Some(false), true)]
    #[case::beside_a_chat_in_its_folder(Some(true), false)]
    fn a_new_chat_replaces_the_resumed_one(#[case] peer: Option<bool>, #[case] followed: bool) {
        let at = Folders::new();
        begin(&at.other, "9999-01-01T00:00:00.000Z");
        let client = at.fake.client(at.here.path(), &["resume", ID]);
        let _peer = peer.map(|here| at.fake.agent(if here { at.here.path() } else { at.there.path() }));
        let mut fallback = Fallback::default();
        let daemon = at.fake.serve(at.here.path());
        assert_eq!(at.poll(&client, &mut fallback), Some(at.fake.rollout.clone()));
        drop(daemon);

        let daemon = at.fake.serve_roots(at.here.path(), &[&at.fake.rollout, &at.other]);
        let both = if followed { None } else { Some(at.fake.rollout.clone()) };
        assert_eq!(at.poll(&client, &mut fallback), both);
        set_time(&at.fake.rollout, SystemTime::UNIX_EPOCH);
        let one = if followed { &at.other } else { &at.fake.rollout };
        assert_eq!(at.poll(&client, &mut fallback).as_ref(), Some(one));
        drop(daemon);

        let _daemon = at.fake.serve_roots(at.here.path(), &[&at.other]);
        assert_eq!(at.poll(&client, &mut fallback), followed.then(|| at.other.clone()));
    }

    #[test]
    fn an_older_chat_of_the_folder_never_replaces_the_resumed_one() {
        let at = Folders::new();
        let client = at.fake.client(at.here.path(), &["resume", ID]);
        let mut fallback = Fallback::default();
        let daemon = at.fake.serve_roots(at.here.path(), &[&at.fake.rollout, &at.other]);
        set_time(&at.fake.rollout, SystemTime::UNIX_EPOCH);
        assert_eq!(at.poll(&client, &mut fallback), None);
        set_time(&at.other, SystemTime::UNIX_EPOCH);
        assert_eq!(at.poll(&client, &mut fallback), Some(at.fake.rollout.clone()));
        drop(daemon);

        let _daemon = at.fake.serve_roots(at.here.path(), &[&at.other]);
        assert_eq!(at.poll(&client, &mut fallback), None);
    }

    #[rstest]
    #[case::resumed_here(&["resume", ID])]
    #[case::another_folder(&["--cd", "/tmp"])]
    #[case::unparsed(&["--unrecognized"])]
    fn a_peer_elsewhere_that_may_work_in_this_folder_hides_its_new_chats(#[case] args: &[&str]) {
        let at = Folders::new();
        begin(&at.other, "9999-01-01T00:00:00.000Z");
        let _daemon = at.fake.serve_roots(at.here.path(), &[&at.fake.rollout, &at.other]);
        set_time(&at.fake.rollout, SystemTime::UNIX_EPOCH);
        let client = at.fake.agent(at.here.path());
        assert_eq!(at.poll(&client, &mut Fallback::default()), Some(at.other.clone()));
        let _peer = at.fake.client(at.there.path(), args);
        assert_eq!(at.poll(&client, &mut Fallback::default()), None);
    }

    #[rstest]
    #[case::login(&["login", "status"])]
    #[case::servers(&["mcp", "list"])]
    #[case::exec(&["exec", "say hi"])]
    fn a_command_without_a_chat_on_the_daemon_hides_nothing(#[case] args: &[&str]) {
        let at = Folders::new();
        let _daemon = at.fake.serve(at.here.path());
        let client = at.fake.agent(at.here.path());
        let _command = at.fake.client(at.here.path(), args);
        assert_eq!(at.poll(&client, &mut Fallback::default()), Some(at.fake.rollout.clone()));
    }

    #[test]
    fn a_helper_codex_runs_from_its_own_binary_hides_nothing() {
        let at = Folders::new();
        let _daemon = at.fake.serve(at.here.path());
        let client = at.fake.agent(at.here.path());
        let mut command = std::process::Command::new(at.fake.native("helper"));
        command.arg("--codex-run-as-fs-helper").current_dir("/").env_clear();
        let helper = Running::spawn(command.env("PATH", std::env::var_os("PATH").expect("a PATH")));
        wait_until("the helper runs", || process::args(helper.pid()).len() == 2);
        assert_eq!(at.poll(&client, &mut Fallback::default()), Some(at.fake.rollout.clone()));
    }

    #[rstest]
    #[case::picker(&["resume"])]
    #[case::last(&["resume", "--last"])]
    #[case::fork(&["fork", ID])]
    #[case::image(&["-i", "shot.png"])]
    #[case::feature(&["--enable", "web_search_request"])]
    #[case::options_after_the_prompt(&["fix it", "--search"])]
    fn a_lone_chat_is_found_by_folder_however_it_was_opened(#[case] args: &[&str]) {
        let at = Folders::new();
        let _daemon = at.fake.serve(at.here.path());
        let client = at.fake.client(at.here.path(), args);
        assert_eq!(at.poll(&client, &mut Fallback::default()), Some(at.fake.rollout.clone()));
    }

    #[rstest]
    #[case::script_and_its_own_file(false, true)]
    #[case::script_and_the_daemon(false, false)]
    #[case::shim_and_its_own_file(true, true)]
    #[case::shim_and_the_daemon(true, false)]
    fn a_wrapper_named_codex_that_stays_in_front_leads_to_the_real_client(#[case] shim: bool, #[case] direct: bool) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let native = if direct { fake.direct_client("real") } else { fake.native("real") };
        let _daemon = (!direct).then(|| fake.serve(project.path()));
        let script = project.path().join("codex");
        write_executable(&script, &format!("#!/bin/sh\n'{}' \"$@\" &\nwait\n", native.display()));
        let mut launcher = std::process::Command::new(&script);
        if shim {
            launcher = std::process::Command::new("/bin/sh");
            launcher.arg0("codex").args(["-c", &format!("'{}' resume {ID} & wait", native.display())]);
        }
        let front =
            Running::spawn(launcher.args(["resume", ID]).current_dir(project.path()).env("CODEX_HOME", &fake.home));
        wait_until("the real client is found", || {
            discover(&front, None, SystemTime::now()).as_ref() == Some(&fake.rollout)
        });
        std::fs::remove_file(native.with_extension("hold")).expect("release the native client");
    }

    fn assert_pair(
        first: &Running,
        second: &Running,
        reports: (Option<&str>, Option<&str>),
        expected: (Option<&PathBuf>, Option<&PathBuf>),
    ) {
        let now = SystemTime::now();
        assert_eq!(discover(first, reports.0, now).as_ref(), expected.0);
        assert_eq!(discover(second, reports.1, now).as_ref(), expected.1);
    }

    fn set_time(path: &Path, time: SystemTime) {
        let times = std::fs::FileTimes::new().set_modified(time);
        std::fs::File::open(path).expect("open rollout").set_times(times).expect("set modified time");
    }

    #[rstest]
    #[case::empty("")]
    #[case::malformed("not a header\n")]
    #[case::filename_mismatch(&CONTEXT.replace(ID, B))]
    #[case::subagent(&CONTEXT.replace("\"cli\"", "{\"subagent\":{}}"))]
    fn exact_id_waits_for_a_valid_header_and_clears_when_the_daemon_exits(#[case] malformed: &str) {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let project = TempDir::new();
        let other = root(&fake, B, &CONTEXT.replace(ID, B));
        std::fs::write(&fake.rollout, malformed).expect("write incomplete rollout");
        let daemon = fake.serve_roots(project.path(), &[&fake.rollout, &other]);
        let client = fake.client(project.path(), &["resume", ID]);
        let now = SystemTime::now();
        assert_eq!(discover(&client, None, now), None);
        std::fs::write(&fake.rollout, CONTEXT).expect("write header");
        assert_eq!(discover(&client, None, now), Some(fake.rollout.clone()));
        drop(daemon);
        assert_eq!(discover(&client, None, now), None);
    }

    #[test]
    fn duplicate_ids_and_conflicting_live_daemon_pids_are_unresolved() {
        let fake = FakeCodex::new(ID, "gpt-5.4", false);
        let duplicate = root(&fake, &format!("{ID}_suffix"), CONTEXT);
        let project = TempDir::new();
        let client = fake.client(project.path(), &["resume", ID]);
        let daemon = fake.serve_roots(project.path(), &[&fake.rollout, &duplicate]);
        let now = SystemTime::now();
        assert_eq!(discover(&client, None, now), None);
        drop(daemon);
        let _daemon = fake.serve(project.path());
        let state = fake.home.join("app-server-daemon");
        std::fs::write(state.join("app-server.pid"), format!("{{\"pid\":{}}}", client.pid())).expect("live wrong PID");
        assert_eq!(discover(&client, None, now), None);
        std::fs::remove_file(state.join("app-server.pid")).expect("remove wrong PID");
        std::fs::rename(state.join("daemon.pid"), state.join("app-server.pid")).expect("use legacy name");
        assert_eq!(discover(&client, None, now), Some(fake.rollout.clone()));
    }

    #[test]
    fn the_same_id_in_two_homes_can_only_match_the_clients_own_daemon() {
        let first = FakeCodex::new(ID, "gpt-5.4", false);
        let second = FakeCodex::new(ID, "gpt-5.4-mini", false);
        let project = TempDir::new();
        let one = first.serve(project.path());
        let _two = second.serve(project.path());
        let client = first.client(project.path(), &["resume", ID]);
        let now = SystemTime::now();
        assert_eq!(discover(&client, None, now), Some(first.rollout.clone()));
        std::fs::copy(
            second.home.join("app-server-daemon/daemon.pid"),
            first.home.join("app-server-daemon/daemon.pid"),
        )
        .expect("replace pid file with other home's daemon pid");
        assert_eq!(discover(&client, None, now), None);
        drop(one);
    }
}
