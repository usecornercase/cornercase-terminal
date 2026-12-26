use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::agents::context::counting::{self, Record, Usage};
use crate::agents::context::jsonl::{Tail, head};
use crate::agents::context::{Compaction, Context, percent};
use crate::time::Stamp;

mod argv;
mod locate;

pub(super) use locate::{Fallback, Lookup, Selected};

pub(super) fn native_reporter(args: &[String]) -> bool {
    argv::native(args).is_some_and(|rest| !argv::app_server(rest))
}

pub(in crate::agents) fn conversation_files(rollout: &Path) -> Option<Vec<(PathBuf, PathBuf)>> {
    let relative = crate::agents::context::under(rollout, "sessions")?;
    Some(vec![(rollout.to_path_buf(), relative)])
}

fn session_id(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let ids = name.get(20..)?;
    let id = ids.split('_').next()?;
    super::thread_id(id).then_some(id)
}

fn subagent(path: &Path) -> bool {
    head(path)
        .is_some_and(|entry| entry["type"] == "session_meta" && entry["payload"]["source"].get("subagent").is_some())
}

fn metadata(path: &Path) -> Option<(String, Option<PathBuf>)> {
    let entry = head(path)?;
    let payload = entry.get("payload")?;
    let id = payload.get("id")?.as_str()?;
    (entry.get("type")?.as_str()? == "session_meta"
        && matches!(payload.get("source")?.as_str(), Some("cli" | "exec" | "vscode"))
        && session_id(path) == Some(id))
    .then(|| (id.to_string(), payload.get("cwd").and_then(Value::as_str).map(PathBuf::from)))
}

fn begun(path: &Path) -> Option<SystemTime> {
    Stamp::parse(head(path)?.get("timestamp")?.as_str()?)
}

#[derive(Debug)]
pub(in crate::agents) struct Rollout {
    pub(crate) path: PathBuf,
    tail: Tail,
    id: Option<String>,
    model: Option<String>,
    percent: Option<u16>,
    turn: bool,
    prompted: Option<SystemTime>,
    compaction: Compaction,
    pub(crate) counted: Vec<Record>,
}

impl Rollout {
    pub(in crate::agents) fn new(path: PathBuf) -> Self {
        Self {
            path,
            tail: Tail::default(),
            id: None,
            model: None,
            percent: None,
            turn: false,
            prompted: None,
            compaction: Compaction::default(),
            counted: Vec::new(),
        }
    }

    pub(in crate::agents) fn context(&self) -> Option<Context> {
        Some(Context { model: self.model.clone()?, percent: self.percent })
    }

    pub(in crate::agents) fn compaction(&self) -> Compaction {
        self.compaction
    }

    pub(in crate::agents) fn turn(&self) -> bool {
        self.turn
    }

    pub(in crate::agents) fn prompted(&self) -> Option<SystemTime> {
        self.prompted
    }

    pub(in crate::agents) fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub(in crate::agents) fn update(&mut self) {
        if self.read_file().is_none() {
            *self = Self::new(std::mem::take(&mut self.path));
        }
    }

    fn read_file(&mut self) -> Option<()> {
        let batch = self.tail.read(&self.path).ok()?;
        if batch.reset {
            let tail = std::mem::take(&mut self.tail);
            *self = Self::new(self.path.clone());
            self.tail = tail;
        }
        if self.id.is_none() {
            self.id = Some(metadata(&self.path)?.0);
        }
        if batch.skipped {
            self.model = None;
            self.percent = None;
        }
        for line in batch.bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            self.apply(line);
        }
        Some(())
    }

    fn set_model(&mut self, model: Option<&Value>) {
        let model = model.and_then(Value::as_str).filter(|m| !m.trim().is_empty()).map(str::to_string);
        if model != self.model {
            self.model = model;
            self.percent = None;
            self.compaction.hides = false;
        }
    }

    fn compacted(&mut self, entry: &Value) {
        self.percent = None;
        self.compaction.happened(entry["timestamp"].as_str().and_then(Stamp::parse).unwrap_or_else(SystemTime::now));
    }

    fn event(&mut self, entry: &Value) {
        let payload = &entry["payload"];
        match payload["type"].as_str() {
            Some("thread_settings_applied") => {
                if payload.get("thread_id").is_none_or(|id| id.as_str() == self.id.as_deref()) {
                    self.set_model(payload["thread_settings"].get("model"));
                }
            }
            Some("token_count") => self.usage(&payload["info"]),
            Some("context_compacted") => self.compacted(entry),
            Some("task_started") => self.turn = true,
            Some("task_complete" | "turn_aborted") => self.turn = false,
            Some("item_completed") if payload["item"]["type"] == "UserMessage" => {
                let at = entry["timestamp"].as_str().and_then(Stamp::parse).unwrap_or_else(SystemTime::now);
                self.prompted = self.prompted.max(Some(at));
            }
            _ => {}
        }
    }

    fn usage(&mut self, info: &Value) {
        if info.is_null() {
            return;
        }
        self.percent = info["last_token_usage"]["total_tokens"]
            .as_u64()
            .zip(info["model_context_window"].as_u64().filter(|window| *window > 0))
            .map(|(tokens, window)| percent(tokens, window));
        if self.percent.is_some() {
            self.compaction.hides = false;
        }
    }

    fn apply(&mut self, line: &[u8]) {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else {
            self.percent = None;
            return;
        };
        if let Some(record) = counted(&entry) {
            self.counted.push(record);
        }
        match entry["type"].as_str() {
            Some("turn_context") => self.set_model(entry["payload"].get("model")),
            Some("compacted") => self.compacted(&entry),
            Some("event_msg") => self.event(&entry),
            _ => {}
        }
    }
}

fn counted(entry: &Value) -> Option<Record> {
    if entry["type"] != "event_msg" {
        return None;
    }
    let at = counting::timestamp(entry)?;
    let payload = &entry["payload"];
    let usage = match payload["type"].as_str()? {
        "item_completed" if payload["item"]["type"] == "UserMessage" => Usage::Prompt,
        "token_count" => {
            let info = payload.get("info")?.as_object()?;
            let convert = |v: &Value| {
                let mut tokens = counting::tokens(v, "input_tokens", "output_tokens", "cached_input_tokens", "unused");
                tokens.input = tokens.input.saturating_sub(tokens.cache_read);
                tokens
            };
            Usage::Cumulative {
                total: convert(info.get("total_token_usage")?),
                last: convert(info.get("last_token_usage")?),
            }
        }
        _ => return None,
    };
    Some(Record { at, id: payload["item"]["id"].as_str().map_or_else(|| format!("{at:?}"), str::to_string), usage })
}

#[cfg(test)]
#[cfg(unix)]
use crate::process;
#[cfg(test)]
#[cfg(unix)]
pub(super) use locate::DAEMON_EXCLUDED_ENV;
#[cfg(test)]
#[cfg(unix)]
use locate::home;

#[cfg(test)]
fn rollout_path(pid: i32, since: SystemTime) -> Option<PathBuf> {
    Lookup::default().find(pid, since, &mut Fallback::default()).map(|found| found.path)
}

#[cfg(test)]
mod tests;
