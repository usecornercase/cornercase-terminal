use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::agents::opencode::database::said_all;
use crate::test_util::{TempDir, fixture};

#[cfg(unix)]
mod running;

const TURN: &str = fixture!("opencode/2.6.1/turn.jsonl");
const WORKING: &str = fixture!("opencode/2.6.1/working.jsonl");
const ASKED: &str = "Run the shell command 'cat a.txt' then reply with exactly: the file says alpha";
const SESSION: &str = "ses_fake";

fn add_tables(database: &Path) {
    let schema = fixture!("opencode/2.6.1/schema.sql").replace("TABLE `project`", "TABLE IF NOT EXISTS `project`");
    let project = "INSERT OR IGNORE INTO project (id, worktree, time_created, time_updated, sandboxes) \
                   VALUES ('global', '/', 0, 0, '[]');";
    Connection::open(database)
        .and_then(|db| db.execute_batch(&schema).and_then(|()| db.execute_batch(project)))
        .expect("add the tables of 2.x");
}

fn write_rows(database: &Path, session: &str, folder: &Path, rows: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("time").as_millis();
    let db = Connection::open(database).expect("open the database");
    db.execute(
        "INSERT INTO session_v2 (id, project_id, slug, directory, version, time_created, time_updated) \
         VALUES (?1, 'global', 'fake', ?2, '2.6.1', ?3, ?3) \
         ON CONFLICT(id) DO UPDATE SET time_updated = excluded.time_updated",
        params![session, folder.to_string_lossy(), i64::try_from(now).expect("milliseconds")],
    )
    .expect("write the session");
    for row in rows.lines() {
        write_row(&db, session, &serde_json::from_str(row).expect("a row"));
    }
}

fn write_row(db: &Connection, session: &str, row: &Value) {
    db.execute(
        "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data) \
         SELECT ?1, ?2, ?3, COALESCE(MAX(seq), 0) + 1, 0, 0, ?4 FROM session_message",
        params![row["id"].as_str(), session, row["type"].as_str(), row["data"].to_string()],
    )
    .expect("write a message");
    for (ordinal, part) in (0_i64..).zip(row["parts"].as_array().into_iter().flatten()) {
        db.execute(
            "INSERT INTO session_part (message_id, session_id, ordinal, type, time_created, time_updated, data) \
             VALUES (?1, ?2, ?3, ?4, 0, 0, ?5)",
            params![row["id"].as_str(), session, ordinal, part["type"].as_str(), part.to_string()],
        )
        .expect("write a part");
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

#[test]
fn a_database_is_read_without_its_process() {
    let dir = TempDir::new();
    let database = dir.path().join("opencode.db");
    add_tables(&database);
    write_rows(&database, SESSION, dir.path(), TURN);
    write_rows(&database, SESSION, dir.path(), WORKING);

    let said = heard(&database);
    let connection = Connection::open(&database).expect("open the database");
    let (messages, counted) = read(&connection, SESSION).expect("read the session");

    assert_eq!(said[1..], [(Role::Reply, "the file says alpha".into()), (Role::Prompt, ASKED.into())]);
    assert_eq!((messages.len(), counted.len()), (6, 4));
}
