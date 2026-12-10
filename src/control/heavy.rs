use serde::{Deserialize, Serialize};

use super::{Fields, Ids};

pub(crate) const WAITING: &str = "waiting";
pub(crate) const RUNNING: &str = "running";
pub(crate) const ENDED: &str = "ended";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "entry", rename_all = "kebab-case")]
pub(crate) enum HeavyRequest {
    Take(HeavyTake),
    List,
    Start(HeavyTurn),
    End(HeavyEnd),
    Forget(HeavyForget),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyTake {
    pub(crate) command: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) memory: Option<u64>,
    pub(crate) pid: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) inside: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyTurn {
    pub(crate) turn: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyEnd {
    pub(crate) ok: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyForget {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) command: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) folder: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyEnded {
    pub(crate) ended: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HeavyForgotten {
    pub(crate) forgotten: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TurnLine {
    pub(crate) turn: u64,
    pub(crate) state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) waiting: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) lower: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) nested: bool,
}

impl TurnLine {
    pub(crate) fn running(&self) -> bool {
        self.state == RUNNING
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TurnInfo {
    pub(crate) turn: u64,
    pub(crate) state: String,
    pub(crate) command: Vec<String>,
    pub(crate) needs: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) takes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) memory: Option<u64>,
    pub(crate) since: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) started: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) waiting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<usize>,
    pub(crate) place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) folder: Option<String>,
    #[serde(flatten)]
    pub(crate) ids: Ids,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TurnList {
    pub(crate) turns: Vec<TurnInfo>,
}

impl HeavyRequest {
    pub(super) fn fields(&self, fields: &mut Fields) {
        match self {
            Self::Take(take) => {
                fields.add("action", "take").add("words", take.command.len()).add("pid", take.pid);
                fields.maybe("memory", take.memory).maybe("inside", take.inside);
            }
            Self::List => {
                fields.add("action", "list");
            }
            Self::Start(start) => {
                fields.add("action", "start").add("turn", start.turn);
            }
            Self::End(end) => {
                fields.add("action", "end").add("ok", end.ok);
            }
            Self::Forget(forget) => {
                fields.add("action", "forget").add("words", forget.command.len());
            }
        }
    }
}

#[cfg(test)]
mod tests;
