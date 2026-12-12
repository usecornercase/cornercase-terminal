use std::time::Instant;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use ratatui::text::Span;

pub(crate) use super::todo::close;
use super::todo::header;
use super::{dim, draw_close, put};
use crate::agents::activity::Status;
use crate::flows::progress::{Edge, Progress};
use crate::flows::{Flow, ORCHESTRATOR, Role, Stage};
use crate::project::group::GROUP_STYLES;
use crate::pull_request::Mark;
use crate::text;
use crate::ui::theme::{WAITING_COLOR, pull_tag, reopen_mark, status_icon};

mod files;
mod geometry;
mod heading;
mod history;
mod paint;
mod stack;
mod team;

pub(crate) use files::{FileRow, Files};
pub(crate) use heading::Heading;
pub(crate) use history::{Entry, History, Step};
pub(crate) use team::Member;

use geometry::{Geometry, Place, layout};
use paint::Canvas;
use stack::{Look, slot};

pub(crate) const LABEL: &str = "Flow";
const RED: u8 = 9;
const HEADER: u16 = 3;
const MORE_ABOVE: &str = " ↑ more ";
const MORE_BELOW: &str = " ↓ more ";
const OWN_LONG: &str = " own worktree ";
const OWN_SHORT: &str = " own ";
const TAG_GAP: &str = " · ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Agent(Option<Status>),
    Waits(Option<Status>),
    Exited,
    Closed,
}

const CLOSED: &str = "closed";
const EXITED: &str = "exited";

impl State {
    fn gone(self) -> bool {
        matches!(self, Self::Closed | Self::Exited)
    }

    fn words(self, agent: &str) -> &str {
        match self {
            Self::Closed => CLOSED,
            Self::Exited => EXITED,
            Self::Agent(_) => agent,
            Self::Waits(_) => crate::heavy::WAITING_FOR_ROOM,
        }
    }

    fn working(self) -> bool {
        matches!(self, Self::Agent(Some(Status::Working)) | Self::Waits(Some(Status::Working)))
    }

    fn waits(self) -> bool {
        matches!(self, Self::Waits(_))
    }

