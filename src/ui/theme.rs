use libghostty_vt::style::RgbColor;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

use crate::agents::activity::{self, Status};
use crate::agents::usage::Severity;
use crate::host::theme::HostTheme;
use crate::pull_request::stack::{Block, StackMark};
use crate::pull_request::{Ci, Mark, Outcome, State};

pub(super) const BRAND_COLOR: Color = Color::Indexed(27);

const MERGED_COLOR: Color = Color::Indexed(99);

pub(super) const DARK_SURFACE: Color = Color::Indexed(236);

pub(super) const LIGHT_SURFACE: Color = Color::Indexed(254);

const DARK_SURFACE_RGB: RgbColor = RgbColor { r: 0x30, g: 0x30, b: 0x30 };

const LIGHT_SURFACE_RGB: RgbColor = RgbColor { r: 0xe4, g: 0xe4, b: 0xe4 };

pub(super) const DARK_HOVER: Color = Color::Indexed(235);

pub(super) const LIGHT_HOVER: Color = Color::Indexed(255);

const DARK_MUTED: Color = Color::Indexed(243);

const LIGHT_MUTED: Color = Color::Indexed(245);

const DARK_SOFT: Color = Color::Indexed(250);

const LIGHT_SOFT: Color = Color::Indexed(240);

pub(super) const DARK_LINE: Color = Color::Indexed(239);

const LIGHT_LINE: Color = Color::Indexed(250);

pub(super) const WAITING_COLOR: Color = Color::Indexed(208);

pub(super) fn severity_color(severity: Severity) -> Color {
    match severity {
        Severity::Normal => Color::Green,
        Severity::Warning => WAITING_COLOR,
        Severity::Critical => Color::Red,
    }
}

pub(super) fn line_colour(light: bool) -> Color {
    if light { LIGHT_LINE } else { DARK_LINE }
}

pub(crate) fn surface_colour(light: bool) -> Color {
    if light { LIGHT_SURFACE } else { DARK_SURFACE }
}

pub(super) fn hover_colour(light: bool) -> Color {
    if light { LIGHT_HOVER } else { DARK_HOVER }
}

pub(crate) fn muted(theme: &HostTheme) -> Color {
    if theme.muted_is_readable() {
        Color::DarkGray
    } else if theme.is_light() == Some(true) {
        LIGHT_MUTED
    } else {
        DARK_MUTED
    }
}

pub(crate) fn soft(theme: &HostTheme) -> Color {
    let light = theme.is_light() == Some(true);
    if theme.soft_is_readable(if light { LIGHT_SURFACE_RGB } else { DARK_SURFACE_RGB }) {
        Color::Gray
    } else if light {
        LIGHT_SOFT
    } else {
        DARK_SOFT
    }
}

pub(crate) const REOPEN_ICON: &str = "▶";

pub(super) fn reopen_mark(lit: bool) -> Span<'static> {
    let style = Style::default().fg(Color::Cyan);
    Span::styled(REOPEN_ICON, if lit { style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED) } else { style })
}

pub(super) fn status_icon(muted: Color, status: Status, frame: Option<u8>) -> Span<'static> {
    let (glyph, style) = match status {
        Status::Idle => ("○", Style::default().fg(muted)),
        Status::Working => {
            let glyph = frame.map_or(activity::MOON, |f| activity::SPINNER[usize::from(f) % activity::SPINNER.len()]);
            (glyph, Style::default().fg(Color::Yellow))
        }
        Status::Done => ("✓", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
        Status::Pending => ("●", Style::default().fg(BRAND_COLOR).add_modifier(Modifier::BOLD)),
        Status::Failed => ("!", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
        Status::Waiting => ("!", Style::default().fg(WAITING_COLOR).add_modifier(Modifier::BOLD)),
    };
    Span::styled(glyph, style)
}

pub(crate) const SLEEP_ICON: &str = "☾";

pub(super) fn agent_icon(muted: Color, status: Status, frame: Option<u8>, asleep: bool) -> Span<'static> {
    let icon = status_icon(muted, status, frame);
    if asleep { Span::styled(SLEEP_ICON, icon.style) } else { icon }
}

pub(crate) fn outcome_icon(muted: Color, outcome: Outcome) -> Span<'static> {
    let (glyph, colour) = match outcome {
        Outcome::Failed => ("✗", Color::Red),
        Outcome::Pending => ("•", Color::Yellow),
        Outcome::Passed => ("✓", Color::Green),
        Outcome::Skipped => ("-", muted),
    };
    Span::styled(glyph, Style::default().fg(colour))
}

pub(super) fn pull_tag(muted: Color, mark: Mark) -> Span<'static> {
    let number = format!("#{}", mark.number);
    let (text, style) = match (mark.state, mark.ci) {
        (State::Merged, _) => (number, Style::default().fg(MERGED_COLOR)),
        (State::Closed, _) => (number, Style::default().fg(muted).add_modifier(Modifier::CROSSED_OUT)),
        _ if mark.conflicts => (format!("{number}!"), Style::default().fg(WAITING_COLOR)),
        (_, None) => (number, Style::default().fg(muted)),
        (_, Some(ci)) => {
            let icon = ci_icon(muted, ci);
            (format!("{number}{}", icon.content), icon.style)
        }
    };
    Span::styled(text, style)
}

pub(crate) fn ci_icon(muted: Color, ci: Ci) -> Span<'static> {
    let outcome = match ci {
        Ci::Failing => Outcome::Failed,
        Ci::Pending => Outcome::Pending,
        Ci::Passing => Outcome::Passed,
    };
    outcome_icon(muted, outcome)
}

pub(crate) fn layer_style(muted: Color, state: State) -> Style {
    match state {
        State::Merged => Style::default().fg(MERGED_COLOR),
        State::Closed => Style::default().fg(muted).add_modifier(Modifier::CROSSED_OUT),
        State::Open | State::Draft => Style::default(),
    }
}

pub(crate) fn block_color(muted: Color, block: Block) -> Color {
    match block {
        Block::Checks => Color::Red,
        Block::Conflicts => WAITING_COLOR,
        Block::Review => muted,
    }
}

pub(super) fn stack_tag(muted: Color, stack: StackMark) -> Span<'static> {
    let colour = stack.blocked.map_or(muted, |block| block_color(muted, block));
    Span::styled(format!("{}/{}", stack.position, stack.size), Style::default().fg(colour))
}
