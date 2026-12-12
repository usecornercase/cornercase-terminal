use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::View;
use super::chrome::{draw_back_button, draw_border};
use super::layout::{Areas, Border};
use super::rows::{MIN_MENU_ROW_WIDTH, draw_close_in};
use super::rows::{Rows, Tags, draw_hidden, draw_rail, marker, row_close_button};
use super::sections::draw_section_title;
use super::theme::{agent_icon, status_icon};
use super::widgets::{button_style, dim, draw_band, draw_button, draw_separator, middle};
use super::workspaces::{DetailLine, Details, Guide, MachineTag, draw_details, draw_guide};
use super::workspaces::{dim_row, machine_span, seen_note, spin};
use crate::agents::activity::Status;
use crate::state::Section;
use crate::text::{CRUMB_SEPARATOR, truncate_right};

pub(crate) const AGENTS_LABEL: &str = "Agents ›";

const AGENTS_TITLE: &str = "Agents";

const NO_AGENTS: &str = "no agents running";

const AGENT_LINES: u16 = 2;

const MIN_WORKSPACE_WIDTH: usize = 4;

const MIN_ROLE_WIDTH: usize = 4;

const MIN_PLACE_WIDTH: usize = 2;

const ROLE_SEPARATOR: &str = " · ";

const GUIDE_STEP: usize = 2;

const COLLAPSED: &str = "▸";

const EXPANDED: &str = "▾";

pub(crate) fn agent_fold(row: Rect, depth: usize) -> Rect {
    let width = u16::try_from(GUIDE_STEP * depth + 2).unwrap_or(u16::MAX);
    Rect { width, ..row }.intersection(row)
}

pub(crate) fn agent_close(row: Rect, pitch: u16) -> Rect {
    if row.width < MIN_MENU_ROW_WIDTH { Rect::default() } else { row_close_button(row, pitch) }
}

pub(crate) fn agent_rows(list: Rect, pitch: u16, agents: usize, scroll: usize) -> Rows {
    Rows { list, heights: vec![pitch.max(AGENT_LINES); agents], button: 0, scroll }
}

pub(crate) fn agent_row(list: Rect, pitch: u16, agents: usize, scroll: usize, i: usize) -> Rect {
    agent_rows(list, pitch, agents, scroll).item(i)
}

