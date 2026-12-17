use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use super::args::StatusArgs;
use super::{print_json, print_out};
use crate::agents::activity;
use crate::client::{answer, ask};
use crate::control::{
    self, AgainstBase, MachineSeen, PaneInfo, PaneRow, PaneRows, ProjectInfo, PullRequestInfo, Report, SharedInfo,
    ShownRemote, WorkspaceInfo,
};
use crate::error::{Error, Result};
use crate::machines::{self, State};
use crate::pull_request::Provider;

pub(super) fn run_status(status: &StatusArgs) -> Result<()> {
    if status.app {
        let command = control::Command::App(control::AppWatch {});
        return if status.follow { super::stream_json("app", command) } else { print_json(&ask("app", command)?) };
    }
    if status.follow {
        return follow();
    }
    let value = ask("status", control::Command::Status(control::Status {}))?;
    match (status.panes, status.print.json) {
        (false, true) => print_json(&value),
        (false, false) => {
            let report: Report = answer(value)?;
            let home = home(&report);
            print_out(&render(&report, home.as_deref(), SystemTime::now()))
        }
        (true, true) => print_json(&PaneRows { panes: answer::<Report>(value)?.panes() }),
        (true, false) => print_out(&pane_table(&answer::<Report>(value)?.panes())?),
    }
}

fn follow() -> Result<()> {
    super::stream_json("watch", control::Command::Watch(control::Watch {}))
}

fn home(report: &Report) -> Option<PathBuf> {
    if report.home.is_some() || crate::client::used_remote().is_some() {
        return report.home.clone();
    }
    std::env::var_os(crate::paths::HOME_VAR).map(PathBuf::from)
}

fn marked(view: &control::ViewInfo) -> control::Ids {
    if view.bot.is_some() { control::Ids::default() } else { view.shown }
}

pub(crate) fn render(report: &Report, home: Option<&Path>, now: SystemTime) -> String {
    let mut lines = Vec::new();
    lines.extend(report.view.as_ref().map(super::view::describe));
    let away = report.shown_remote.is_some() || report.shown_bot.is_some();
    let window = if away { control::Ids::default() } else { report.shown };
    let shown = report.view.as_ref().map_or(window, marked);
    let marks = Marks { shown, word: if report.view.is_some() { "view" } else { "shown" } };
    for project in report.loose() {
        project_lines(&mut lines, project, 0, home, &marks);
    }
    for group in &report.groups {
        let state = if group.collapsed { "collapsed" } else { "" };
        lines.push(line(0, "group", group.id, &[group.name.clone(), state.into()], &[]));
        for project in report.grouped(group.id) {
            project_lines(&mut lines, project, 1, home, &marks);
        }
    }
    for machine in &report.machines {
        machine_lines(&mut lines, machine, report.shown_remote.as_ref(), now);
    }
    lines.extend(report.shown_bot.as_ref().map(|bot| format!("bot {bot}  (shown)")));
    lines.extend(report.collapsed_sections.iter().map(|section| format!("section {}  collapsed", section.name())));
    lines.into_iter().map(|line| line + "\n").collect()
}

fn machine_lines(lines: &mut Vec<String>, machine: &MachineSeen, shown: Option<&ShownRemote>, now: SystemTime) {
    lines.push(format!("machine {}  {}  {}", machine.name, machine.icon, machine_state(machine, now)));
    let there = shown.filter(|shown| shown.machine == machine.name && shown.boot == machine.boot);
    let shown = there.map_or_else(control::Ids::default, |shown| control::Ids {
        project: Some(shown.project),
        workspace: Some(shown.workspace),
        tab: shown.tab,
        pane: None,
    });
    for project in &machine.projects {
        project_lines(lines, project, 1, None, &Marks { shown, word: "shown" });
    }
}

fn machine_state(machine: &MachineSeen, now: SystemTime) -> String {
    let seen = machine.seen.as_deref().and_then(|seen| machines::seen_ago(seen, now));
    match machine.state {
        State::Connecting => "connecting".into(),
        State::Linked => "linked".into(),
        State::Older => "older".into(),
        State::Unreachable => seen.map_or_else(|| "unreachable".into(), |ago| format!("unreachable · seen {ago} ago")),
    }
}

pub(crate) fn pane_table(rows: &[PaneRow]) -> Result<String> {
    tsv(&PaneRow::COLUMNS, rows)
}

pub(super) fn tsv(columns: &[&str], rows: &[impl serde::Serialize]) -> Result<String> {
    let mut text = columns.join("\t") + "\n";
    for row in rows {
        let value = serde_json::to_value(row).map_err(|e| Error::Control(e.to_string()))?;
        let cells: Vec<String> = columns.iter().map(|column| cell(&value[*column])).collect();
        text.push_str(&cells.join("\t"));
        text.push('\n');
    }
    Ok(text)
}

pub(super) fn cell(value: &Value) -> String {
    match value {
        Value::Null => "-".into(),
        Value::String(text) if text.is_empty() => "-".into(),
        Value::String(text) => text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect(),
        value => value.to_string(),
    }
}

struct Marks {
    shown: control::Ids,
    word: &'static str,
}

impl Marks {
    fn of(&self, is_shown: bool) -> Vec<&'static str> {
        if is_shown { vec![self.word] } else { Vec::new() }
    }
}

