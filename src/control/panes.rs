use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Until;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct NewTab {
    pub(crate) workspace: Option<u64>,
    pub(crate) name: Option<String>,
    pub(crate) command: Option<String>,
    pub(crate) focus: bool,
    pub(crate) profile: Option<String>,
    pub(crate) accounts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Split {
    pub(crate) pane: Option<u64>,
    pub(crate) down: bool,
    pub(crate) command: Option<String>,
    pub(crate) focus: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(clippy::struct_excessive_bools, reason = "each flag is its own option of start")]
pub(crate) struct Start {
    pub(crate) agent: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) mode: Option<String>,
    pub(crate) effort: Option<String>,
    pub(crate) project: Option<u64>,
    pub(crate) worktree: Option<String>,
    pub(crate) workspace: Option<u64>,
    pub(crate) name: Option<String>,
    pub(crate) prompt: Option<String>,
    pub(crate) issue: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) workspace_name: Option<String>,
    pub(crate) wait: bool,
    pub(crate) until: Until,
    pub(crate) timeout: Option<f64>,
    pub(crate) focus: bool,
    pub(crate) profile: Option<String>,
    pub(crate) accounts: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) machine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) machine_boot: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) placed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fresh: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) folded: bool,
}