pub(crate) fn agent_hit(list: Rect, pitch: u16, agents: usize, scroll: usize, pos: Position) -> Option<usize> {
    agent_rows(list, pitch, agents, scroll).at(pos)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentEntry {
    pub(crate) status: Option<Status>,
    pub(crate) agent: String,
    pub(crate) project: String,
    pub(crate) workspace: Option<String>,
    pub(crate) role: Option<String>,
    pub(crate) place: bool,
    pub(crate) details: Details,
    pub(crate) active: bool,
    pub(crate) depth: usize,
    pub(crate) last: bool,
    pub(crate) rails: Vec<bool>,
    pub(crate) fold: Option<bool>,
    pub(crate) hidden: usize,
    pub(crate) attention: Option<Status>,
    pub(crate) machine: Option<MachineTag>,
    pub(crate) here: Option<MachineTag>,
}

pub(crate) struct AgentsView {
    pub(crate) entries: Vec<AgentEntry>,
    pub(crate) scroll: usize,
}

pub(super) fn draw_agents(f: &mut Frame, view: &View, agents: &AgentsView, areas: &Areas) {
    if areas.agents.is_empty() {
        if !areas.agents_button.is_empty() {
            let style = button_style(view, areas.agents_button, Style::default().fg(Color::Cyan), Color::Cyan);
            draw_button(f, areas.agents_button, "", AGENTS_LABEL, style);
        }
        return;
    }
    draw_separator(f, view.line(), areas.agents_line);
    draw_border(f, view, areas.agents_border, Border::Agents);
    if areas.compact() {
        draw_back_button(f, view, areas);
    }
    draw_section_title(f, view, areas, Section::Agents, AGENTS_TITLE);
    if areas.folded.agents {
        return;
    }
    let list = areas.agents_list;
    let rows = agent_rows(list, areas.pitch, agents.entries.len(), agents.scroll);
    if agents.entries.is_empty() {
        let first = Rect { height: areas.pitch.min(list.height), ..list };
        f.render_widget(Paragraph::new(Span::styled(format!("  {NO_AGENTS}"), dim(view.muted))), middle(first));
    }
    for (i, entry) in agents.entries.iter().enumerate() {
        let r = rows.item(i);
        if !r.is_empty() {
            draw_agent(f, view, r, areas.pitch, entry);
        }
    }
    let indices: Vec<usize> = (0..agents.entries.len()).collect();
    draw_hidden(f, view.muted, &rows, &indices, |_| true);
}

pub(super) fn draw_agent(f: &mut Frame, view: &View, r: Rect, pitch: u16, entry: &AgentEntry) {
    let bg = view.row_background(r, entry.active);
    let machine = entry.machine.as_ref();
    let spin = spin(machine, view.spin);
    let mut line = vec![marker(entry.active), Span::raw(" ".repeat(GUIDE_STEP * entry.depth))];
    if let Some(status) = entry.status {
        line.extend([agent_icon(view.muted, status, spin, entry.details.asleep), Span::raw(" ")]);
    }
    let indent = line.iter().map(Span::width).sum::<usize>();
    let close = agent_close(r, pitch);
    let room = usize::from(r.width).saturating_sub(indent + usize::from(close.width) + 1);
    let colour = if entry.active { Color::Reset } else { view.soft };
    let tags = row_tags(entry, view.muted, spin, room);
    let place = agent_place(entry, room.saturating_sub(tags.reserved()), Style::default().fg(colour), dim(view.muted));
    let used: usize = place.iter().map(Span::width).sum();
    line.extend(place);
    tags.push_onto(&mut line, used, room);
    draw_band(f, r, Line::from(line), bg);
    if machine.is_none() {
        draw_close_in(f, view, r, close, bg);
    }
    draw_fold(f, view.muted, r, entry);
    draw_second_line(f, view.muted, (r, close, indent), entry);
    draw_guides(f, view.line(), r, entry);
    if entry.active {
        draw_rail(f, r);
    }
    dim_row(f, r, machine);
}

fn draw_second_line(f: &mut Frame, muted: Color, (row, buttons, indent): (Rect, Rect, usize), entry: &AgentEntry) {
    let note = seen_note(entry.status, entry.machine.as_ref());
    let (details, agent) = match &note {
        Some(note) => (&Details::default(), note),
        None => (&entry.details, &entry.agent),
    };
    draw_details(f, muted, DetailLine { row, buttons, details, agent: Some(agent), indent });
}

fn row_tags(entry: &AgentEntry, muted: Color, spin: Option<u8>, room: usize) -> Tags {
    let machine = entry.machine.as_ref().or(entry.here.as_ref()).map(|tag| machine_span(tag, room, muted));
    let (attention, count) = fold_tags(entry, muted, spin);
    let mut kept = [attention, machine, count];
    for drop in (0..kept.len()).rev() {
        let tags: Vec<Span<'static>> = [&kept[0], &kept[2], &kept[1]].into_iter().flatten().cloned().collect();
        let wanted = tags.len();
        let fitted = Tags::fit(tags, room.saturating_sub(MIN_PLACE_WIDTH));
        if fitted.count() == wanted {
            return fitted;
        }
        kept[drop] = None;
    }
    Tags::fit(Vec::new(), room)
}

fn fold_tags(entry: &AgentEntry, muted: Color, spin: Option<u8>) -> (Option<Span<'static>>, Option<Span<'static>>) {
    if entry.fold != Some(true) {
        return (None, None);
    }
    let attention = entry.attention.map(|status| status_icon(muted, status, spin));
    let count = (entry.hidden > 0).then(|| Span::styled(format!("+{}", entry.hidden), Style::default().fg(muted)));
    (attention, count)
}

fn draw_fold(f: &mut Frame, muted: Color, r: Rect, entry: &AgentEntry) {
    let Some(collapsed) = entry.fold else { return };
    let x = agent_fold(r, entry.depth).right().saturating_sub(1);
    let y = middle(r).y;
    let glyph = if collapsed { COLLAPSED } else { EXPANDED };
    if let Some(cell) = f.buffer_mut().cell_mut((x, y)).filter(|cell| cell.symbol() == " ") {
        cell.set_symbol(glyph).set_fg(muted);
    }
}

fn draw_guides(f: &mut Frame, colour: Color, r: Rect, entry: &AgentEntry) {
    if entry.depth == 0 {
        return;
    }
    let column = |depth: usize| r.x.saturating_add(u16::try_from(GUIDE_STEP * depth).unwrap_or(u16::MAX));
    for (k, _) in entry.rails.iter().enumerate().filter(|(_, rail)| **rail) {
        draw_guide(f, colour, column(k + 1), r, Guide::Bar);
    }
    let own = if entry.last { Guide::End } else { Guide::Tee };
    draw_guide(f, colour, column(entry.depth), r, own);
}

fn agent_place(entry: &AgentEntry, room: usize, name: Style, separator: Style) -> Vec<Span<'static>> {
    if let Some(role) = entry.role.as_deref().filter(|_| !entry.place) {
        return vec![Span::styled(truncate_right(role, room), name)];
    }
    let project = entry.project.chars().count();
    let rest = room.saturating_sub(project + CRUMB_SEPARATOR.chars().count());
    let mut spans = match entry.workspace.as_deref().filter(|_| rest >= MIN_WORKSPACE_WIDTH) {
        Some(workspace) => vec![
            Span::styled(entry.project.clone(), name),
            Span::styled(CRUMB_SEPARATOR, separator),
            Span::styled(truncate_right(workspace, rest), name),
        ],
        None => vec![Span::styled(truncate_right(&entry.project, room), name)],
    };
    if let Some(role) = &entry.role {
        let used: usize = spans.iter().map(|span| span.content.chars().count()).sum();
        let left = room.saturating_sub(used + ROLE_SEPARATOR.chars().count());
        if left >= MIN_ROLE_WIDTH {
            spans.push(Span::styled(ROLE_SEPARATOR, separator));
            spans.push(Span::styled(truncate_right(role, left), name));
        }
    }
    spans
}
