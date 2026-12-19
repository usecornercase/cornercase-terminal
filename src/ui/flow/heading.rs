use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

use super::stack::{Look, Slot, cells};
use super::{Hit, View, dim};
use crate::flows::ORCHESTRATOR;
use crate::flows::progress::stages_in_words;
use crate::text;
use crate::ui::accounts_bar::pills as pill_rects;
use crate::ui::theme::{BRAND_COLOR, WAITING_COLOR, line_colour};
use crate::ui::widgets::action_style;
use crate::ui::{AccountPill, put};

const RUNNING: &str = "running";
const REACHED: &str = "reached its end";
const LEAD_BUTTON: &str = " orchestrator ";
const STOP_BUTTON: &str = " stop… ";
const NOW_BUTTON: &str = " now ";
const CANCEL_BUTTON: &str = " cancel ";
const NOT_RUN: &str = "not run since the last change";
const NOT_STARTED: &str = "not started";
const MIN_NAME: usize = 4;
const CLOSE_ROOM: u16 = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Heading {
    pub(crate) place: String,
    pub(crate) run: u64,
    pub(crate) messages: u64,
    pub(crate) active: Option<usize>,
    pub(crate) not_run: Vec<usize>,
    pub(crate) lead: bool,
    pub(crate) accounts: Vec<AccountPill>,
    pub(crate) change: Option<String>,
    pub(crate) moving: bool,
}

fn reached(view: &View) -> bool {
    view.diagram.live.as_ref().is_some_and(|live| live.end.reached)
}

fn state(view: &View) -> (&'static str, Color) {
    if reached(view) { (REACHED, BRAND_COLOR) } else { (RUNNING, Color::Yellow) }
}

pub(super) fn draw_title(buf: &mut Buffer, row: Rect, view: &View) {
    let (word, colour) = state(view);
    let room = usize::from(row.width.saturating_sub(CLOSE_ROOM));
    let tail = text::cells(word).saturating_add(3);
    let limit = row.right();
    if room < tail.saturating_add(MIN_NAME) {
        put(buf, (row.x, row.y), &text::truncate_cells(word, room), Style::default().fg(colour), limit);
        return;
    }
    let name = text::truncate_cells(&view.name, room - tail);
    put(buf, (row.x, row.y), &name, Style::default().add_modifier(Modifier::BOLD), limit);
    let x = row.x.saturating_add(u16::try_from(text::cells(&name)).unwrap_or(0));
    put(buf, (x, row.y), " · ", dim(view.diagram.muted), limit);
    put(buf, (x.saturating_add(3), row.y), word, Style::default().fg(colour), limit);
}

fn summary(view: &View) -> Vec<Span<'static>> {
    let stages = view.diagram.stages.len();
    let muted = dim(view.diagram.muted);
    let first = match view.heading.active {
        Some(active) => format!("stage {} of {stages}", active + 1),
        None => NOT_STARTED.into(),
    };
    let mut spans = vec![Span::styled(first, Style::default())];
    for back in view.diagram.loops.iter().flatten().filter(|back| back.rounds > 0) {
        let style = if back.rounds > back.at_most { Style::default().fg(WAITING_COLOR) } else { muted };
        spans.push(Span::styled(format!(" · {} {}/{}", back.when, back.rounds, back.at_most), style));
    }
    spans
}

fn buttons_width(view: &View) -> u16 {
    let stop = cells(STOP_BUTTON);
    if view.heading.lead { cells(LEAD_BUTTON).saturating_add(1).saturating_add(stop) } else { stop }
}

fn note(view: &View) -> Option<String> {
    let stages = &view.heading.not_run;
    (!stages.is_empty()).then(|| format!("{} {NOT_RUN}", stages_in_words(stages)))
}

struct Rows {
    inline: bool,
    note: Option<u16>,
    buttons: u16,
}

