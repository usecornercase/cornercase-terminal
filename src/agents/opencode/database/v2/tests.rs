#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::agents::context::counting::Usage;
use crate::agents::context::message::Role;
use crate::agents::context::{Compaction, Context};
use crate::agents::opencode::database::{Models, Session, look, said_all};
use crate::agents::opencode::fake::{FakeOpencode, Running};
use crate::test_util::{TempDir, fixture};

const TURN: &str = fixture!("opencode/2.6.1/turn.jsonl");
const WORKING: &str = fixture!("opencode/2.6.1/working.jsonl");
const COMPACTION: &str = fixture!("opencode/2.6.1/compaction.jsonl");
const V1_REPLY: &str = fixture!("opencode/1.18.35/reply.jsonl");
const V1_PARTS: &str = fixture!("opencode/1.18.35/reply-parts.jsonl");
const ASKED: &str = "Run the shell command 'cat a.txt' then reply with exactly: the file says alpha";
const SESSION: &str = FakeOpencode::SESSION;

struct Chat {
    window: Running,
    service: Running,
    fake: FakeOpencode,
    project: TempDir,
    _home: TempDir,
}

impl Chat {
    fn new() -> Self {
        let (fake, project, home) = (FakeOpencode::new(), TempDir::new(), TempDir::new());
        fake.upgrade();
        let service = fake.service(home.path());
        Self { window: fake.window(project.path()), service, fake, project, _home: home }
    }

    fn write(&self, rows: &str) {
        self.fake.write_v2(SESSION, self.project.path(), rows);
    }

    fn run(&self, statement: &str) {
        rusqlite::Connection::open(&self.fake.database)
            .and_then(|db| db.execute_batch(statement))
            .expect("change the database");
    }

    fn look(&self) -> Option<Session> {
        look(self.window.pid(), UNIX_EPOCH, &mut Models::default())
    }

    fn session(&self) -> Session {
        self.look().expect("the session is found")
    }

    fn heard(&self) -> Vec<(Role, String)> {
        heard(&self.fake.database)
    }
}

fn heard(database: &Path) -> Vec<(Role, String)> {
    let mut heard = Vec::new();
    said_all(database, SESSION, &mut |spoken| {
        heard.push((spoken.role, spoken.said.text));
        true
    })
    .expect("read the database");
    heard
}

fn at(ms: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(ms)
}

#[test]
fn every_message_comes_newest_first_with_its_role() {
    let chat = Chat::new();
    chat.write(TURN);

    assert_eq!(chat.heard(), [(Role::Reply, "the file says alpha".into()), (Role::Prompt, ASKED.into())]);
}

#[test]
fn a_reply_is_dated_when_it_ended() {
    let chat = Chat::new();
    chat.write(TURN);
    let mut written = None;

    said_all(&chat.fake.database, SESSION, &mut |spoken| {
        written = spoken.said.written;
        false
    })
    .expect("read the database");

    assert_eq!(written.as_deref(), Some("2026-12-19T14:48:26.940Z"));
}

#[test]
fn a_reply_written_before_the_parts_had_a_table_is_read_from_its_message() {
    let chat = Chat::new();
    let inline = r#"{"id":"msg_1","type":"assistant","data":{"time":{"created":1,"completed":2},"content":[{"type":"reasoning","text":"Hm."},{"type":"text","text":"Done."}]}}"#;
    chat.write(inline);
    assert_eq!(chat.heard(), [(Role::Reply, "Done.".into())]);

    chat.run("DROP TABLE session_part;");
    assert_eq!(chat.heard(), [(Role::Reply, "Done.".into())]);
}

#[test]
fn a_compaction_summary_is_not_a_message() {
    let chat = Chat::new();
    chat.write(TURN);
    chat.write(COMPACTION);

    assert_eq!(chat.heard().len(), 2);
}

#[test]
fn the_turn_lasts_until_the_session_is_idle() {
    let chat = Chat::new();
    let steps: Vec<&str> = TURN.lines().collect();
    let mut turns = vec![chat.session().turn];
    for step in steps {
        chat.write(step);
        turns.push(chat.session().turn);
    }
    chat.write(WORKING);
    turns.push(chat.session().turn);

    assert_eq!(turns, [false, true, true, false, false, true]);
}

