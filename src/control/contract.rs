use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Command, Response};

pub(crate) const CONTRACT: u32 = 1;
pub(crate) const FLOW_SYNC: &str = "flow-sync";
pub(crate) const FLOW_PERSONAS: &str = "flow-personas";
pub(crate) const EVENTS_VERSION: u32 = 1;
pub(crate) const WATCH_VERSION: u32 = 1;
pub(crate) const SURFACE_VERSION: u32 = 1;
pub(crate) const VIEW_VERSION: u32 = 1;
pub(crate) const APP_VERSION: u32 = 1;

pub(crate) const CHANGES_VERSION: u32 = 1;
pub(crate) const FLOW_RUNS_VERSION: u32 = 1;
pub(crate) const FLOW_MESSAGES_VERSION: u32 = 1;
pub(crate) const FILES_VERSION: u32 = 1;
pub(crate) const CONFIG_PAIR_VERSION: u32 = 1;
pub(crate) const TUNNEL_ORDERS_VERSION: u32 = 1;
pub(crate) const FEATURES: &[&str] = &[
    "boot",
    "structured-errors",
    "strict-fields",
    "views",
    "host-events",
    "theme",
    "notices",
    "surface-patches",
    "config",
    "close-unlock",
    "sound",
    "issues",
    "todo-panel",
    "changes",
    "agent-folds",
    "accounts",
    "account-login",
    "account-switch",
    "issue-names",
    "account-restart",
    "accounts-revision",
    "tour",
    "close-agent-tabs",
    "queue-undo",
    "focus-reveal",
    "popup-terminal",
    "files",
    "shared-files",
    "build-folders",
    "settings-search",
    "flow-issue-prompt",
    "machines",
    "machine-usage",
    "stats-cached",
    "machine-workspaces",
    "machine-start",
    "search-settings",
    "recap",
    "queue-routines",
    "plugin-run-view",
    "open-code-workspace",
    "machine-retry-at",
    "flow-run-view",
    "against-base",
    "notice-subagent",
    "mode-default",
    "held-after-draft",
    "flow-close-when-merged",
    "fresh-branches",
    "notice-messages",
    "surface-wrapped",
    "account-login-tab",
    "config-agents",
    "tunnels",
    "tunnels-remembered",
    "tunnel-hold",
    "queue-results",
    "agent-models",
    "tunnel-orders",
    "tunnel-reverse",
    "flow-not-run",
    "flow-stopped",
    "flow-free-builds",
    "machine-tunnels",
    "tunnel-hold-ended",
    "merged-builds",
    "machine-boot",
    "flow-exited",
    "message-failed",
    "message-flow-exited",
    "bots",
    "shown-bot",
    "bot-about",
    "cli-endpoint",
    "bot-routines",
    "bot-reads",
    "bot-follow",
    "prompt-unsent",
    "bot-setup",
    "bot-about-read",
    "view-bot",
    "bot-secrets",
    "bot-asks",
    "machine-shown",
    "machine-hide",
    "bot-chat-apps",
    FLOW_SYNC,
    "tunnel-machine",
    FLOW_PERSONAS,
    "bot-memory",
    "focus-bot",
    "persona-catalogue",
    "memory",
    "machine-auto",
    "queue-when-free",
    "section-folds",
    "pending-question",
    "view-no-claim",
    "mark-seen",
    "read-messages",
    "last-message-events",
    "cli-tls",
    "status-since",
    "paste-then-send",
    "paste-undo",
    "issue-search",
    "issue-list-all-projects",
    "start-issue-prompt",
    "close-agent-keep",
    "close-agent-bound",
    "start-folded",
    "flow-account",
    "machine-room",
    "computer-name",
    "flow-run-merged",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Contract {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Code {
    Unsupported,
    Malformed,
    StaleBoot,
    NotFound,
    UnknownField,
    Unavailable,
    Failed,
    Busy,
    Conflict,
    NoRoom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Refusal {
    pub(crate) code: Code,
    pub(crate) message: String,
}

impl Refusal {
    pub(crate) fn new(code: Code, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

pub(crate) fn stale_boot(aimed_at: &str, instead: &str) -> Refusal {
    Refusal::new(
        Code::StaleBoot,
        format!(
            "this request is for the cornercase server started as {aimed_at}, but {instead}; \
            its ids may name other items now, so read `cornercase status` again"
        ),
    )
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Self::new(Code::Failed, message)
    }
}

impl From<&str> for Refusal {
    fn from(message: &str) -> Self {
        Self::new(Code::Failed, message)
    }
}

impl From<Refusal> for String {
    fn from(refusal: Refusal) -> Self {
        refusal.message
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Structured {
    Ok(Value),
    Error(Refusal),
}

pub(crate) fn render(reply: Result<Value, Refusal>, structured: bool) -> Option<String> {
    if structured {
        serde_json::to_string(&reply.map_or_else(Structured::Error, Structured::Ok)).ok()
    } else {
        serde_json::to_string(&reply.map_or_else(|refusal| Response::Error(refusal.message), Response::Ok)).ok()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Operation {
    pub(crate) name: String,
    pub(crate) available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Stream {
    pub(crate) name: String,
    pub(crate) version: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Descriptor {
    pub(crate) version: String,
    pub(crate) contract: u32,
    pub(crate) boot: String,
    pub(crate) operations: Vec<Operation>,
    pub(crate) features: Vec<String>,
    pub(crate) streams: Vec<Stream>,
}

pub(crate) fn describe(boot: &str, unavailable: &[(&str, &str)]) -> Descriptor {
    let operations = Command::NAMES
        .iter()
        .map(|name| {
            let reason = unavailable.iter().find(|(off, _)| off == name).map(|(_, why)| (*why).to_string());
            Operation { name: (*name).to_string(), available: reason.is_none(), reason }
        })
        .collect();
    Descriptor {
        version: crate::version::CURRENT.to_string(),
        contract: CONTRACT,
        boot: boot.to_string(),
        operations,
        features: FEATURES.iter().map(ToString::to_string).collect(),
        streams: vec![
            Stream { name: "events".into(), version: EVENTS_VERSION },
            Stream { name: "watch".into(), version: WATCH_VERSION },
            Stream { name: "surface".into(), version: SURFACE_VERSION },
            Stream { name: "view".into(), version: VIEW_VERSION },
            Stream { name: "app".into(), version: APP_VERSION },
            Stream { name: "changes".into(), version: CHANGES_VERSION },
            Stream { name: "flow-runs".into(), version: FLOW_RUNS_VERSION },
            Stream { name: "flow-messages".into(), version: FLOW_MESSAGES_VERSION },
            Stream { name: "files".into(), version: FILES_VERSION },
            Stream { name: "config-pair".into(), version: CONFIG_PAIR_VERSION },
            Stream { name: "tunnel-orders".into(), version: TUNNEL_ORDERS_VERSION },
        ],
    }
}

const ITEM: &str = "#";

pub(crate) fn unknown_fields(raw: &Value, parsed: &impl Serialize) -> Option<String> {
    let known = serde_json::to_value(parsed).ok()?;
    stray(&without_skipped_false(raw), &known, ["", ""])
}

fn without_skipped_false(raw: &Value) -> Cow<'_, Value> {
    let skipped = raw["command"] == "persona-import" && raw["args"]["catalogue"] == Value::Bool(false);
    if !skipped {
        return Cow::Borrowed(raw);
    }
    let mut kept = raw.clone();
    if let Some(args) = kept["args"].as_object_mut() {
        args.remove("catalogue");
    }
    Cow::Owned(kept)
}

fn skipped_when_null(key: &str, up: [&str; 2]) -> bool {
    matches!((key, up), ("persona", ["orchestrator", _] | [ITEM, "roles"]) | ("source", [ITEM, "personas"]))
}

fn stray<'a>(raw: &'a Value, known: &Value, up: [&'a str; 2]) -> Option<String> {
    match (raw, known) {
        (Value::Object(raw), Value::Object(known)) => raw.iter().find_map(|(key, value)| match known.get(key) {
            None if value.is_null() && skipped_when_null(key, up) => None,
            None => Some(key.clone()),
            Some(inner) => stray(value, inner, [key, up[0]]).map(|path| format!("{key}.{path}")),
        }),
        (Value::Array(raw), Value::Array(known)) => {
            raw.iter().zip(known).enumerate().find_map(|(index, (value, inner))| {
                stray(value, inner, [ITEM, up[0]]).map(|path| format!("{index}.{path}"))
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
