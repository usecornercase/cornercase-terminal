use std::io::Write as _;

use ratatui::buffer::Cell;
use ratatui::style::{Color, Modifier};

pub(super) const ON_BLANK: Modifier = Modifier::REVERSED
    .union(Modifier::UNDERLINED)
    .union(Modifier::CROSSED_OUT)
    .union(Modifier::SLOW_BLINK)
    .union(Modifier::RAPID_BLINK);

const FRONT: u8 = 30;
const BACK: u8 = 40;
const UNDER: u8 = 50;

const GROUPS: [(u8, &[(Modifier, u8)]); 7] = [
    (22, &[(Modifier::BOLD, 1), (Modifier::DIM, 2)]),
    (23, &[(Modifier::ITALIC, 3)]),
    (24, &[(Modifier::UNDERLINED, 4)]),
    (25, &[(Modifier::SLOW_BLINK, 5), (Modifier::RAPID_BLINK, 6)]),
    (27, &[(Modifier::REVERSED, 7)]),
    (28, &[(Modifier::HIDDEN, 8)]),
    (29, &[(Modifier::CROSSED_OUT, 9)]),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Pen {
    fg: Color,
    bg: Color,
    underline: Color,
    modifier: Modifier,
}

impl Pen {
    pub(super) fn of(cell: &Cell) -> Self {
        Self { fg: cell.fg, bg: cell.bg, underline: cell.underline_color, modifier: cell.modifier }
    }

    pub(super) fn blank(bg: Color) -> Self {
        Self { bg, ..Self::default() }
    }

    pub(super) fn leaves_blank(self, bg: Color) -> bool {
        self.bg == bg && !self.modifier.intersects(ON_BLANK)
    }

    pub(super) fn switch(self, to: Self, out: &mut Vec<u8>) {
        if self == to {
            return;
        }
        let change = self.codes(to);
        let afresh = Self::default().codes(to);
        out.extend_from_slice(b"\x1b[");
        if afresh.is_empty() {
            out.push(b'm');
            return;
        }
        if afresh.len() + 2 < change.len() {
            out.extend_from_slice(b"0;");
            out.extend_from_slice(&afresh);
        } else {
            out.extend_from_slice(&change);
        }
        out.push(b'm');
    }

    fn codes(self, to: Self) -> Vec<u8> {
        let mut codes = Vec::new();
        for (off, members) in GROUPS {
            self.modify(to, (off, members), &mut codes);
        }
        let bold = to.modifier.contains(Modifier::BOLD);
        let turns_bold = bold && !self.modifier.contains(Modifier::BOLD) && matches!(to.fg, Color::Indexed(0..=7));
        if self.fg != to.fg || turns_bold {
            colour(&mut codes, FRONT, to.fg, bold);
        }
        if self.bg != to.bg {
            colour(&mut codes, BACK, to.bg, false);
        }
        if self.underline != to.underline {
            colour(&mut codes, UNDER, to.underline, false);
        }
        codes
    }

    fn modify(self, to: Self, (off, members): (u8, &[(Modifier, u8)]), codes: &mut Vec<u8>) {
        let gone = members.iter().any(|(m, _)| self.modifier.contains(*m) && !to.modifier.contains(*m));
        if gone {
            code(codes, off);
        }
        for (modifier, on) in members {
            if to.modifier.contains(*modifier) && (gone || !self.modifier.contains(*modifier)) {
                code(codes, *on);
            }
        }
    }
}

fn code(codes: &mut Vec<u8>, n: u8) {
    if !codes.is_empty() {
        codes.push(b';');
    }
    let _ = write!(codes, "{n}");
}

fn short(place: u8, n: u8, bold: bool) -> Option<u8> {
    match (place, n) {
        (UNDER, _) => None,
        (_, 0..=7) => (!bold).then_some(place + n),
        (_, 8..=15) => Some(place + 52 + n),
        _ => None,
    }
}

fn colour(codes: &mut Vec<u8>, place: u8, colour: Color, bold: bool) {
    match colour {
        Color::Indexed(n) => {
            if let Some(short) = short(place, n, bold) {
                return code(codes, short);
            }
            code(codes, place + 8);
            let _ = write!(codes, ";5;{n}");
        }
        Color::Rgb(r, g, b) => {
            code(codes, place + 8);
            let _ = write!(codes, ";2;{r};{g};{b}");
        }
        _ => code(codes, place + 9),
    }
}

pub(super) fn tone(colour: Color) -> Color {
    Color::Indexed(match colour {
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        Color::Reset | Color::Rgb(..) | Color::Indexed(_) => return colour,
    })
}

#[cfg(test)]
mod tests;