    fn icon(self, muted: Color, spin: Option<u8>, lit: bool) -> Option<Span<'static>> {
        match self {
            Self::Agent(status) | Self::Waits(status) => Some(status_icon(muted, status.unwrap_or(Status::Idle), spin)),
            Self::Exited => Some(reopen_mark(lit)),
            Self::Closed => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) role: String,
    pub(crate) text: String,
    pub(crate) colour: Color,
    pub(crate) state: Option<State>,
    pub(crate) own: bool,
    pub(crate) persona: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loop {
    pub(crate) to: usize,
    pub(crate) when: String,
    pub(crate) at_most: u32,
    pub(crate) rounds: u32,
}

impl Loop {
    fn labels(&self, live: bool) -> Vec<String> {
        let (when, most, rounds) = (&self.when, self.at_most, self.rounds);
        if live {
            vec![format!("{when} · {rounds}/{most}"), format!("{when} {rounds}/{most}"), format!("{rounds}/{most}")]
        } else {
            vec![format!("{when} · at most {most}"), format!("{when} · ≤{most}"), when.clone(), format!("≤{most}")]
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Lit {
    pub(crate) edge: Edge,
    pub(crate) from: Option<usize>,
    pub(crate) to: Option<usize>,
    pub(crate) colour: Color,
    pub(crate) dot: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Ending {
    pub(crate) reached: bool,
    pub(crate) pull: Option<Mark>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Live {
    pub(crate) lit: Option<Lit>,
    pub(crate) outside: Option<Edge>,
    pub(crate) end: Ending,
    pub(crate) messages: Vec<(Edge, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Diagram {
    pub(crate) orchestrator: Node,
    pub(crate) stages: Vec<Vec<Node>>,
    pub(crate) loops: Vec<Option<Loop>>,
    pub(crate) end: &'static str,
    pub(crate) muted: Color,
    pub(crate) light: bool,
    pub(crate) spin: Option<u8>,
    pub(crate) live: Option<Live>,
    pub(crate) focus: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hit {
    Close,
    Role(String),
    Reopen,
    Edge(Edge, Option<String>),
    File(usize),
    Pull,
    Stop,
    Message(u64),
    Folder,
    Account(usize),
    AccountNow,
    AccountCancel,
}

pub(crate) fn role_colour(index: usize) -> Color {
    let colours = GROUP_STYLES.iter().map(|&(_, colour)| Color::Indexed(colour));
    let kept = colours.filter(|&colour| colour != Color::Indexed(RED) && colour != WAITING_COLOR);
    kept.cycle().nth(index).unwrap_or(Color::Indexed(GROUP_STYLES[0].1))
}

fn node_of(role: &Role, colour: Color) -> Node {
    Node {
        role: role.name.clone(),
        text: role.summary(),
        colour,
        state: None,
        own: role.own_worktree(),
        persona: role.persona().map(str::to_string),
    }
}

fn stage_nodes(flow: &Flow, n: usize, stage: &Stage, muted: Color) -> Vec<Node> {
    if stage.roles.is_empty() {
        let role = format!("stage {}", n + 1);
        return vec![Node { role, text: "no roles".into(), colour: muted, state: None, own: false, persona: None }];
    }
    let colour = |name: &str| flow.roles.iter().position(|r| r.name == name).map(|i| role_colour(i + 1));
    let found = |name: &String| match (flow.role(name), colour(name)) {
        (Some(role), Some(colour)) => node_of(role, colour),
        _ => Node {
            role: name.clone(),
            text: "not a role".into(),
            colour: muted,
            state: None,
            own: false,
            persona: None,
        },
    };
    stage.roles.iter().map(found).collect()
}

impl Diagram {
    pub(crate) fn plan(flow: &Flow, muted: Color, light: bool) -> Self {
        let stages = flow.stages.iter().enumerate().map(|(n, stage)| stage_nodes(flow, n, stage, muted)).collect();
        let loops = flow
            .stages
            .iter()
            .enumerate()
            .map(|(n, stage)| {
                let back = stage.back.as_ref().filter(|b| b.to >= 1 && b.to - 1 < n)?;
                Some(Loop { to: back.to - 1, when: back.when.trim().to_string(), at_most: back.at_most, rounds: 0 })
            })
            .collect();
        Self {
            orchestrator: node_of(&flow.orchestrator, role_colour(0)),
            stages,
            loops,
            end: flow.end.label(),
            muted,
            light,
            spin: None,
            live: None,
            focus: None,
        }
    }

    #[must_use]
    pub(crate) fn focused(self, stage: Option<usize>) -> Self {
        Self { focus: stage, ..self }
    }

    #[must_use]
    pub(crate) fn named(mut self, labels: &[(String, String)]) -> Self {
        for node in self.stages.iter_mut().flatten().chain([&mut self.orchestrator]) {
            let label = node.persona.as_ref().and_then(|id| labels.iter().find(|(known, _)| known == id));
            if let Some((_, label)) = label {
                node.persona = Some(label.clone());
            }
        }
        self
    }

    pub(crate) fn live(mut self, progress: &Progress, of: impl Fn(&str) -> State, end: Ending, now: Instant) -> Self {
        self.orchestrator.state = Some(of(ORCHESTRATOR));
        for node in self.stages.iter_mut().flatten() {
            node.state = Some(of(&node.role));
        }
        for (stage, back) in self.loops.iter_mut().enumerate() {
            if let Some(back) = back {
                back.rounds = progress.rounds(stage);
            }
        }
        let lit = progress.last.as_ref().map(|step| {
            let colour = step.from.as_deref().and_then(|from| self.colour_of(from)).unwrap_or(self.orchestrator.colour);
            let target = match step.edge {
                Edge::Forward(stage) => stage + 1,
                Edge::Loop(stage) => self.loops.get(stage).and_then(Option::as_ref).map_or(0, |b| b.to),
                Edge::Outside { to, .. } => to,
            };
            let from = match step.edge {
                Edge::Forward(stage) => step.from.as_deref().and_then(|from| self.index_in(stage, from)),
                Edge::Loop(_) | Edge::Outside { .. } => None,
            };
            let to = self.index_in(target, &step.to);
            Lit { edge: step.edge, from, to, colour, dot: step.travelled(now) }
        });
        let edges = self.edges();
        let sent = progress.sent().filter(|(edge, _)| edges.contains(edge));
        let messages = sent.map(|(edge, to)| (edge, to.to_string())).collect();
        self.live = Some(Live { lit, outside: progress.outside, end, messages });
        self
    }

    fn tag(&self) -> Option<Span<'static>> {
        self.live.as_ref()?.end.pull.map(|mark| pull_tag(self.muted, mark))
    }

    fn end_cells(&self) -> u16 {
        let label = u16::try_from(text::cells(self.end)).unwrap_or(u16::MAX);
        let tag = self.tag().map_or(0, |tag| u16::try_from(text::cells(TAG_GAP) + tag.width()).unwrap_or(u16::MAX));
        label.saturating_add(tag)
    }

    fn edges(&self) -> Vec<Edge> {
        let forward = (0..self.stages.len().saturating_sub(1)).map(Edge::Forward);
        let loops = self.loops.iter().enumerate().filter(|(_, b)| b.is_some()).map(|(stage, _)| Edge::Loop(stage));
        forward.chain(loops).chain(self.outside()).collect()
    }

    fn outside(&self) -> Option<Edge> {
        self.live.as_ref().and_then(|live| live.outside)
    }

    fn colour_of(&self, role: &str) -> Option<Color> {
        let nodes = self.stages.iter().flatten().chain([&self.orchestrator]);
        nodes.into_iter().find(|n| n.role == role).map(|n| n.colour)
    }

    fn branch_role(&self, edge: Edge, branch: usize) -> Option<&str> {
        let Edge::Forward(stage) = edge else { return None };
        self.stages.get(stage + 1)?.get(branch).map(|node| node.role.as_str())
    }

    fn sent(&self, edge: Edge, to: Option<&str>) -> bool {
        let messages = self.live.as_ref().map(|live| live.messages.as_slice()).unwrap_or_default();
        messages.iter().any(|(e, role)| *e == edge && to.is_none_or(|to| role == to))
    }

    fn index_in(&self, stage: usize, role: &str) -> Option<usize> {
        self.stages.get(stage)?.iter().position(|n| n.role == role)
    }

    fn node(&self, place: Place) -> Option<&Node> {
        match place {
            Place::Orchestrator => Some(&self.orchestrator),
            Place::Role { stage, index } => self.stages.get(stage)?.get(index),
        }
    }

    fn natural_width(&self) -> u16 {
        let preferred = geometry::preferred(self);
        let rows = self.stages.iter().map(|nodes| geometry::row_width(nodes.len(), preferred));
        let boxes = rows.max().unwrap_or(0).max(preferred);
        let cells = |text: &str| u16::try_from(text::cells(text)).unwrap_or(u16::MAX);
        let label = self.loops.iter().flatten().map(|b| cells(&b.labels(self.live.is_some())[0])).max();
        let label = label.map_or(0, |n| n.saturating_add(3).saturating_mul(2));
        let lanes = u16::try_from(self.loops.iter().flatten().count()).unwrap_or(u16::MAX).saturating_mul(2);
        let outside = if self.outside().is_some() { 2 } else { 0 };
        let end = cells(self.end).saturating_add(2).saturating_mul(2);
        boxes.max(label).max(end).saturating_add(lanes).saturating_add(outside)
    }

    fn fit(&self, width: u16) -> u16 {
        self.natural_width().min(width)
    }
}

pub(crate) fn diagram_height(diagram: &Diagram, width: u16) -> u16 {
    layout(diagram, diagram.fit(width)).height
}

fn placed(diagram: &Diagram, area: Rect) -> (Geometry, Rect) {
    let width = diagram.fit(area.width);
    let x = area.x + (area.width - width) / 2;
    (layout(diagram, width), Rect { x, width, ..area })
}

pub(crate) fn max_scroll(diagram: &Diagram, area: Rect) -> u16 {
    diagram_height(diagram, area.width).saturating_sub(area.height)
}

pub(crate) fn scroll_to(diagram: &Diagram, area: Rect, stage: usize, scroll: u16) -> u16 {
    let (geometry, _) = placed(diagram, area);
    let rows = geometry.boxes.iter().filter(|b| matches!(b.place, Place::Role { stage: s, .. } if s == stage));
    let (top, bottom) = rows.fold((u16::MAX, 0), |(top, bottom), b| (top.min(b.rect.y), bottom.max(b.rect.bottom())));
    if top == u16::MAX {
        return scroll.min(max_scroll(diagram, area));
    }
    let scroll = if top < scroll {
        top
    } else if bottom > scroll.saturating_add(area.height) {
        bottom.saturating_sub(area.height).min(top)
    } else {
        scroll
    };
    scroll.min(max_scroll(diagram, area))
}

pub(crate) fn draw_scrolled(buf: &mut Buffer, area: Rect, diagram: &Diagram, scroll: u16, hover: Option<Position>) {
    let scroll = scroll.min(max_scroll(diagram, area));
    draw_diagram(buf, area, diagram, scroll, hover);
    markers(buf, area, diagram.muted, scroll, diagram_height(diagram, area.width));
}

fn markers(buf: &mut Buffer, area: Rect, muted: Color, scroll: u16, total: u16) {
    let more = |buf: &mut Buffer, y: u16, text: &str| {
        let x = area.right().saturating_sub(u16::try_from(text::cells(text)).unwrap_or(0));
        put(buf, (x, y), text, dim(muted), area.right());
    };
    if scroll > 0 && area.height > 0 {
        more(buf, area.y, MORE_ABOVE);
    }
    if total.saturating_sub(scroll) > area.height && area.height > 0 {
        more(buf, area.bottom() - 1, MORE_BELOW);
    }
}

pub(crate) fn draw_diagram(buf: &mut Buffer, area: Rect, diagram: &Diagram, scroll: u16, hover: Option<Position>) {
    let (geometry, area) = placed(diagram, area);
    paint::paint(&mut Canvas::new(buf, area, scroll), diagram, &geometry, hover);
}

pub(crate) fn diagram_hit(area: Rect, diagram: &Diagram, scroll: u16, pos: Position) -> Option<Hit> {
    let (geometry, area) = placed(diagram, area);
    paint::hit(area, diagram, &geometry, scroll, pos)
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct View {
    pub(crate) name: String,
    pub(crate) task: String,
    pub(crate) heading: Heading,
    pub(crate) team: Vec<Member>,
    pub(crate) diagram: Diagram,
    pub(crate) history: History,
    pub(crate) files: Option<Files>,
    pub(crate) scroll: u16,
}

struct Tops {
    team: u16,
    diagram: u16,
    history: u16,
    files: u16,
    total: u16,
}

fn tops(view: &View, width: u16) -> Tops {
    let team = heading::height(view, width);
    let team_height = team::height(&view.team);
    let diagram = team.saturating_add(team_height).saturating_add(u16::from(team_height > 0));
    let history = diagram.saturating_add(diagram_height(&view.diagram, width));
    let files = history.saturating_add(history::height(&view.history, width));
    let total = files.saturating_add(files::height(view.files.as_ref()));
    Tops { team, diagram, history, files, total }
}

fn content_height(view: &View, width: u16) -> u16 {
    tops(view, width).total
}

pub(crate) fn body(area: Rect) -> Rect {
    let y = area.y.saturating_add(HEADER).min(area.bottom());
    Rect { x: area.x + 1, y, width: area.width.saturating_sub(2), height: area.bottom() - y }
}

pub(crate) fn scrolled(area: Rect, view: &View, delta: isize) -> u16 {
    let body = body(area);
    let most = content_height(view, body.width).saturating_sub(body.height);
    let scroll = isize::try_from(view.scroll).unwrap_or(0).saturating_add(delta).max(0);
    u16::try_from(scroll).unwrap_or(u16::MAX).min(most)
}

fn section_hit(body: Rect, view: &View, scroll: u16, pos: Position) -> Option<Hit> {
    let tops = tops(view, body.width);
    let at = |top| slot(body, top, scroll);
    if let Some(hit) = at(0).and_then(|s| heading::hit(&s, view, pos)) {
        return Some(hit);
    }
    if let Some(hit) = at(tops.team).and_then(|s| team::hit(&s, &view.team, pos)) {
        return Some(hit);
    }
    if let Some(hit) = at(tops.history).and_then(|s| history::hit(&s, &view.history, pos)) {
        return Some(hit);
    }
    if let (Some(files), Some(s)) = (&view.files, at(tops.files))
        && let Some(hit) = files::hit(&s, files, pos)
    {
        return Some(hit);
    }
    let s = at(tops.diagram)?;
    diagram_hit(s.area, &view.diagram, s.skip, pos)
}

pub(crate) fn hit(area: Rect, view: &View, pos: Position) -> Option<Hit> {
    if close(area).contains(pos) {
        return Some(Hit::Close);
    }
    let body = body(area);
    if !body.contains(pos) {
        return None;
    }
    section_hit(body, view, scrolled(area, view, 0), pos)
}

fn draw_sections(buf: &mut Buffer, body: Rect, view: &View, (scroll, hover): (u16, Option<Position>)) {
    let (muted, light) = (view.diagram.muted, view.diagram.light);
    let look = Look { muted, light, hover };
    let tops = tops(view, body.width);
    let at = |top| slot(body, top, scroll);
    if let Some(s) = at(0) {
        heading::draw(buf, &s, view, look);
    }
    if let Some(s) = at(tops.team) {
        team::draw(buf, &s, &view.team, (look, view.diagram.spin));
    }
    if let Some(s) = at(tops.diagram) {
        draw_diagram(buf, s.area, &view.diagram, s.skip, hover);
    }
    if let Some(s) = at(tops.history) {
        history::draw(buf, &s, &view.history, look);
    }
    if let (Some(files), Some(s)) = (&view.files, at(tops.files)) {
        files::draw(buf, &s, files, look);
    }
}

pub(crate) fn draw(f: &mut Frame, area: Rect, view: &View, hover: Option<Position>) {
    let buf = f.buffer_mut();
    let row = header(area);
    heading::draw_title(buf, row, view);
    draw_close(buf, close(area), hover, view.diagram.muted);
    let task = text::truncate_cells(view.task.lines().next().unwrap_or_default(), usize::from(row.width));
    put(buf, (row.x, row.y + 1), &task, dim(view.diagram.muted), row.right().min(area.right()));
    let body = body(area);
    let scroll = scrolled(area, view, 0);
    let hover = hover.filter(|p| body.contains(*p));
    draw_sections(buf, body, view, (scroll, hover));
    markers(buf, body, view.diagram.muted, scroll, content_height(view, body.width));
}

#[cfg(test)]
mod tests;
