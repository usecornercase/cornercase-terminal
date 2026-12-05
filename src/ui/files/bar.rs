use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};

use super::{BACK_WIDTH, CURRENT, Hit, QueryField, View, draw_query, parts};
use crate::files::Mode;
use crate::ui::{dim, hovered_at as hovered, put, surface_colour};

const NAME_PLACEHOLDER: &str = "file names";
const TEXT_PLACEHOLDER: &str = "text in the files";

fn label(mode: Mode) -> &'static str {
    match mode {
        Mode::Text => "text",
        Mode::Name => "names",
    }
}

fn width(mode: Mode) -> u16 {
    u16::try_from(label(mode).chars().count() + 2).unwrap_or(u16::MAX)
}

fn switch(area: Rect) -> [(Mode, Rect); 2] {
    let row = parts(area).info;
    let names_x = row.right().saturating_sub(width(Mode::Name));
    let text_x = names_x.saturating_sub(width(Mode::Text));
    [(Mode::Text, text_x), (Mode::Name, names_x)]
        .map(|(mode, x)| (mode, Rect::new(x, row.y, width(mode), 1).intersection(row)))
}

pub(crate) fn field(area: Rect) -> Rect {
    parts(area).info
}

pub(crate) fn mode_button(area: Rect, mode: Mode) -> Rect {
    switch(area).into_iter().find_map(|(m, rect)| (m == mode).then_some(rect)).unwrap_or_default()
}

pub(crate) fn clear(area: Rect) -> Rect {
    let text = mode_button(area, Mode::Text);
    Rect::new(text.x.saturating_sub(BACK_WIDTH), text.y, BACK_WIDTH, 1).intersection(field(area))
}

pub(super) fn hit_bar(area: Rect, view: &View, pos: Position) -> Option<Hit> {
    if let Some((mode, _)) = switch(area).into_iter().find(|(_, rect)| rect.contains(pos)) {
        return Some(Hit::Mode(mode));
    }
    if !view.bar.query.is_empty() && clear(area).contains(pos) {
        return Some(Hit::Clear);
    }
    field(area).contains(pos).then_some(Hit::Field)
}

fn segment_style(view: &View, mode: Mode, rect: Rect, hover: Option<Position>) -> Style {
    if view.bar.mode == mode {
        CURRENT
    } else if hovered(hover, rect) {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(view.soft)
    }
}

pub(super) fn draw_bar(buf: &mut Buffer, area: Rect, view: &View, hover: Option<Position>) -> Option<Position> {
    let row = field(area);
    if row.is_empty() {
        return None;
    }
    let bar = &view.bar;
    buf.set_style(row, Style::default().bg(surface_colour(view.light)));
    for (mode, rect) in switch(area) {
        let style = segment_style(view, mode, rect, hover);
        put(buf, (rect.x, rect.y), &format!(" {} ", label(mode)), style, rect.right());
    }
    let x = clear(area);
    let style =
        if hovered(hover, x) { Style::default().fg(Color::Red).add_modifier(Modifier::BOLD) } else { dim(view.muted) };
    if !bar.query.is_empty() {
        put(buf, (x.x + 1, x.y), "×", style, x.right());
    }
    let field = QueryField {
        glyph: view.glyphs().search,
        text: &bar.query,
        placeholder: if bar.mode == Mode::Name { NAME_PLACEHOLDER } else { TEXT_PLACEHOLDER },
        focused: bar.focused,
        muted: view.muted,
    };
    draw_query(buf, row, x.x, &field)
}

#[cfg(test)]
mod tests;
