use serde::{Deserialize, Serialize};

use super::Fields;
use super::SkippedPane;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SleepTargets {
    pub(crate) workspace: Option<u64>,
    pub(crate) tab: Option<u64>,
    pub(crate) panes: Vec<u64>,
}

impl SleepTargets {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("workspace", self.workspace).maybe("tab", self.tab).add("panes", self.panes.len());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AgentsSlept {
    pub(crate) asleep: Vec<u64>,
    pub(crate) skipped: Vec<SkippedPane>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AgentsWoken {
    pub(crate) waking: Vec<u64>,
    pub(crate) skipped: Vec<SkippedPane>,
}

#[cfg(test)]
mod tests;
