use std::process::{Child, Output, Stdio};

use serde_json::Value;

use super::*;

#[cfg(unix)]
fn script(text: &str) -> Vec<String> {
    ["sh", "-c", text].map(String::from).to_vec()
}

#[cfg(windows)]
fn script(text: &str) -> Vec<String> {
    ["cmd", "/d", "/c", text].map(String::from).to_vec()
}

#[cfg(unix)]
const SAYS_ITS_TURN: &str = "echo turn=$CORNERCASE_HEAVY; exit 3";
#[cfg(windows)]
const SAYS_ITS_TURN: &str = "echo turn=%CORNERCASE_HEAVY%& exit 3";
#[cfg(unix)]
const NO_TURN: &str = "turn=";
#[cfg(windows)]
const NO_TURN: &str = "turn=%CORNERCASE_HEAVY%";

fn heavy(session: &Session, words: &[String]) -> Output {
    let mut command = session.command();
    command.args(["heavy", "--"]).args(words);
    command.output().expect("run cornercase heavy")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn turns(session: &Session) -> Vec<Value> {
    let listed: Value = serde_json::from_str(&session.says(&["heavy", "--json"])).expect("a list");
    listed["turns"].as_array().cloned().unwrap_or_default()
}

#[test]
fn without_a_server_the_command_runs_without_a_turn_and_keeps_its_exit_code() {
    let session = Session::new();

    let out = heavy(&session, &script(SAYS_ITS_TURN));

    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(stderr(&out).contains("no cornercase server is running; running it without a turn"), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), NO_TURN);
}

#[test]
fn with_a_server_the_command_gets_a_turn_and_keeps_its_output_and_exit_code() {
    let session = Session::new();
    session.says(&["start-server"]);

    let out = heavy(&session, &script(SAYS_ITS_TURN));

    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "turn=1");
    assert!(stderr(&out).is_empty(), "{out:?}");
    wait_until("the turn is gone once the command ends", || turns(&session).is_empty());
}

#[test]
fn a_program_that_is_not_there_says_so_and_exits_with_127() {
    let session = Session::new();
    session.says(&["start-server"]);

    let out = heavy(&session, &["no-such-program-anywhere".to_string()]);

    assert_eq!(out.status.code(), Some(127), "{out:?}");
    assert!(stderr(&out).contains("cannot run no-such-program-anywhere"), "{out:?}");
}

#[test]
fn a_bot_is_refused_before_the_command_runs() {
    let session = Session::new();
    session.says(&["start-server"]);
    let marker = session.folder("flags").join("ran");

    let out = session
        .command()
        .env("CORNERCASE_BOT", "prs")
        .args(["heavy", "--"])
        .args(script(&format!("echo ran > {}", marker.display())))
        .output()
        .expect("run cornercase heavy");

    assert!(refused(&out, 2, "a bot cannot run a program through cornercase"), "{out:?}");
    assert!(!marker.exists());
    assert_eq!(turns(&session), Vec::<Value>::new());
}

#[cfg(unix)]
fn spawned(session: &Session, text: &str) -> Child {
    let mut command = session.command();
    command.args(["heavy", "--"]).args(script(text)).stdout(Stdio::piped()).stderr(Stdio::piped());
    command.spawn().expect("run cornercase heavy")
}