#[test]
fn an_interrupted_turn_is_over() {
    let chat = Chat::new();
    chat.write(WORKING);
    chat.write(r#"{"id":"msg_9","type":"idle","data":{"time":{"created":9},"outcome":"interrupted"}}"#);

    assert!(!chat.session().turn);
}

#[test]
fn the_model_shows_its_id_and_a_switch_shows_at_once() {
    let chat = Chat::new();
    chat.write(TURN);
    let shown = |model: &str| Some(Context { model: model.into(), percent: None });
    assert_eq!(chat.session().context, shown("deepseek/deepseek-v4.1-flash-1214"));

    chat.write(
        r#"{"id":"msg_9","type":"model-switched","data":{"time":{"created":9},"model":{"id":"opus","providerID":"a"}}}"#,
    );
    assert_eq!(chat.session().context, shown("opus"));
}

#[test]
fn a_prompt_queued_while_it_works_is_already_sent() {
    let chat = Chat::new();
    chat.write(WORKING);
    assert_eq!(chat.session().prompted, Some(at(1_797_691_707_267)));

    chat.run(
        "INSERT INTO session_inbox (id, session_id, type, payload, delivery, enqueued_seq, time_created) \
         VALUES ('msg_9', 'ses_fake', 'user', '{}', 'steer', 1, 1797691710306);",
    );

    assert_eq!(chat.session().prompted, Some(at(1_797_691_710_306)));
}

#[test]
fn a_compaction_hides_the_percentage_until_a_reply_follows() {
    let chat = Chat::new();
    chat.write(TURN);
    chat.write(COMPACTION);
    assert_eq!(chat.session().compaction, Compaction { at: Some(at(1_797_691_715_000)), hides: true });

    chat.write(&TURN.replace("msg_", "later_"));

    assert!(!chat.session().compaction.hides);
}

#[test]
fn prompts_and_ended_steps_are_counted_once_each() {
    let chat = Chat::new();
    chat.write(TURN);
    chat.write(WORKING);

    let counted = chat.session().counted;

    let ids: Vec<(&str, bool)> = counted.iter().map(|r| (r.id.as_str(), r.usage == Usage::Prompt)).collect();
    assert_eq!(ids, [("msg_000000", true), ("msg_000001", false), ("msg_000002", false), ("msg_000004", true)]);
}

#[test]
fn a_subagents_session_is_not_the_pane() {
    let chat = Chat::new();
    chat.write(TURN);
    chat.fake.write_v2("ses_child", chat.project.path(), &WORKING.replace("msg_", "child_"));
    chat.run("UPDATE session_v2 SET parent_id = 'ses_fake', time_updated = time_updated + 9 WHERE id = 'ses_child';");

    assert!(!chat.session().turn);
}

#[test]
fn two_windows_in_one_folder_show_nothing() {
    let chat = Chat::new();
    chat.write(TURN);
    let other = chat.fake.window(chat.project.path());

    assert_eq!(chat.look(), None);
    drop(other);
    assert!(chat.look().is_some());
}

#[test]
fn the_service_in_the_windows_folder_is_not_another_opencode() {
    let chat = Chat::new();
    let home = crate::process::cwd(chat.service.pid()).expect("the service's folder");
    let window = chat.fake.window(&home);
    chat.fake.write_v2(SESSION, &home, TURN);

    assert!(look(window.pid(), UNIX_EPOCH, &mut Models::default()).is_some_and(|session| session.place.is_some()));
}

#[test]
fn a_standalone_window_is_read_in_the_folder_it_opened() {
    let (fake, launched, project) = (FakeOpencode::new(), TempDir::new(), TempDir::new());
    fake.upgrade();
    let window = fake.standalone(launched.path(), project.path());
    fake.write_v2(SESSION, project.path(), TURN);

    let place = look(window.pid(), UNIX_EPOCH, &mut Models::default()).and_then(|session| session.place);

    assert_eq!(place.map(|place| place.id).as_deref(), Some(SESSION));
}

#[test]
fn a_database_both_versions_used_is_read_where_the_session_was_last_written() {
    let chat = Chat::new();
    chat.fake.write(SESSION, chat.project.path(), V1_REPLY);
    chat.fake.parts(SESSION, "msg_000001", V1_PARTS);
    let old = "The login form now checks the password.\n\nTests pass.";
    assert!(chat.session().place.is_some());
    assert_eq!(chat.heard(), [(Role::Reply, old.into())]);

    chat.write(TURN);
    chat.run("UPDATE session SET time_updated = 1;");
    assert_eq!(chat.heard().len(), 2);

    chat.run("UPDATE session_v2 SET time_updated = 0;");
    assert_eq!(chat.heard(), [(Role::Reply, old.into())]);
}
