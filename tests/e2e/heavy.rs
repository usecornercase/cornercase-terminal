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

#[cfg(unix)]
mod waiting {
    use super::*;

    fn spawned(session: &Session, text: &str) -> Child {
        let mut command = session.command();
        command.args(["heavy", "--"]).args(script(text)).stdout(Stdio::piped()).stderr(Stdio::piped());
        command.spawn().expect("run cornercase heavy")
    }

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