fn rows(view: &View, width: u16) -> Rows {
    let summary = summary(view).iter().fold(0u16, |n, span| n.saturating_add(cells(&span.content)));
    let note = note(view).map(|note| cells(&note));
    let inline = note.is_some_and(|note| summary.saturating_add(3).saturating_add(note) <= width);
    let own = note.is_some() && !inline;
    let line = summary.saturating_add(note.filter(|_| inline).map_or(0, |note| note.saturating_add(3)));
    let fits = line.saturating_add(1).saturating_add(buttons_width(view)) <= width;
    Rows { inline, note: own.then_some(3), buttons: if fits { 2 } else { 3 + u16::from(own) } }
}

fn base_height(view: &View, width: u16) -> u16 {
    let rows = rows(view, width);
    rows.note.unwrap_or_default().max(rows.buttons) + 1
}

fn pill_rows(view: &View) -> u16 {
    u16::from(!view.heading.accounts.is_empty())
}

pub(super) fn height(view: &View, width: u16) -> u16 {
    base_height(view, width) + pill_rows(view) + u16::from(view.heading.change.is_some())
}

fn row_at(slot: &Slot, view: &View, below: u16) -> Option<Rect> {
    let y = slot.y(base_height(view, slot.area.width) + below)?;
    Some(Rect { y, height: 1, ..slot.area })
}

fn pills_row(slot: &Slot, view: &View) -> Option<Rect> {
    row_at(slot, view, 0).filter(|_| !view.heading.accounts.is_empty())
}

fn change_row(slot: &Slot, view: &View) -> Option<Rect> {
    row_at(slot, view, pill_rows(view)).filter(|_| view.heading.change.is_some())
}

fn change_buttons(row: Rect, moving: bool) -> Vec<(Rect, &'static str, Hit)> {
    let mut out = Vec::new();
    let mut right = row.right();
    let labels: &[(&'static str, Hit)] = if moving {
        &[(CANCEL_BUTTON, Hit::AccountCancel)]
    } else {
        &[(CANCEL_BUTTON, Hit::AccountCancel), (NOW_BUTTON, Hit::AccountNow)]
    };
    for (label, hit) in labels {
        let width = cells(label);
        let gap = u16::from(!out.is_empty());
        if right < row.x.saturating_add(width).saturating_add(gap) {
            break;
        }
        right -= width + gap;
        out.push((Rect { x: right, width, ..row }, *label, hit.clone()));
    }
    out
}

fn account_buttons(slot: &Slot, view: &View) -> Vec<(Rect, String, Hit)> {
    let pills = pills_row(slot, view).map(|row| Rect { x: row.x.saturating_sub(1), width: row.width + 1, ..row });
    let pills = pills.map(|row| pill_rects(row, &view.heading.accounts)).unwrap_or_default();
    let change = change_row(slot, view).map(|row| change_buttons(row, view.heading.moving)).unwrap_or_default();
    let pills = pills.into_iter().map(|(i, rect, text)| (rect, text, Hit::Account(i)));
    pills.chain(change.into_iter().map(|(rect, label, hit)| (rect, label.to_string(), hit))).collect()
}

fn draw_accounts(buf: &mut Buffer, slot: &Slot, view: &View, look: Look) {
    let buttons = account_buttons(slot, view);
    for (rect, label, _) in &buttons {
        let lit = look.hover.is_some_and(|pos| rect.contains(pos));
        put(buf, (rect.x, rect.y), label, action_style(lit), slot.area.right());
    }
    let (Some(row), Some(change)) = (change_row(slot, view), view.heading.change.as_deref()) else { return };
    let left =
        buttons.iter().filter(|(rect, ..)| rect.y == row.y).map(|(rect, ..)| rect.x).min().unwrap_or(row.right());
    let room = usize::from(left.saturating_sub(row.x).saturating_sub(1));
    let text = text::truncate_cells(change, room);
    put(buf, (row.x, row.y), &text, Style::default().fg(WAITING_COLOR), left);
}

fn buttons(slot: &Slot, view: &View) -> Vec<(Rect, &'static str, Hit)> {
    let Some(y) = slot.y(rows(view, slot.area.width).buttons) else { return Vec::new() };
    let stop = cells(STOP_BUTTON).min(slot.area.width);
    let at = |x: u16, label: &'static str, hit: Hit| {
        (Rect { x: slot.area.x + x, y, width: cells(label), height: 1 }.intersection(slot.area), label, hit)
    };
    let x = slot.area.width - stop;
    let mut out = vec![at(x, STOP_BUTTON, Hit::Stop)];
    if view.heading.lead {
        let lead = cells(LEAD_BUTTON);
        out.push(at(x.saturating_sub(lead.saturating_add(1)), LEAD_BUTTON, Hit::Role(ORCHESTRATOR.into())));
    }
    out
}

