use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Fields;
use super::persona::PersonasSent;
use crate::flows::persona::Persona;
use crate::flows::progress::{Edge, Step};
use crate::flows::run::{Kind, Message, Run};
use crate::flows::{self, Back, End, Flow, Role, Stage, Worktree};
use crate::time::Stamp;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowList {
    pub(crate) project: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(clippy::struct_excessive_bools, reason = "each flag is its own option of flow run")]
pub(crate) struct FlowRun {
    pub(crate) name: String,
    pub(crate) prompt: String,
    pub(crate) worktree: Option<String>,
    pub(crate) project: Option<u64>,
    pub(crate) issue: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) workspace_name: Option<String>,
    pub(crate) focus: bool,
    pub(crate) profile: Option<String>,
    pub(crate) accounts: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) machine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) machine_boot: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) close_when_merged: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fresh: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) folded: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) ignore_memory: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) when_free: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(clippy::struct_field_names, reason = "the answer's JSON key is `flows`")]
pub(crate) struct Flows {
    pub(crate) flows: Vec<FlowInfo>,
    pub(crate) broken: Vec<BrokenFlow>,
    pub(crate) hidden: Vec<FlowInfo>,
    pub(crate) builtins: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowInfo {
    pub(crate) name: String,
    pub(crate) origin: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) description: String,
    pub(crate) roles: Vec<RoleInfo>,
    pub(crate) problems: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) check: Option<String>,
    pub(crate) flow: FlowSpec,
    pub(crate) edited: bool,
    pub(crate) default: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowSpec {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) notes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) memory: Option<String>,
    pub(crate) end: End,
    pub(crate) orchestrator: RoleSpec,
    pub(crate) roles: Vec<RoleSpec>,
    pub(crate) stages: Vec<StageSpec>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RoleSpec {
    pub(crate) name: String,
    pub(crate) agent: String,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) persona: Option<String>,
    pub(crate) args: Vec<String>,
    pub(crate) env: BTreeMap<String, String>,
    pub(crate) edits: bool,
    pub(crate) worktree: Worktree,
    pub(crate) prompt: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct StageSpec {
    pub(crate) roles: Vec<String>,
    pub(crate) back: Option<BackSpec>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BackSpec {
    pub(crate) to: usize,
    pub(crate) when: String,
    pub(crate) at_most: u32,
}

impl From<&Role> for RoleSpec {
    fn from(role: &Role) -> Self {
        Self {
            name: role.name.clone(),
            agent: role.agent.clone(),
            model: role.model.clone(),
            effort: role.effort.clone(),
            persona: role.persona.clone(),
            args: role.args.clone(),
            env: role.env.clone(),
            edits: role.edits,
            worktree: role.worktree,
            prompt: role.prompt.clone(),
        }
    }
}

impl From<&Flow> for FlowSpec {
    fn from(flow: &Flow) -> Self {
        let stage = |stage: &Stage| StageSpec {
            roles: stage.roles.clone(),
            back: stage.back.as_ref().map(|back| BackSpec {
                to: back.to,
                when: back.when.clone(),
                at_most: back.at_most,
            }),
        };
        Self {
            name: flow.name.clone(),
            description: flow.description.clone(),
            notes: flow.notes.clone(),
            memory: flow.memory.clone(),
            end: flow.end,
            orchestrator: (&flow.orchestrator).into(),
            roles: flow.roles.iter().map(Into::into).collect(),
            stages: flow.stages.iter().map(stage).collect(),
        }
    }
}

impl RoleSpec {
    fn into_role(self) -> Role {
        Role {
            name: self.name,
            agent: self.agent,
            model: self.model,
            effort: self.effort,
            persona: self.persona,
            args: self.args,
            env: self.env,
            edits: self.edits,
            worktree: self.worktree,
            prompt: self.prompt,
        }
    }
}

impl FlowSpec {
    pub(crate) fn into_flow(self) -> Flow {
        let mut orchestrator = self.orchestrator.into_role();
        orchestrator.name = flows::ORCHESTRATOR.into();
        let stage = |stage: StageSpec| Stage {
            roles: stage.roles,
            back: stage.back.map(|back| Back { to: back.to, when: back.when, at_most: back.at_most }),
        };
        Flow {
            version: flows::VERSION,
            name: self.name,
            changed: None,
            description: self.description,
            notes: self.notes,
            memory: self.memory,
            end: self.end,
            orchestrator,
            roles: self.roles.into_iter().map(RoleSpec::into_role).collect(),
            stages: self.stages.into_iter().map(stage).collect(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RoleInfo {
    pub(crate) role: String,
    pub(crate) agent: String,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) persona: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) persona_name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) persona_emoji: String,
    pub(crate) edits: bool,
    #[serde(skip_serializing_if = "Worktree::is_shared")]
    pub(crate) worktree: Worktree,
}

impl RoleInfo {
    pub(crate) fn of_flow(flow: &Flow) -> Vec<Self> {
        let role = |role: &Role| Self {
            role: role.name.clone(),
            agent: role.agent.clone(),
            model: role.model.clone(),
            effort: role.effort.clone(),
            persona: role.persona.clone(),
            persona_name: String::new(),
            persona_emoji: String::new(),
            edits: role.edits,
            worktree: role.worktree,
        };
        std::iter::once(&flow.orchestrator).chain(&flow.roles).map(role).collect()
    }

    pub(crate) fn name_personas(roles: &mut [Self], library: &[Persona]) {
        for role in roles {
            let found = role.persona.as_deref().and_then(|id| library.iter().find(|persona| persona.id == id));
            if let Some(persona) = found {
                role.persona_name.clone_from(&persona.name);
                role.persona_emoji.clone_from(&persona.emoji);
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BrokenFlow {
    pub(crate) path: PathBuf,
    pub(crate) error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RunInfo {
    pub(crate) run: u64,
    pub(crate) project: u64,
    pub(crate) workspace: u64,
    pub(crate) branch: String,
    pub(crate) members: Vec<MemberInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) run_dir: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) projection: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) close_when_merged: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) personas: Option<PersonasSent>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MemberInfo {
    pub(crate) role: String,
    pub(crate) agent: String,
    pub(crate) tab: u64,
    pub(crate) pane: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) worktree: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) branch: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowExport {
    pub(crate) name: String,
    pub(crate) project: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Exported {
    pub(crate) name: String,
    pub(crate) origin: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowImport {
    pub(crate) text: String,
    pub(crate) name: Option<String>,
    pub(crate) project: Option<u64>,
    pub(crate) place: String,
    pub(crate) replace: bool,
    pub(crate) check: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) synced_from: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowSync {
    pub(crate) machine: Option<String>,
    pub(crate) name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowsSynced {
    pub(crate) machines: Vec<MachineFlows>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct MachineFlows {
    pub(crate) machine: String,
    pub(crate) sent: Vec<String>,
    pub(crate) kept: Vec<String>,
    pub(crate) same: usize,
    pub(crate) failed: Vec<FlowSyncFailure>,
    pub(crate) error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) personas: Option<PersonasSent>,
}

impl MachineFlows {
    pub(crate) fn outcome(&self) -> String {
        if let Some(error) = &self.error {
            return format!("not synced: {}", flows::share::visible(error));
        }
        let names = |names: &[String]| {
            names.iter().map(|name| flows::share::visible(name.trim())).collect::<Vec<_>>().join(", ")
        };
        let changes = [("sent", &self.sent), ("kept its newer", &self.kept)];
        let mut parts: Vec<String> = changes
            .iter()
            .filter(|(_, list)| !list.is_empty())
            .map(|(verb, list)| format!("{verb} {}", names(list)))
            .collect();
        if self.same > 0 {
            parts.push(format!("{} already the same", self.same));
        }
        if parts.is_empty() {
            parts.push("nothing to sync".into());
        }
        parts.join(" · ")
    }

    pub(crate) fn line(&self) -> String {
        let failed = self.failed.iter().map(|failed| {
            format!(
                "{} not synced: {}",
                flows::share::visible(failed.name.trim()),
                flows::share::visible(&failed.error)
            )
        });
        let personas = self.personas.iter().flat_map(PersonasSent::parts);
        let parts: Vec<String> = std::iter::once(self.outcome()).chain(personas).chain(failed).collect();
        format!("{}: {}", flows::share::visible(&self.machine), parts.join(" · "))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowSyncFailure {
    pub(crate) name: String,
    pub(crate) error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Imported {
    pub(crate) name: String,
    pub(crate) origin: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) replaced: bool,
    pub(crate) roles: Vec<RoleInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) check: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowSave {
    pub(crate) flow: FlowSpec,
    pub(crate) place: String,
    pub(crate) project: Option<u64>,
    pub(crate) path: Option<PathBuf>,
    pub(crate) check: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowDelete {
    pub(crate) name: String,
    pub(crate) place: String,
    pub(crate) project: Option<u64>,
    pub(crate) path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowHide {
    pub(crate) name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowRestore {
    pub(crate) name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowDefault {
    pub(crate) name: Option<String>,
    pub(crate) project: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowCloseWhenMerged {
    pub(crate) workspace: Option<u64>,
    pub(crate) off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CloseWhenMergedSet {
    pub(crate) run: u64,
    pub(crate) project: u64,
    pub(crate) workspace: u64,
    pub(crate) close_when_merged: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
    pub(crate) changed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowAccount {
    pub(crate) run: Option<u64>,
    pub(crate) workspace: Option<u64>,
    pub(crate) accounts: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) now: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowAccountSet {
    pub(crate) run: u64,
    pub(crate) project: u64,
    pub(crate) workspace: u64,
    pub(crate) accounts: BTreeMap<String, String>,
    pub(crate) state: String,
    pub(crate) changed: bool,
    pub(crate) restarted: Vec<u64>,
    pub(crate) skipped: Vec<super::SkippedPane>,
    pub(crate) cut: Vec<String>,
    pub(crate) fresh: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AccountChange {
    pub(crate) accounts: BTreeMap<String, String>,
    pub(crate) state: String,
    pub(crate) since: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowOrder {
    pub(crate) names: Vec<String>,
    pub(crate) project: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowDefaultSet {
    pub(crate) name: Option<String>,
    pub(crate) changed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowOrdered {
    pub(crate) names: Vec<String>,
    pub(crate) changed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowSaved {
    pub(crate) name: String,
    pub(crate) origin: String,
    pub(crate) path: Option<PathBuf>,
    pub(crate) saved: bool,
    pub(crate) problems: Vec<String>,
    pub(crate) own_problems: Option<usize>,
    pub(crate) check: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowRemoved {
    pub(crate) name: String,
    pub(crate) origin: Option<String>,
    pub(crate) deleted: Option<PathBuf>,
    pub(crate) hidden: bool,
    pub(crate) changed: bool,
}

impl FlowSave {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.flow.name).add("place", &self.place).maybe("project", self.project);
        fields.add("previous", self.path.is_some()).add("check", self.check);
    }
}

impl FlowDelete {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.name).add("place", &self.place).maybe("project", self.project);
        fields.add("path", self.path.is_some());
    }
}

impl FlowHide {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.name);
    }
}

impl FlowDefault {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("flow", self.name.as_ref()).maybe("project", self.project);
    }
}

impl FlowOrder {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("count", self.names.len()).maybe("project", self.project);
    }
}

impl FlowRestore {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.name);
    }
}

impl FlowList {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("project", self.project);
    }
}

impl FlowRun {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.name).maybe("worktree", self.worktree.as_ref()).maybe("project", self.project);
        fields.add("prompt_bytes", self.prompt.len()).add("focus", self.focus);
        fields.add("issue", self.issue.is_some()).maybe("source", self.source.as_ref());
        fields.maybe("profile", self.profile.as_ref()).maybe("accounts", super::chosen(&self.accounts));
        fields.maybe("machine", self.machine.as_ref()).add("close_when_merged", self.close_when_merged);
        fields.add("free_builds", self.free_builds).maybe("fresh", self.fresh);
        fields.maybe("folded", self.folded.then_some(true)).maybe("ignore_memory", self.ignore_memory.then_some(true));
        fields.maybe("when_free", self.when_free.then_some(true));
    }
}

impl FlowCloseWhenMerged {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("workspace", self.workspace).add("off", self.off).add("free_builds", self.free_builds);
    }
}

impl FlowAccount {
    pub(super) fn fields(&self, fields: &mut Fields) {
        let agents: Vec<&str> = self.accounts.keys().map(String::as_str).collect();
        fields.maybe("run", self.run).maybe("workspace", self.workspace);
        fields.add("agents", agents.join(",")).add("now", self.now);
    }
}

impl FlowExport {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("flow", &self.name).maybe("project", self.project);
    }
}

impl FlowImport {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.add("text_bytes", self.text.len()).maybe("name", self.name.as_ref());
        fields.maybe("project", self.project).add("place", &self.place);
        fields.add("replace", self.replace).add("check", self.check);
        fields.add("synced", self.synced_from.is_some());
    }
}

impl FlowSync {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("machine", self.machine.as_ref()).add("one", self.name.is_some());
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowRunsWatch {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowMessages {
    pub(crate) workspace: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowFiles {
    pub(crate) workspace: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowRuns {
    pub(crate) version: String,
    pub(crate) boot: String,
    pub(crate) runs: Vec<RunState>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(clippy::struct_excessive_bools, reason = "independent facts each run reports")]
pub(crate) struct RunState {
    pub(crate) run: u64,
    pub(crate) project: u64,
    pub(crate) workspace: u64,
    pub(crate) flow: FlowSpec,
    pub(crate) task: String,
    pub(crate) dir: Option<PathBuf>,
    pub(crate) roles: Vec<RoleState>,
    pub(crate) stage: Option<usize>,
    pub(crate) rounds: Vec<u32>,
    pub(crate) holder: Option<String>,
    pub(crate) last: Option<StepInfo>,
    pub(crate) outside: Option<RunEdge>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) not_run: Vec<usize>,
    pub(crate) ended: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stopped: Option<String>,
    pub(crate) messages: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) state: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) close_when_merged: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) free_builds: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) merged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) account_change: Option<AccountChange>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RoleState {
    pub(crate) role: String,
    pub(crate) pane: Option<u64>,
    pub(crate) tab: Option<u64>,
    pub(crate) status: Option<String>,
    pub(crate) closed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) exited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) awaited: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) turn: Option<RoleTurn>,
    pub(crate) worktree: Option<PathBuf>,
    pub(crate) branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) account: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RoleTurn {
    pub(crate) turn: u64,
    pub(crate) state: String,
}

impl RoleTurn {
    pub(crate) fn waits(&self) -> bool {
        self.state == super::heavy::WAITING
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum RunEdge {
    Forward { stage: usize },
    Loop { stage: usize },
    Outside { from: Option<usize>, to: usize },
}

impl Default for RunEdge {
    fn default() -> Self {
        Self::Forward { stage: 0 }
    }
}

impl From<Edge> for RunEdge {
    fn from(edge: Edge) -> Self {
        match edge {
            Edge::Forward(stage) => Self::Forward { stage },
            Edge::Loop(stage) => Self::Loop { stage },
            Edge::Outside { from, to } => Self::Outside { from, to },
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct StepInfo {
    pub(crate) edge: RunEdge,
    pub(crate) from: Option<String>,
    pub(crate) to: String,
    pub(crate) time: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowMessage {
    pub(crate) run: u64,
    pub(crate) workspace: u64,
    pub(crate) seq: u64,
    pub(crate) time: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) kind: String,
    pub(crate) text: Option<String>,
    pub(crate) bytes: usize,
    pub(crate) edge: Option<RunEdge>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FlowBacklog {
    pub(crate) boot: String,
    pub(crate) run: u64,
    pub(crate) workspace: u64,
    pub(crate) messages: Vec<FlowMessage>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RunFiles {
    pub(crate) workspace: u64,
    pub(crate) run: Option<u64>,
    pub(crate) dir: PathBuf,
    pub(crate) files: Vec<RunFile>,
    pub(crate) more: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RunFile {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) bytes: u64,
    pub(crate) modified: Option<String>,
}

impl From<&Step> for StepInfo {
    fn from(step: &Step) -> Self {
        Self {
            edge: step.edge.into(),
            from: step.from.clone(),
            to: step.to.clone(),
            time: Stamp(step.time).to_string(),
        }
    }
}

impl FlowMessage {
    pub(crate) fn of(run: &Run, message: &Message) -> Self {
        let kind = match message.kind {
            Kind::Send => "send",
            Kind::Keys => "keys",
            Kind::Read => "read",
            Kind::Wait => "wait",
        };
        Self {
            run: run.id,
            workspace: run.workspace,
            seq: message.seq,
            time: Stamp(message.time).to_string(),
            from: message.from.clone(),
            to: message.to.clone(),
            kind: kind.into(),
            text: message.text.clone(),
            bytes: message.bytes,
            edge: message.edge.map(Into::into),
        }
    }
}

impl FlowMessages {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("workspace", self.workspace);
    }
}

impl FlowFiles {
    pub(super) fn fields(&self, fields: &mut Fields) {
        fields.maybe("workspace", self.workspace);
    }
}

#[cfg(test)]
mod tests;
