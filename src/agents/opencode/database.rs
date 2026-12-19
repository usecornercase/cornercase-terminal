use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Deserialize;
use serde_json::Value;

use crate::agents::context::counting::{Record, Usage};
use crate::agents::context::discovery::{folder, variable};
use crate::agents::context::message::{self, Each, Role, Said, Spoken};
use crate::agents::context::{Compaction, Context, percent};
use crate::agents::opencode::{NAME, holder};
use crate::error::{self, Error};
use crate::time::Stamp;
use crate::{paths, process};

const BUSY_FOR: Duration = Duration::from_millis(100);
const MESSAGES: i64 = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::agents) struct Session {
    pub(crate) turn: bool,
    pub(crate) context: Option<Context>,
    pub(crate) compaction: Compaction,
    pub(crate) prompted: Option<SystemTime>,
    pub(crate) place: Option<Place>,
    pub(crate) counted: Vec<Record>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents) struct Place {
    pub(crate) database: PathBuf,
    pub(crate) id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tables {
    V1,
    V2,
}

impl Tables {
    fn session(self) -> &'static str {
        match self {
            Self::V1 => "session",
            Self::V2 => "session_v2",
        }
    }
}

#[derive(Debug, Default)]
pub(in crate::agents) struct Models {
    last: Option<(Key, Option<Model>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    file: Option<(PathBuf, SystemTime)>,
    provider: String,
    model: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Model {
    name: String,
    window: Option<u64>,
}

impl Models {
    fn find(&mut self, file: Option<&Path>, provider: &str, model: &str) -> Option<Model> {
        let file = file.and_then(|path| Some((path.to_path_buf(), std::fs::metadata(path).ok()?.modified().ok()?)));
        let key = Key { file, provider: provider.to_string(), model: model.to_string() };
        if self.last.as_ref().is_none_or(|(last, _)| *last != key) {
            let found = key.file.as_ref().and_then(|(path, _)| read_model(path, provider, model));
            self.last = Some((key, found));
        }
        self.last.as_ref().and_then(|(_, found)| found.clone())
    }
}

#[derive(Deserialize)]
struct Provider {
    #[serde(default)]
    models: HashMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    name: Option<String>,
    limit: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    context: Option<u64>,
}

fn read_model(path: &Path, provider: &str, model: &str) -> Option<Model> {
    let mut providers: HashMap<String, Provider> =
        serde_json::from_reader(BufReader::new(File::open(path).ok()?)).ok()?;
    let entry = providers.remove(provider)?.models.remove(model)?;
    Some(Model {
        name: entry.name.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| model.to_string()),
        window: entry.limit.and_then(|limit| limit.context).filter(|window| *window > 0),
    })
}

pub(in crate::agents) fn model_ids() -> Vec<String> {
    let var = |name| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let path = var("OPENCODE_MODELS_PATH").or_else(|| {
        let cache = var("XDG_CACHE_HOME").or_else(|| var(paths::HOME_VAR).map(|home| home.join(".cache")))?;
        Some(cache.join(NAME).join("models.json"))
    });
    path.map(|path| ids_in(&path)).unwrap_or_default()
}

fn ids_in(path: &Path) -> Vec<String> {
    let Ok(file) = File::open(path) else { return Vec::new() };
    let Ok(providers) = serde_json::from_reader::<_, HashMap<String, Provider>>(BufReader::new(file)) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = providers
        .into_iter()
        .flat_map(|(provider, ids)| ids.models.into_keys().map(move |model| format!("{provider}/{model}")))
        .collect();
    ids.sort();
    ids
}

pub(in crate::agents) fn look(pid: i32, since: SystemTime, models: &mut Models) -> Option<Session> {
    let held = holder::held(pid)?;
    let cwd = folder(held.client)?;
    if holder::shared(pid, &held, &cwd) {
        return None;
    }
    let connection = open(&held.database).ok()?;
    let since = i64::try_from(since.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()?;
    let Some((tables, id)) = session(&connection, &cwd, since).ok()? else { return Some(Session::default()) };
    let file = models_file(held.holder);
    let session = match tables {
        Tables::V1 => read(&messages(&connection, &id)?, models, file.as_deref()),
        Tables::V2 => {
            let (messages, counted) = v2::read(&connection, &id)?;
            shown(&messages, counted, models, file.as_deref())
        }
    };
    Some(Session { place: Some(Place { database: held.database, id }), ..session })
}

fn open(database: &Path) -> rusqlite::Result<Connection> {
    let connection =
        Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    connection.busy_timeout(BUSY_FOR)?;
    Ok(connection)
}

fn models_file(pid: i32) -> Option<PathBuf> {
    let env = process::env(pid);
    let var = |name| variable(&env, name).map(PathBuf::from);
    let path = var("OPENCODE_MODELS_PATH").or_else(|| {
        let cache = var("XDG_CACHE_HOME").or_else(|| var(paths::HOME_VAR).map(|home| home.join(".cache")))?;
        Some(cache.join(NAME).join("models.json"))
    })?;
    if path.is_absolute() { Some(path) } else { Some(process::cwd(pid)?.join(path)) }
}

fn exists(connection: &Connection, table: &str) -> rusqlite::Result<bool> {
    connection.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?.exists(params![table])
}

fn sessions(connection: &Connection) -> rusqlite::Result<Vec<Tables>> {
    let mut found = Vec::new();
    for tables in [Tables::V1, Tables::V2] {
        if exists(connection, tables.session())? {
            found.push(tables);
        }
    }
    if found.is_empty() { Err(rusqlite::Error::QueryReturnedNoRows) } else { Ok(found) }
}

fn session(connection: &Connection, cwd: &Path, since: i64) -> rusqlite::Result<Option<(Tables, String)>> {
    let mut newest = None;
    for tables in sessions(connection)? {
        newest = newest.max(session_in(connection, tables, cwd, since)?.map(|(updated, id)| (updated, tables, id)));
    }
    Ok(newest.map(|(_, tables, id)| (tables, id)))
}

fn session_in(
    connection: &Connection,
    tables: Tables,
    cwd: &Path,
    since: i64,
) -> rusqlite::Result<Option<(i64, String)>> {
    let mut statement = connection.prepare(&format!(
        "SELECT time_updated, id, directory FROM {} WHERE parent_id IS NULL AND time_archived IS NULL \
         AND time_updated >= ?1 ORDER BY time_updated DESC",
        tables.session()
    ))?;
    let rows: Vec<(i64, String, String)> = statement
        .query_map(params![since], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let here = |directory: &str| Path::new(directory).canonicalize().ok().as_deref() == Some(cwd);
    Ok(rows.into_iter().find_map(|(updated, id, directory)| here(&directory).then_some((updated, id))))
}

fn tables_of(connection: &Connection, session: &str) -> rusqlite::Result<Tables> {
    let mut newest = None;
    for tables in sessions(connection)? {
        let select = format!("SELECT time_updated FROM {} WHERE id = ?1", tables.session());
        let updated: Option<i64> = connection.query_row(&select, params![session], |row| row.get(0)).optional()?;
        newest = newest.max(updated.map(|updated| (updated, tables)));
    }
    Ok(newest.map_or(Tables::V1, |(_, tables)| tables))
}

fn messages(connection: &Connection, id: &str) -> Option<Vec<String>> {
    let mut statement = connection
        .prepare("SELECT data FROM message WHERE session_id = ?1 ORDER BY time_created DESC, id DESC LIMIT ?2")
        .ok()?;
    let rows = statement.query_map(params![id, MESSAGES], |row| row.get::<_, String>(0)).ok()?;
    Some(rows.flatten().collect())
}

#[derive(Debug, Default, Deserialize)]
struct Message {
    role: Option<String>,
    #[serde(rename = "providerID")]
    provider: Option<String>,
    #[serde(rename = "modelID")]
    model: Option<String>,
    #[serde(rename = "model")]
    picked: Option<Picked>,
    time: Option<Times>,
    tokens: Option<Tokens>,
    summary: Option<Value>,
}

#[derive(Debug, Default, Deserialize)]
struct Picked {
    #[serde(rename = "providerID")]
    provider: Option<String>,
    #[serde(rename = "modelID")]
    model: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
struct Times {
    created: Option<u64>,
    completed: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Tokens {
    input: u64,
    output: u64,
    reasoning: u64,
    cache: Cache,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Cache {
    read: u64,
    write: u64,
}

impl Tokens {
    fn counted(&self) -> crate::agents::stats::Tokens {
        crate::agents::stats::Tokens {
            input: self.input,
            out: self.output.saturating_add(self.reasoning),
            cache_read: self.cache.read,
            cache_write: self.cache.write,
        }
    }
}

impl Message {
    fn assistant(&self) -> bool {
        self.role.as_deref() == Some("assistant")
    }

    fn key(&self) -> Option<(&str, &str)> {
        let (provider, model) = if self.assistant() {
            (self.provider.as_deref(), self.model.as_deref())
        } else {
            let picked = self.picked.as_ref()?;
            (picked.provider.as_deref(), picked.model.as_deref())
        };
        Some((provider?, model.filter(|m| !m.trim().is_empty())?))
    }

    fn summarizes(&self) -> bool {
        self.assistant() && self.summary == Some(Value::Bool(true))
    }

    fn used(&self) -> Option<u64> {
        let tokens = self.tokens.as_ref().filter(|t| t.output > 0)?;
        let used = [tokens.input, tokens.output, tokens.reasoning, tokens.cache.read, tokens.cache.write]
            .into_iter()
            .fold(0_u64, u64::saturating_add);
        (used > 0).then_some(used)
    }
}

#[derive(Deserialize)]
struct Part {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
    synthetic: Option<bool>,
}

impl Part {
    fn said(self) -> Option<String> {
        self.text.filter(|_| self.kind.as_deref() == Some("text") && self.synthetic != Some(true))
    }
}

fn at(ms: u64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(Duration::from_millis(ms))
}

fn spoken(role: Role, texts: Vec<String>, time: Option<Times>) -> Option<Spoken> {
    let text = message::joined(texts)?;
    let written = time.and_then(|time| at(time.completed.or(time.created)?)).map(|at| Stamp(at).to_string());
    Some(Spoken { role, said: Said { text, written } })
}

pub(in crate::agents) fn last_message(database: &Path, session: &str) -> error::Result<Option<Said>> {
    let mut found = None;
    said_all(database, session, &mut |spoken| {
        found = (spoken.role == Role::Reply).then_some(spoken.said);
        found.is_none()
    })?;
    Ok(found)
}

pub(in crate::agents) fn said_all(database: &Path, session: &str, each: Each) -> error::Result<()> {
    said_in(database, session, each).map_err(|e| Error::Record { path: database.to_path_buf(), cause: e.to_string() })
}

fn said_in(database: &Path, session: &str, each: Each) -> rusqlite::Result<()> {
    let connection = open(database)?;
    match tables_of(&connection, session)? {
        Tables::V1 => said_in_v1(&connection, session, each),
        Tables::V2 => v2::said_all(&connection, session, each),
    }
}

fn said_in_v1(connection: &Connection, session: &str, each: Each) -> rusqlite::Result<()> {
    let mut messages =
        connection.prepare("SELECT id, data FROM message WHERE session_id = ?1 ORDER BY time_created DESC, id DESC")?;
    let mut parts = connection.prepare("SELECT data FROM part WHERE message_id = ?1 ORDER BY id")?;
    let mut rows = messages.query(params![session])?;
    while let Some(row) = rows.next()? {
        let (id, data): (String, String) = (row.get(0)?, row.get(1)?);
        let said: Value = serde_json::from_str(&data).unwrap_or_default();
        let role = match said["role"].as_str() {
            Some("user") => Role::Prompt,
            Some("assistant") if said["summary"] != true => Role::Reply,
            _ => continue,
        };
        let texts = parts
            .query_map(params![id], |row| row.get::<_, String>(0))?
            .flatten()
            .filter_map(|data| serde_json::from_str::<Part>(&data).ok())
            .filter_map(Part::said)
            .collect();
        if spoken(role, texts, Times::deserialize(&said["time"]).ok()).is_some_and(|spoken| !each(spoken)) {
            break;
        }
    }
    Ok(())
}

fn read(newest_first: &[String], models: &mut Models, file: Option<&Path>) -> Session {
    let messages: Vec<Message> = newest_first.iter().filter_map(|data| serde_json::from_str(data).ok()).collect();
    let counted = newest_first.iter().rev().filter_map(|data| counted(data)).collect();
    shown(&messages, counted, models, file)
}

fn shown(messages: &[Message], counted: Vec<Record>, models: &mut Models, file: Option<&Path>) -> Session {
    let turn = messages
        .iter()
        .find(|m| matches!(m.role.as_deref(), Some("user" | "assistant")))
        .is_some_and(|m| !m.assistant() || m.time.as_ref().is_none_or(|t| t.completed.is_none()));
    let context = messages.iter().find_map(Message::key).map(|(provider, model)| {
        let found = models.find(file, provider, model);
        let reply = messages.iter().find(|m| m.assistant() && m.used().is_some());
        let used =
            reply.filter(|reply| !reply.summarizes() && reply.key() == Some((provider, model))).and_then(Message::used);
        Context {
            model: found.as_ref().map_or_else(|| model.to_string(), |found| found.name.clone()),
            percent: used.zip(found.and_then(|found| found.window)).map(|(used, window)| percent(used, window)),
        }
    });
    let prompted = messages
        .iter()
        .filter(|m| m.role.as_deref() == Some("user"))
        .filter_map(|m| m.time.as_ref()?.created)
        .max()
        .and_then(|created| UNIX_EPOCH.checked_add(Duration::from_millis(created)));
    Session { turn, context, compaction: compaction(messages), prompted, place: None, counted }
}

fn compaction(newest_first: &[Message]) -> Compaction {
    let created = newest_first.iter().filter(|m| m.summarizes()).find_map(|m| m.time.as_ref()?.created);
    let at = created.and_then(|created| UNIX_EPOCH.checked_add(Duration::from_millis(created)));
    let hides = newest_first.iter().find(|m| m.assistant() && m.used().is_some()).is_some_and(Message::summarizes);
    Compaction { at, hides }
}

fn counted(data: &str) -> Option<Record> {
    let entry: Value = serde_json::from_str(data).ok()?;
    let id = entry["id"].as_str()?.into();
    let (ms, usage) = match entry["role"].as_str()? {
        "user" => (entry["time"]["created"].as_u64()?, Usage::Prompt),
        "assistant" => {
            let v = entry.get("tokens")?;
            let tokens = crate::agents::stats::Tokens {
                input: v["input"].as_u64().unwrap_or(0),
                out: v["output"].as_u64().unwrap_or(0).saturating_add(v["reasoning"].as_u64().unwrap_or(0)),
                cache_read: v["cache"]["read"].as_u64().unwrap_or(0),
                cache_write: v["cache"]["write"].as_u64().unwrap_or(0),
            };
            (entry["time"]["completed"].as_u64()?, Usage::Completed(tokens))
        }
        _ => return None,
    };
    Some(Record { at: UNIX_EPOCH.checked_add(Duration::from_millis(ms))?, id, usage })
}

mod v2;

#[cfg(test)]
mod tests;
