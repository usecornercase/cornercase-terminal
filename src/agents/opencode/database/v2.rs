use rusqlite::{Connection, Row, Statement, params};
use serde::Deserialize;
use serde_json::Value;

use super::{MESSAGES, Message, Part, Picked, Times, Tokens, exists, spoken};
use crate::agents::context::counting::{Record, Usage};
use crate::agents::context::message::{Each, Role};

const PARTS: &str = "session_part";
const ONGOING: &str = "tool-calls";

#[derive(Deserialize)]
struct Entry {
    time: Times,
    model: Option<Model>,
    tokens: Option<Tokens>,
    finish: Option<String>,
    status: Option<String>,
}

#[derive(Deserialize)]
struct Model {
    id: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
}

#[derive(Deserialize)]
struct Body {
    text: Option<String>,
    #[serde(default)]
    content: Vec<Value>,
    time: Option<Times>,
}

pub(super) fn read(connection: &Connection, id: &str) -> Option<(Vec<Message>, Vec<Record>)> {
    let mut statement = connection
        .prepare("SELECT id, type, data FROM session_message WHERE session_id = ?1 ORDER BY seq DESC LIMIT ?2")
        .ok()?;
    let rows: Vec<(String, String, Entry)> =
        statement.query_map(params![id, MESSAGES], entry).ok()?.flatten().flatten().collect();
    let counted = rows.iter().rev().filter_map(|(id, kind, entry)| counted(id, kind, entry)).collect();
    let mut messages: Vec<Message> = queued(connection, id).into_iter().collect();
    messages.extend(rows.into_iter().filter_map(|(_, kind, entry)| message(&kind, entry)));
    Some((messages, counted))
}

fn entry(row: &Row<'_>) -> rusqlite::Result<Option<(String, String, Entry)>> {
    let (id, kind, data): (String, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
    Ok(serde_json::from_str(&data).ok().map(|entry| (id, kind, entry)))
}

fn queued(connection: &Connection, id: &str) -> Option<Message> {
    let newest = "SELECT MAX(time_created) FROM session_inbox WHERE session_id = ?1 AND type = 'user'";
    let created: Option<i64> = connection.query_row(newest, params![id], |row| row.get(0)).ok()?;
    let time = Times { created: Some(u64::try_from(created?).ok()?), completed: None };
    Some(Message { role: Some("user".into()), time: Some(time), ..Message::default() })
}

fn message(kind: &str, entry: Entry) -> Option<Message> {
    let role = |name: &str| Some(name.to_string());
    let (model, provider) = entry.model.map(|model| (model.id, model.provider)).unwrap_or_default();
    let ended = Times { completed: entry.time.created, ..entry.time };
    Some(match kind {
        "user" => Message { role: role("user"), time: Some(entry.time), ..Message::default() },
        "assistant" => {
            let completed = entry.time.completed.filter(|_| entry.finish.as_deref() != Some(ONGOING));
            let time = Some(Times { completed, ..entry.time });
            Message { role: role("assistant"), provider, model, time, tokens: entry.tokens, ..Message::default() }
        }
        "compaction" if entry.status.as_deref() == Some("completed") => Message {
            role: role("assistant"),
            time: Some(ended),
            tokens: Some(Tokens { output: 1, ..Tokens::default() }),
            summary: Some(Value::Bool(true)),
            ..Message::default()
        },
        "idle" => Message { role: role("assistant"), time: Some(ended), ..Message::default() },
        "model-switched" => Message { picked: Some(Picked { provider, model }), ..Message::default() },
        _ => return None,
    })
}

fn counted(id: &str, kind: &str, entry: &Entry) -> Option<Record> {
    let (at, usage) = match kind {
        "user" => (entry.time.created?, Usage::Prompt),
        "assistant" => (entry.time.completed?, Usage::Completed(entry.tokens.as_ref()?.counted())),
        "compaction" => (entry.time.created?, Usage::Completed(entry.tokens.as_ref()?.counted())),
        _ => return None,
    };
    Some(Record { at: super::at(at)?, id: id.into(), usage })
}

pub(super) fn said_all(connection: &Connection, session: &str, each: Each) -> rusqlite::Result<()> {
    let mut messages = connection.prepare(
        "SELECT id, type, data FROM session_message WHERE session_id = ?1 AND type IN ('user', 'assistant') \
         ORDER BY seq DESC",
    )?;
    let select = format!("SELECT data FROM {PARTS} WHERE message_id = ?1 AND type = 'text' ORDER BY ordinal");
    let mut parts = exists(connection, PARTS)?.then(|| connection.prepare(&select)).transpose()?;
    let mut rows = messages.query(params![session])?;
    while let Some(row) = rows.next()? {
        let (id, kind, data): (String, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        let Ok(message) = serde_json::from_str::<Body>(&data) else { continue };
        let role = if kind == "user" { Role::Prompt } else { Role::Reply };
        let mut texts: Vec<String> = message.text.into_iter().collect();
        texts.extend(
            message.content.into_iter().filter_map(|part| serde_json::from_value(part).ok()).filter_map(Part::said),
        );
        if let Some(parts) = &mut parts {
            texts.extend(written(parts, &id)?);
        }
        if spoken(role, texts, message.time).is_some_and(|spoken| !each(spoken)) {
            break;
        }
    }
    Ok(())
}

fn written(parts: &mut Statement<'_>, message: &str) -> rusqlite::Result<Vec<String>> {
    let rows = parts.query_map(params![message], |row| row.get::<_, String>(0))?;
    Ok(rows.flatten().filter_map(|data| serde_json::from_str::<Part>(&data).ok()).filter_map(Part::said).collect())
}

#[cfg(test)]
mod tests;