pub(super) fn hit(slot: &Slot, view: &View, pos: Position) -> Option<Hit> {
    let found = buttons(slot, view).into_iter().find(|(rect, ..)| rect.contains(pos)).map(|(.., hit)| hit);
    found.or_else(|| account_buttons(slot, view).into_iter().find(|(rect, ..)| rect.contains(pos)).map(|(.., hit)| hit))
}

fn segments(width: u16, n: usize) -> Vec<(u16, u16)> {
    let n = u16::try_from(n).unwrap_or(u16::MAX).max(1);
    let room = width.saturating_sub(n - 1);
    let (each, extra) = (room / n, room % n);
    let mut x = 0;
    (0..n)
        .map(|i| {
            let len = each + u16::from(i < extra);
            let at = (x, len);
            x += len + 1;
            at
        })
        .collect()
}

fn draw_bar(buf: &mut Buffer, slot: &Slot, view: &View) {
    let lit = reached(view);
    let line = Style::default().fg(line_colour(view.diagram.light));
    let brand = Style::default().fg(BRAND_COLOR);
    for (i, (x, len)) in segments(slot.area.width, view.diagram.stages.len()).into_iter().enumerate() {
        let on = lit || view.heading.active.is_some_and(|active| i <= active);
        let (glyph, style) = if on { ("━", brand) } else { ("─", line) };
        slot.put(buf, (1, x), &glyph.repeat(usize::from(len)), style);
    }
}

fn draw_summary(buf: &mut Buffer, slot: &Slot, view: &View) {
    let rows = rows(view, slot.area.width);
    let mut spans = summary(view);
    let orange = Style::default().fg(WAITING_COLOR);
    let note = note(view);
    if let Some(note) = note.as_deref().filter(|_| rows.inline) {
        spans.push(Span::styled(format!(" · {note}"), orange));
    }
    let mut x = 0;
    for span in spans {
        slot.put(buf, (2, x), &span.content, span.style);
        x = x.saturating_add(cells(&span.content));
    }
    if let (Some(row), Some(note)) = (rows.note, note) {
        slot.put(buf, (row, 0), &text::truncate_cells(&note, usize::from(slot.area.width)), orange);
    }
}

pub(super) fn draw(buf: &mut Buffer, slot: &Slot, view: &View, look: Look) {
    let heading = &view.heading;
    let messages = if heading.messages == 1 { "message" } else { "messages" };
    let right = format!("run {} · {} {messages}", heading.run, heading.messages);
    let width = slot.area.width;
    let tail =
        if cells(&right).saturating_add(9) <= width { slot.put_right(buf, 0, &right, dim(look.muted)) } else { 0 };
    let room = usize::from(width.saturating_sub(tail.saturating_add(1)));
    slot.put(buf, (0, 0), &text::truncate_cells(&heading.place, room), Style::default());
    draw_bar(buf, slot, view);
    draw_summary(buf, slot, view);
    for (rect, label, _) in buttons(slot, view) {
        let lit = look.hover.is_some_and(|pos| rect.contains(pos));
        put(buf, (rect.x, rect.y), label, action_style(lit), slot.area.right());
    }
    draw_accounts(buf, slot, view, look);
}
