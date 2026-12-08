use crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};

use super::App;
use super::flow_runs::Starting;
use super::flows_dialog::plan;
use super::input::wheel;
use super::overlay::Overlay;
use super::text_fields::FieldArea;
use crate::accounts::AgentAccounts;
use crate::agents::Known;
use crate::editor::Editor;
use crate::flows::start::{Action, Focus, Hit, Room, Start};
use crate::git;
use crate::issues::browser;
use crate::list::COMBO_ROWS;
use crate::project::Hierarchy;
use crate::ui::{self, StartHit};

mod run_on;
mod tight;

use run_on::Run;

impl App {
    pub(super) fn start_flow_in(&self, project: u64) -> Option<Start> {
        let project = &self.projects[self.projects.project_index(project)?];
        let listing = self.flow_listing(Some(&project.path));
        let start = Start::new(project.id, self.project_label(project), git::is_repo_root(&project.path), listing)
            .with_run_on(self.run_on_for(project.id))
            .with_personas(self.persona_labels());
        let Some(choices) = self.account_choices() else { return Some(start) };
        Some(start.with_accounts(flow_accounts(&choices)))
    }

    pub(super) fn start_flow_here(&self) -> Option<Start> {
        self.project().and_then(|project| self.start_flow_in(project.id))
    }

    pub(super) fn open_start_flow(&mut self, start: Option<Start>) {
        let Some(start) = start else { return };
        self.screen.nav = None;
        let back = self.overlay.take().filter(|o| matches!(o, Overlay::Issues(_))).map(Box::new);
        self.overlay = Some(Overlay::StartFlow { start: Box::new(start), back });
        self.follow_start_tight();
    }

    fn start_flow(&mut self) -> Option<&mut Start> {
        match &mut self.overlay {
            Some(Overlay::StartFlow { start, .. }) => Some(start.as_mut()),
            _ => None,
        }
    }

    pub(super) fn start_text(&mut self, area: Rect) -> Option<(FieldArea, &mut Editor)> {
        let start = self.start_flow()?;
        let text = ui::start_prompt(area, shape(start, area));
        let top = start.prompt.scroll();
        Some((FieldArea { text, width: usize::from(text.width), top, scrolls: true }, &mut start.prompt))
    }

    pub(super) fn prompt_edited(&mut self) {
        if let Some(start) = self.start_flow() {
            start.typed();
        }
    }

    pub(super) fn start_flow_key(&mut self, key: KeyEvent, area: Rect) {
        let Some(start) = self.start_flow() else { return };
        let room = room(start, area);
        let action = start.key(key, room);
        self.start_flow_act(action, area);
        self.follow_start_tight();
    }

    pub(super) fn start_flow_paste(&mut self, text: &str, area: Rect) {
        if let Some(start) = self.start_flow() {
            let room = room(start, area);
            start.paste(text, room);
        }
    }

    pub(super) fn start_flow_mouse(&mut self, ev: MouseEvent, pos: Position, area: Rect) {
        match wheel(ev.kind) {
            Some(delta) => self.start_flow_wheel(delta, pos, area),
            None if ev.kind == MouseEventKind::Down(MouseButton::Left) => self.start_flow_click(pos, area),
            None => return,
        }
        self.follow_start_tight();
    }

    fn start_flow_wheel(&mut self, delta: isize, pos: Position, area: Rect) {
        let Some(start) = self.start_flow() else { return };
        if start.accounts_open() {
            start.scroll_accounts(delta, COMBO_ROWS);
            return;
        }
        let preview =
            ui::start_preview(area, shape(start, area)).map(ui::preview_body).filter(|body| body.contains(pos));
        if let (Some(body), Some(saved)) = (preview, start.selected()) {
            let most = ui::flow::max_scroll(&plan(&saved.flow), body);
            start.scroll_preview(delta, most);
        } else if ui::start_prompt(area, shape(start, area)).contains(pos) {
            let room = room(start, area);
            start.scroll_prompt(delta, room);
        } else {
            start.scroll_list(delta.signum());
        }
    }

    fn start_flow_click(&mut self, pos: Position, area: Rect) {
        let Some(start) = self.start_flow() else { return };
        let room = room(start, area);
        let ui::Overlay::StartFlow(view) = start_flow_view(start, area) else { return };
        let hit = match ui::start_hit(area, &view, pos) {
            Some(StartHit::Row(i)) => Hit::Row(i),
            Some(StartHit::RunOn(at)) => Hit::RunOn(at.checked_sub(1)),
            Some(StartHit::Prompt { line, col }) => Hit::Prompt { line, col },
            Some(StartHit::Branch) => Hit::Branch,
            Some(StartHit::Workspace) => Hit::Workspace,
            Some(StartHit::Account(n)) => Hit::Account(start.shown_accounts()[n]),
            Some(StartHit::Choose(i)) => Hit::Choose(i),
            Some(StartHit::Close) => Hit::Close,
            Some(StartHit::Button(i)) => Hit::Button(view.buttons[i]),
            None => return,
        };
        let action = start.hit(hit, room);
        self.start_flow_act(action, area);
    }

