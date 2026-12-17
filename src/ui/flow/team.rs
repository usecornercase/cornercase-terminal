use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::{Color, Modifier, Style};

use super::stack::{Look, Slot, cells, count};
use super::{Hit, State, dim};
use crate::text;

const TITLE: &str = "Team";
const LEAD: u16 = 2;
const MIN_ROLE: u16 = 4;
const MIN_TEXT: u16 = 4;
const MIN_BRANCH: u16 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Member {
    pub(crate) role: String,
    pub(crate) agent: String,
    pub(crate) colour: Color,
    pub(crate) state: State,
    pub(crate) branch: Option<String>,
    pub(crate) pane: Option<u64>,
}

pub(super) fn height(team: &[Member]) -> u16 {
    if team.is_empty() { 0 } else { LEAD.saturating_add(count(team.len())) }
}

pub(super) fn hit(slot: &Slot, team: &[Member], pos: Position) -> Option<Hit> {
    let index = usize::from(slot.row_at(pos)?.checked_sub(LEAD)?);
    let member = team.get(index).filter(|member| member.state != State::Closed)?;
    if member.state == State::Exited && pos.x == slot.area.x {
        return Some(Hit::Reopen);
    }
    Some(Hit::Role(member.role.clone()))
}

struct Fit {
    role: String,
    role_w: u16,
    agent: Option<String>,
    branch: Option<String>,
    pane: String,
}

fn pane_text(member: &Member) -> String {
    match (member.state, member.pane) {
        (State::Closed, _) | (_, None) => String::new(),
        (_, Some(pane)) => format!("pane {pane}"),
    }
}

fn cut(text: &str, room: u16, least: u16) -> Option<String> {
    (room >= least).then(|| text::truncate_cells(text, usize::from(room)))
}

fn fit(member: &Member, width: u16, longest: u16) -> Fit {
    let pane = pane_text(member);
    let pane_w = cells(&pane);
    let gap = u16::from(pane_w > 0);
    let after_icon = width.saturating_sub(2).saturating_sub(pane_w.saturating_add(gap));
    let role_w = longest.min(after_icon).max(MIN_ROLE.min(longest));
    let role = text::truncate_cells(&member.role, usize::from(role_w));
    let left = after_icon.saturating_sub(role_w.saturating_add(2));
    let said = member.state.words(&member.agent);
    let branch = member.branch.as_deref().filter(|_| member.state != State::Closed);
    let (agent, branch) =
        if member.state.waits() { branch_first(said, branch, left) } else { words_first(said, branch, left) };
    Fit { role, role_w, agent, branch, pane }
}

fn words_first(said: &str, branch: Option<&str>, left: u16) -> (Option<String>, Option<String>) {
    let agent = cut(said, left, MIN_TEXT);
    let left = left.saturating_sub(agent.as_deref().map_or(0, |a| cells(a).saturating_add(2)));
    let branch = branch.filter(|b| cells(b).saturating_add(2) <= left).and_then(|b| cut(b, left - 2, MIN_BRANCH));
    (agent, branch)
}

fn branch_first(said: &str, branch: Option<&str>, left: u16) -> (Option<String>, Option<String>) {
    let kept = branch.map(|b| (b, cells(b).saturating_add(2))).filter(|&(_, w)| w.saturating_add(MIN_TEXT) <= left);
    match kept {
        Some((branch, used)) => (cut(said, left - used, MIN_TEXT), Some(branch.to_string())),
        None => words_first(said, branch, left),
    }
}

fn icon(member: &Member, look: Look, spin: Option<u8>, lit: bool) -> ratatui::text::Span<'static> {
    let muted = look.muted;
    member.state.icon(muted, spin, lit).unwrap_or_else(|| ratatui::text::Span::styled("·", dim(muted)))
}

fn lit(slot: &Slot, look: Look, (row, member): (u16, &Member)) -> bool {
    member.state == State::Exited && look.hover.is_some_and(|pos| pos.x == slot.area.x && slot.row_at(pos) == Some(row))
}

fn draw_row(buf: &mut Buffer, slot: &Slot, (row, member): (u16, &Member), longest: (u16, Look, Option<u8>)) {
    let (longest, look, spin) = longest;
    let fit = fit(member, slot.area.width, longest);
    let icon = icon(member, look, spin, lit(slot, look, (row, member)));
    slot.put(buf, (row, 0), &icon.content, icon.style);
    let role = if member.state.gone() {
        dim(look.muted)
    } else {
        Style::default().fg(member.colour).add_modifier(Modifier::BOLD)
    };
    slot.put(buf, (row, 2), &fit.role, role);
    let mut x = fit.role_w.saturating_add(4);
    let said = if member.state.waits() { Style::default().fg(Color::Yellow) } else { dim(look.muted) };
    for (part, style) in [(&fit.agent, said), (&fit.branch, dim(look.muted))] {
        let Some(part) = part else { continue };
        slot.put(buf, (row, x), part, style);
        x = x.saturating_add(cells(part)).saturating_add(2);
    }
    slot.put_right(buf, row, &fit.pane, dim(look.muted));
}

pub(super) fn draw(buf: &mut Buffer, slot: &Slot, team: &[Member], (look, spin): (Look, Option<u8>)) {
    if team.is_empty() {
        return;
    }
    slot.title(buf, 1, (TITLE, &team.len().to_string()), look.muted);
    let longest = team.iter().map(|member| cells(&member.role)).max().unwrap_or(0);
    for (i, member) in team.iter().enumerate() {
        let row = LEAD + count(i);
        if member.state != State::Closed {
            slot.shade(buf, row..row + 1, look);
        }
        draw_row(buf, slot, (row, member), (longest, look, spin));
    }
}
