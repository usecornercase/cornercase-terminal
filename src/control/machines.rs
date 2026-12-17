use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{Fields, Item, ProjectInfo, TunnelInfo};
use crate::machines::memory::MemoryInfo;
use crate::machines::{Info, State};
use crate::pressure::PressureInfo;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "entry", rename_all = "kebab-case")]
pub(crate) enum Machines {
    #[default]
    List,
    Set(MachineSet),
    Remove(String),
    Update(String),
    Retry(Option<String>),
    Hide(Option<String>),
    Show(Option<String>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MachineSet {
    pub(crate) name: String,
    pub(crate) new_name: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) destination: Option<String>,
    pub(crate) folder: Option<String>,
    pub(crate) create: Option<bool>,
    pub(crate) command: Option<String>,
    pub(crate) shown: Option<bool>,
}

impl Machines {
    pub(super) fn fields(&self, fields: &mut Fields) {
        match self {
            Self::List => fields.add("action", "list"),
            Self::Set(set) => fields
                .add("action", "set")
                .add("name", &set.name)
                .maybe("new_name", set.new_name.as_ref())
                .add("destination", set.destination.is_some())
                .maybe("shown", set.shown),
            Self::Remove(name) => fields.add("action", "remove").add("name", name),
            Self::Update(name) => fields.add("action", "update").add("name", name),
            Self::Retry(name) => fields.add("action", "retry").maybe("name", name.as_ref()),
            Self::Hide(name) => fields.add("action", "hide").maybe("name", name.as_ref()),
            Self::Show(name) => fields.add("action", "show").maybe("name", name.as_ref()),
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FocusMachine {
    pub(crate) machine: String,
    pub(crate) item: Item,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) machine_boot: Option<String>,
}

impl FocusMachine {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("machine", &self.machine).add("item", self.item);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MachineList {
    pub(crate) here: ThisComputer,
    pub(crate) machines: Vec<Info>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ThisComputer {
    pub(crate) icon: String,
    pub(crate) name: String,
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) memory: Option<MemoryInfo>,
    pub(crate) pressure: PressureInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MachineSeen {
    pub(crate) name: String,
    pub(crate) icon: String,
    pub(crate) state: State,
    pub(crate) seen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retry_at: Option<String>,
    pub(crate) boot: String,
    pub(crate) projects: Vec<ProjectInfo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tunnels: Vec<TunnelInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ShownRemote {
    pub(crate) machine: String,
    pub(crate) boot: String,
    pub(crate) project: u64,
    pub(crate) workspace: u64,
    pub(crate) tab: Option<u64>,
    pub(crate) path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stream: Option<StreamState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StreamState {
    Connecting,
    Live,
    Down,
}

#[cfg(test)]
mod tests;