fn project_lines(lines: &mut Vec<String>, project: &ProjectInfo, depth: usize, home: Option<&Path>, marks: &Marks) {
    let shown = marks.shown;
    let paired = project.paired.flatten().map(|id| format!("paired with project {id}"));
    let parts = [project.name.clone(), crate::text::display_path(&project.path, home), paired.unwrap_or_default()];
    lines.push(line(depth, "project", project.id, &parts, &marks.of(shown.project == Some(project.id))));
    for workspace in &project.workspaces {
        let parts = workspace_parts(workspace, home);
        lines.push(line(
            depth + 1,
            "workspace",
            workspace.id,
            &parts,
            &marks.of(shown.workspace == Some(workspace.id)),
        ));
        for tab in &workspace.tabs {
            let parts = [tab.name.clone(), tab.status.clone().unwrap_or_default()];
            lines.push(line(depth + 2, "tab", tab.id, &parts, &marks.of(shown.tab == Some(tab.id))));
            for pane in &tab.panes {
                lines.push(pane_line(pane, depth + 3, marks, home));
            }
        }
    }
}

fn workspace_parts(workspace: &WorkspaceInfo, home: Option<&Path>) -> Vec<String> {
    let mut parts = vec![workspace.name.clone(), crate::text::display_path(&workspace.path, home)];
    parts.extend(workspace.branch.as_ref().map(|branch| format!("branch {branch}")));
    parts.extend(workspace.worktree.then(|| "worktree".to_string()));
    parts.extend(workspace.setup.as_deref().map(|state| match state {
        "running" => "setting up".to_string(),
        _ => "setup failed".to_string(),
    }));
    parts.extend((workspace.behind > 0).then(|| format!("{} behind", workspace.behind)));
    parts.extend(workspace.changes.filter(|c| c.files > 0).map(|c| {
        let noun = if c.files == 1 { "file" } else { "files" };
        format!("{} {noun} changed", c.files)
    }));
    parts.extend(workspace.against_base.as_ref().filter(|a| a.files > 0).map(against_base_part));
    parts.extend(workspace.pull_request.as_ref().map(pull_request_part));
    parts.extend(shared_part(&workspace.shared));
    parts.extend(workspace.closed_agents.filter(|count| *count > 0).map(|count| {
        let noun = if count == 1 { "agent" } else { "agents" };
        format!("{count} {noun} closed")
    }));
    parts
}

fn against_base_part(against: &AgainstBase) -> String {
    let noun = if against.files == 1 { "file" } else { "files" };
    format!("{} {noun} +{} \u{2212}{} vs {}", against.files, against.added, against.removed, against.base)
}

fn shared_part(shared: &[SharedInfo]) -> Option<String> {
    let (first, rest) = shared.split_first()?;
    let noun = if first.count == 1 { "file" } else { "files" };
    let mut said = format!("shares {} {noun} with workspace {}", first.count, first.workspace);
    for other in rest {
        let _ = write!(said, ", {} with workspace {}", other.count, other.workspace);
    }
    Some(said)
}

pub(super) fn pull_request_part(pull: &PullRequestInfo) -> String {
    let provider = Provider::of(&pull.provider);
    let mut said = vec![format!("{} {} {}", provider.noun(), provider.reference(pull.number), pull.state)];
    if pull.conflicts {
        said.push(pull.base.as_ref().map_or("conflicts".to_string(), |base| format!("conflicts with {base}")));
    }
    said.extend(pull.checks.as_ref().map(|checks| format!("{} {checks}", provider.checks())));
    said.extend(
        pull.stack.as_ref().map(|s| format!("layer {} of {} of stack #{} on {}", s.position, s.size, s.number, s.base)),
    );
    said.join(", ")
}

fn pane_line(pane: &PaneInfo, depth: usize, marks: &Marks, home: Option<&Path>) -> String {
    let share = pane.context.map(|percent| format!("{percent}%"));
    let share = share.or_else(|| pane.compacted.then(|| "compacted".to_string()));
    let details = [pane.model.clone(), share].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let notes = pane_notes(pane);
    let status = pane.status.clone().unwrap_or_default();
    let parts = [
        pane.program.clone().unwrap_or_else(|| "?".into()),
        if notes.is_empty() { status } else { format!("{status} ({})", notes.join(", ")) },
        details,
        pane.path.as_deref().map(|path| crate::text::display_path(path, home)).unwrap_or_default(),
    ];
    let parent = pane.parent.map(|parent| format!("parent {parent}"));
    let mut marked = marks.of(marks.shown.pane == Some(pane.id));
    marked.extend(parent.as_deref());
    let role = pane.role.as_deref().map(|role| format!("role {role}"));
    marked.extend(role.as_deref());
    marked.extend(pane.collapsed.then_some("collapsed"));
    marked.extend(pane.caller.then_some("you"));
    line(depth, "pane", pane.id, &parts, &marked)
}

fn pane_notes(pane: &PaneInfo) -> Vec<String> {
    let subagents = (pane.subagents > 0).then(|| activity::subagents_text(pane.subagents as usize));
    let held = match pane.held_sends {
        0 => None,
        1 => Some("1 message held".to_string()),
        n => Some(format!("{n} messages held")),
    };
    let flags = [
        (pane.asleep, "asleep"),
        (pane.background_shell, "background shell"),
        (pane.dialog, "dialog open"),
        (pane.survey, "survey open"),
        (pane.resuming, "resuming"),
        (pane.draft, "draft"),
        (pane.account_restart.as_deref() == Some("waiting"), "restarts after this turn"),
    ];
    let flagged = flags.into_iter().filter(|(on, _)| *on).map(|(_, note)| note.to_string());
    subagents.into_iter().chain(held).chain(flagged).collect()
}

fn line(depth: usize, kind: &str, id: u64, parts: &[String], marks: &[&str]) -> String {
    let mut text = format!("{}{kind} {id}", "  ".repeat(depth));
    for part in parts.iter().filter(|part| !part.is_empty()) {
        text.push_str("  ");
        text.push_str(part);
    }
    if !marks.is_empty() {
        let _ = write!(text, "  ({})", marks.join(", "));
    }
    text
}

#[cfg(test)]
mod tests;