    fn run_open_on(&self, project: u64, branch: &str) -> bool {
        self.runs.all().iter().any(|run| {
            self.projects.workspace_index(run.workspace).is_some_and(|at| {
                self.projects[at.project()].id == project
                    && git::branch(&self.projects.workspace(at).path).as_deref() == Some(branch)
            })
        })
    }

    pub(super) fn start_flow_settled(&mut self, failure: Option<&str>) -> bool {
        let Some(start) = self.start_flow().filter(|start| start.waiting) else { return false };
        match failure {
            Some(why) => start.failed(why),
            None => self.overlay = None,
        }
        self.follow_start_tight();
        true
    }

    fn start_flow_act(&mut self, action: Action, area: Rect) {
        match action {
            Action::None => {}
            Action::RunOn => self.start_flow_run_on_chosen(),
            Action::CloneThere => self.start_flow_clone(),
            Action::AskAgain => self.check_shown(true),
            Action::Close => {
                if let Some(Overlay::StartFlow { back, .. }) = self.overlay.take() {
                    self.overlay = back.map(|back| *back);
                }
            }
            Action::Edit(origin, name) => {
                let project = self.start_flow().map(|start| start.project);
                self.open_flows(project, Some((&origin, &name)));
            }
            Action::Start { flow, task, branch, workspace, accounts, later } => {
                self.start_flow_run(Run { flow, task, branch, workspace, accounts }, later, area);
            }
        }
    }

    fn start_flow_run(&mut self, run: Run, later: bool, area: Rect) {
        let Some(start) = self.start_flow() else { return };
        let project = start.project;
        if start.machine().is_some() {
            self.start_flow_there(run);
        } else if later {
            self.start_flow_later(project, run, area);
        } else if !self.start_flow_lost_room() {
            self.start_flow_now(project, run, area);
        }
    }

    fn starting_of(&self, run: Run) -> Result<Starting, String> {
        let accounts = self.requested_accounts(None, &run.accounts)?;
        let mut starting = Starting::new(*run.flow, run.task, run.branch, accounts);
        starting.name = run.workspace;
        Ok(starting)
    }

    fn start_flow_now(&mut self, project: u64, run: Run, area: Rect) {
        let branch = run.branch.clone();
        let started = self.starting_of(run).and_then(|starting| self.start_run(project, starting, area));
        let opened = started.is_ok() && self.run_open_on(project, &branch);
        match (started, self.start_flow()) {
            (Ok(()), _) if opened => self.overlay = None,
            (Ok(()), Some(start)) => start.waiting = true,
            (Err(why), Some(start)) => start.notice = Some(why),
            (_, None) => {}
        }
    }
}

fn frame(area: Rect) -> Room {
    Room { wide: ui::flows_wide(area), buttons: usize::from(ui::start_width(area)), ..Room::default() }
}

fn shape(start: &Start, area: Rect) -> ui::StartShape {
    let diagram = start.diagram_on_top(frame(area));
    ui::StartShape::new(start.flows.len(), start.warnings().len(), start.selected().is_some(), diagram)
        .with_accounts(start.shown_accounts().len())
        .with_workspace(start.issue.is_some())
        .with_run_on(start.run_on.is_some())
}

fn room(start: &Start, area: Rect) -> Room {
    let prompt = ui::start_prompt(area, shape(start, area));
    Room { width: usize::from(prompt.width), height: usize::from(prompt.height), ..frame(area) }
}

pub(super) fn start_flow_view(start: &Start, area: Rect) -> ui::Overlay {
    let room = room(start, area);
    let shown = start.shown_accounts();
    ui::Overlay::StartFlow(Box::new(ui::StartFlow {
        title: start.title(),
        heading: start.heading(),
        items: start.items(),
        cursor: start.cursor,
        preview_scroll: start.preview,
        prompt: start.prompt.clone(),
        branch: start.branch.clone(),
        workspace: start.issue.is_some().then(|| start.workspace.clone()),
        focus: start.focus,
        warnings: start.warnings(),
        note: match start.starting_there() {
            Some(starting) => Some(ui::Note::Info(starting)),
            None if start.waiting => Some(ui::Note::Busy("creating the worktree and starting the team…")),
            None => start.notice.clone().map(ui::Note::Error),
        },
        hint: start.hint(),
        buttons: start.buttons(room),
        preview: start.selected().map(|saved| saved.flow.clone()),
        personas: start.personas.clone(),
        diagram: start.diagram_on_top(room),
        accounts: shown
            .iter()
            .map(|i| ui::StartAccount {
                kind: start.accounts[*i].kind.clone(),
                combo: start.accounts[*i].combo.clone(),
            })
            .collect(),
        focused_account: shown.iter().position(|i| start.focus == Focus::Account(*i)),
        run_on: start
            .run_on_spans(Style::default().fg(Color::DarkGray))
            .map(|spans| ui::RunOnRow { spans, choices: start.run_on_choices() }),
    }))
}

pub(super) fn flow_accounts(choices: &browser::Accounts) -> Vec<AgentAccounts> {
    let agent = |kind: &Known| {
        let agent = choices.agents.get(kind.name())?;
        Some(AgentAccounts::new(kind.name().to_string(), &agent.names, agent.labels.clone(), &agent.active))
    };
    Known::ALL.iter().filter_map(agent).collect()
}