#[cfg(unix)]
fn signal(child: &Child, name: &str) {
    let sent = std::process::Command::new("kill").args([name, &child.id().to_string()]).status().expect("kill");
    assert!(sent.success(), "kill {name}");
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    std::process::Command::new("kill").args(["-0", pid]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(unix)]
mod ending {
    use std::io::{BufRead as _, BufReader};
    use std::os::unix::process::ExitStatusExt as _;

    use super::*;

    #[test]
    fn sigterm_reaches_the_command_and_ends_cornercase_heavy_by_it() {
        let session = Session::new();
        session.says(&["start-server"]);
        let mut child = spawned(&session, "echo $$; exec sleep 30");
        let mut pid = String::new();
        BufReader::new(child.stdout.take().expect("stdout")).read_line(&mut pid).expect("the command started");
        let pid = pid.trim().to_string();

        signal(&child, "-TERM");
        let status = child.wait().expect("it ends");

        assert_eq!(status.signal(), Some(15), "{status:?}");
        assert!(!alive(&pid), "the command {pid} still runs");
        wait_until("the turn is gone", || turns(&session).is_empty());
    }

    #[test]
    fn killing_a_waiting_or_a_running_one_frees_its_place() {
        let session = Session::new();
        std::fs::write(session.dir.join("config.json"), r#"{"heavy_memory": "100000GB"}"#).expect("write config");
        session.says(&["start-server"]);
        let done = session.folder("flags").join("done");
        let mut first = spawned(&session, &format!("while [ ! -e '{}' ]; do sleep 0.1; done", done.display()));
        wait_until("the first runs", || turns(&session).first().is_some_and(|t| t["state"] == "running"));
        let second = spawned(&session, "echo second=$CORNERCASE_HEAVY");
        wait_until("the second waits", || turns(&session).len() == 2);
        let mut third = spawned(&session, "echo third");
        wait_until("both wait", || turns(&session).len() == 3);

        signal(&third, "-KILL");
        third.wait().expect("the third ends");
        wait_until("the third's place is free", || turns(&session).len() == 2);
        signal(&first, "-KILL");
        first.wait().expect("the first ends");
        let out = second.wait_with_output().expect("the second ends");
        std::fs::write(&done, "").expect("the first's command may end");

        assert!(out.status.success(), "{out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "second=2");
    }
}

#[cfg(unix)]
mod priority {
    use super::*;

    fn nice_of_command_and_caller(session: &Session) -> (i32, i32) {
        let out = heavy(session, &script("ps -o nice= -p $$; ps -o nice= -p $PPID"));
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let read: Vec<i32> = text.split_whitespace().map(|n| n.parse().expect("a number")).collect();
        assert_eq!(read.len(), 2, "{text:?} {out:?}");
        (read[0], read[1])
    }

    #[test]
    fn the_command_runs_at_nice_10_or_lower_by_default() {
        let session = Session::new();
        session.says(&["start-server"]);

        let (command, caller) = nice_of_command_and_caller(&session);

        assert_eq!(command, caller.max(10));
    }

    #[test]
    fn with_the_setting_off_the_command_keeps_the_caller_s_priority() {
        let session = Session::new();
        std::fs::write(session.dir.join("config.json"), r#"{"heavy_low_priority": false}"#).expect("write config");
        session.says(&["start-server"]);

        let (command, caller) = nice_of_command_and_caller(&session);

        assert_eq!(command, caller);
    }
}

#[cfg(unix)]
mod waiting {
    use super::*;

    #[test]
    fn a_second_command_waits_says_why_and_starts_when_started_by_hand() {
        let session = Session::new();
        session.says(&["start-server"]);
        let done = session.folder("flags").join("done");
        let first = spawned(&session, &format!("while [ ! -e '{}' ]; do sleep 0.1; done", done.display()));
        wait_until("the first runs", || turns(&session).first().is_some_and(|t| t["state"] == "running"));

        let second = spawned(&session, "echo second=$CORNERCASE_HEAVY");
        wait_until("the second waits", || turns(&session).get(1).is_some_and(|t| t["state"] == "waiting"));
        let listed = session.says(&["heavy"]);
        assert!(listed.lines().nth(1).is_some_and(|line| line.starts_with("2  waiting")), "{listed}");

        session.says(&["heavy", "start", "2"]);
        let out = second.wait_with_output().expect("the second ends");

        assert!(out.status.success(), "{out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "second=2");
        let said = stderr(&out);
        assert!(said.contains("cornercase: waiting for room: 1st in line"), "{said}");
        assert!(said.contains("cornercase: starting after"), "{said}");

        std::fs::write(&done, "").expect("the first may end");
        let mut first = first;
        let status = first.wait().expect("the first ends");
        assert!(status.success());
        let mut rest = String::new();
        first.stderr.take().expect("stderr").read_to_string(&mut rest).expect("read");
        assert!(rest.is_empty(), "{rest}");
    }
}

#[cfg(unix)]
mod learning {
    use super::*;

    const LEARNED: &str = "sleep 2";

    #[test]
    fn a_command_run_a_few_times_counts_what_it_measured_and_can_be_forgotten() {
        let session = Session::new();
        session.says(&["start-server"]);
        for _ in 0..3 {
            assert!(heavy(&session, &script(LEARNED)).status.success());
        }
        let done = session.folder("flags").join("done");
        let first = spawned(&session, &format!("while [ ! -e '{}' ]; do sleep 0.1; done", done.display()));
        wait_until("the first runs", || turns(&session).first().is_some_and(|t| t["state"] == "running"));

        let second = spawned(&session, LEARNED);
        wait_until("the second waits", || turns(&session).get(1).is_some_and(|t| t["state"] == "waiting"));
        let waiting = turns(&session)[1].clone();
        assert_eq!(waiting["source"], "measured", "{waiting}");
        assert!(waiting["takes"].is_u64(), "{waiting}");
        assert!(session.says(&["heavy"]).contains("(measured)"));

        assert_eq!(session.says(&["heavy", "forget"]).trim(), "forgot what was measured for 1 command");
        session.wait_for_file("server.heavy.json", "what was measured is saved", |saved| saved.contains("commands"));
        let saved = std::fs::read_to_string(session.dir.join("server.heavy.json")).expect("server.heavy.json");
        assert!(!saved.contains("sleep"), "{saved}");

        std::fs::write(&done, "").expect("the first may end");
        let mut first = first;
        assert!(first.wait().expect("the first ends").success());
        assert!(second.wait_with_output().expect("the second ends").status.success());
    }
}
