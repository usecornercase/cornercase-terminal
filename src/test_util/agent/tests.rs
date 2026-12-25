use super::*;
use crate::process;
use crate::test_util::{Running, TempDir, fake_agent, signal, wait_until};

fn plays(part: &str, args: &[&str]) -> Option<i32> {
    let dir = TempDir::new();
    let program = dir.path().join("codex");
    std::fs::write(program.with_extension("plays"), part).expect("write the part");
    play(&program, &args.iter().map(ToString::to_string).collect::<Vec<_>>())
}

#[test]
fn a_program_with_no_part_plays_none() {
    assert_eq!(play(&TempDir::new().path().join("codex"), &[]), None);
}

#[test]
fn a_part_it_does_not_know_ends_it() {
    assert_eq!(plays("sings", &[]), Some(MISCAST));
}

#[test]
fn a_wrapper_runs_its_own_words_and_then_its_arguments_and_ends_like_them() {
    assert_eq!(plays("runs\n/bin/sh\n-c\nexit $(($1 + $2))\nsh\n4", &["3"]), Some(7));
}

#[test]
fn it_holds_its_files_until_told_to_hold_others_and_quits_when_told() {
    let dir = TempDir::new();
    let [first, second, third] = ["first", "second", "third"].map(|name| dir.path().join(name));
    for file in [&first, &second, &third] {
        std::fs::write(file, "").expect("write a file to hold");
    }
    let program = dir.path().join("bin/codex");
    fake_agent(&program, "holds");
    let mut agent = Command::new(&program).args([&first, dir.path()]).spawn().expect("start the agent");
    let pid = i32::try_from(agent.id()).expect("a pid");
    let held = || {
        let open = process::open_files(pid);
        [&first, &second, &third].map(|file| open.contains(file))
    };
    wait_until("it holds its file", || held() == [true, false, false]);

    signal(dir.path(), "switch", &format!("{}\n{}", second.display(), third.display()));

    wait_until("it holds the others", || held() == [false, true, true]);
    signal(dir.path(), "quit", "");
    assert_eq!(agent.wait().expect("it ends").code(), Some(0));
}

#[test]
fn a_session_is_as_new_as_the_prompt_it_just_got() {
    let dir = TempDir::new();
    let session = dir.path().join("session.jsonl");
    std::fs::write(&session, "{}\n").expect("write the session");
    let before = SystemTime::now();

    records_prompt(&session, 0);

    let written = std::fs::metadata(&session).and_then(|meta| meta.modified()).expect("the write time");
    assert!(written >= before, "{:?} too old", before.duration_since(written));
}

#[test]
fn it_runs_with_the_variables_of_its_part_whatever_it_was_started_with() {
    let dir = TempDir::new();
    let program = dir.path().join("bin/codex");
    fake_agent(&program, "env FIRST=part\nenv SECOND=part\nholds");
    let agent = Running::spawn(Command::new(&program).arg(dir.path()).env_clear().env("SECOND", "given"));
    let own = |key: &str| process::env(agent.pid()).into_iter().find(|(k, _)| k == key).map(|(_, value)| value);

    wait_until("it has the first variable of its part", || own("FIRST").as_deref() == Some("part"));

    assert_eq!(own("SECOND").as_deref(), Some("part"));
}
