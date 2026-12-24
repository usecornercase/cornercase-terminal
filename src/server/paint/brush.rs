use std::io::Write as _;
use std::ops::Range;

use ratatui::buffer::{Cell, CellDiffOption};
use ratatui::layout::Position;
use ratatui::style::Color;

use super::grid::{differs, is_blank, is_foreign, is_plain, is_tail, part};
use super::pen::Pen;
use crate::server::pace::ASK;

const CLEAR_SCREEN: &[u8] = b"\x1b[H\x1b[2J";
const REPRINTED: usize = 4;
const SPACES_TO_END: usize = 3;
const SPACES: usize = 9;

#[derive(Clone, Copy)]
struct Spot {
    x: usize,
    y: u16,
    sure: bool,
}

pub(super) struct Line<'a> {
    y: u16,
    next: &'a [Cell],
    shown: &'a mut [Cell],
    clear_from: usize,
}

impl<'a> Line<'a> {
    pub(super) fn new(y: u16, next: &'a [Cell], shown: &'a mut [Cell]) -> Self {
        let clear_from = next.len() - next.iter().rev().take_while(|cell| is_plain(cell)).count();
        Self { y, next, shown, clear_from }
    }

    fn differs(&self, x: usize) -> bool {
        differs(&self.next[x], &self.shown[x])
    }

    fn change(&self, from: usize) -> Option<usize> {
        let at = (from..self.next.len()).find(|&x| self.differs(x))?;
        (0..=at).rev().find(|&x| !is_tail(&self.next[x]))
    }

    fn width(&self, x: usize) -> usize {
        1 + self.next[x + 1..].iter().take_while(|cell| is_tail(cell)).count()
    }

    fn cleared(&self, x: usize) -> usize {
        let run = self.next[x..].iter().take_while(|cell| is_plain(cell)).count();
        (x..x + run).rev().find(|&at| self.differs(at)).map_or(0, |last| last + 1 - x)
    }

    fn stains(&self, x: usize, width: usize) -> bool {
        self.shown[x + 1..x + width].iter().any(|cell| !is_tail(cell) && !is_plain(cell))
    }

    fn pen_ahead(&self, x: usize) -> Option<Pen> {
        let ahead = (x + 1..self.next.len()).take_while(|&at| self.differs(at)).map(|at| &self.next[at]);
        let pen = ahead.into_iter().find(|cell| !is_blank(cell)).map(Pen::of)?;
        Some(pen).filter(|pen| pen.leaves_blank(self.next[x].bg))
    }

    fn settle(&mut self, at: Range<usize>) {
        part(self.shown, &at);
        self.shown[at.clone()].clone_from_slice(&self.next[at]);
    }
}

#[derive(Default)]
pub(super) struct Brush {
    out: Vec<u8>,
    pen: Pen,
    at: Option<Spot>,
}

pub(super) struct Scroll {
    pub(super) rows: Range<u16>,
    pub(super) columns: Option<Range<u16>>,
    pub(super) up: bool,
    pub(super) by: u16,
}

impl Brush {
    pub(super) fn len(&self) -> usize {
        self.out.len()
    }

    pub(super) fn done(mut self) -> (Vec<u8>, Option<Position>) {
        self.wear(Pen::default());
        let at = self.at.filter(|spot| spot.sure);
        (self.out, at.and_then(|spot| Some(Position::new(u16::try_from(spot.x).ok()?, spot.y))))
    }

    pub(super) fn clear_screen(&mut self) {
        self.out.extend_from_slice(CLEAR_SCREEN);
        self.at = Some(Spot { x: 0, y: 0, sure: true });
    }

    pub(super) fn ask(&mut self) {
        self.out.extend_from_slice(ASK);
    }

    pub(super) fn line(&mut self, mut line: Line<'_>) {
        let mut x = 0;
        while let Some(start) = line.change(x) {
            x = start + self.stretch(&mut line, start);
        }
    }

    pub(super) fn scroll(&mut self, scroll: &Scroll) {
        self.wear(Pen::default());
        let Scroll { rows, columns, up, by } = scroll;
        let (top, bottom, by) = (rows.start + 1, rows.end, usize::from(*by));
        if let Some(columns) = columns {
            let _ = write!(self.out, "\x1b[?69h\x1b[{top};{bottom}r\x1b[{};{}s", columns.start + 1, columns.end);
            csi(&mut self.out, by, if *up { b'S' } else { b'T' });
            self.out.extend_from_slice(b"\x1b[r\x1b[?69l");
        } else {
            let _ = write!(self.out, "\x1b[{top};{bottom}r");
            cup(&mut self.out, 0, rows.start);
            csi(&mut self.out, by, if *up { b'M' } else { b'L' });
            self.out.extend_from_slice(b"\x1b[r");
        }
        self.at = None;
    }

    fn stretch(&mut self, line: &mut Line<'_>, x: usize) -> usize {
        let blanks = line.cleared(x);
        if x >= line.clear_from && blanks > SPACES_TO_END {
            self.erase(line, x..line.next.len(), true)
        } else if blanks > SPACES {
            self.erase(line, x..x + blanks, false)
        } else {
            self.glyph(line, x)
        }
    }

    fn erase(&mut self, line: &mut Line<'_>, at: Range<usize>, to_end: bool) -> usize {
        self.go(line, at.start);
        if !self.pen.leaves_blank(Color::Reset) {
            self.wear(Pen::default());
        }
        if to_end {
            self.out.extend_from_slice(b"\x1b[K");
        } else {
            csi(&mut self.out, at.len(), b'X');
        }
        let erased = at.len();
        line.settle(at);
        erased
    }

    fn glyph(&mut self, line: &mut Line<'_>, x: usize) -> usize {
        let (cell, width) = (&line.next[x], line.width(x));
        self.go(line, x);
        self.take(line, x);
        let sure = is_steady(cell, width);
        if !sure && line.stains(x, width) {
            self.out.resize(self.out.len() + width, b' ');
            csi(&mut self.out, x + 1, b'G');
        }
        self.out.extend_from_slice(cell.symbol().as_bytes());
        self.at = Some(Spot { x: x + width, y: line.y, sure });
        line.settle(x..x + width);
        width
    }

    fn go(&mut self, line: &Line<'_>, x: usize) {
        match self.at {
            Some(spot) if spot.y == line.y && spot.sure && spot.x <= x => self.forward(&line.next[spot.x..x]),
            Some(spot) if spot.y == line.y => csi(&mut self.out, x + 1, b'G'),
            _ => cup(&mut self.out, x, line.y),
        }
        self.at = Some(Spot { x, y: line.y, sure: true });
    }

    fn forward(&mut self, gap: &[Cell]) {
        if gap.len() <= REPRINTED && gap.iter().all(|cell| self.draws(cell)) {
            for cell in gap {
                self.out.extend_from_slice(cell.symbol().as_bytes());
            }
        } else {
            csi(&mut self.out, gap.len(), b'C');
        }
    }

    fn draws(&self, cell: &Cell) -> bool {
        if is_blank(cell) {
            return self.pen.leaves_blank(cell.bg);
        }
        !is_foreign(cell) && cell.symbol().len() == 1 && Pen::of(cell) == self.pen
    }

    fn take(&mut self, line: &Line<'_>, x: usize) {
        let cell = &line.next[x];
        if !is_blank(cell) {
            self.wear(Pen::of(cell));
        } else if !self.pen.leaves_blank(cell.bg) {
            self.wear(line.pen_ahead(x).unwrap_or(Pen::blank(cell.bg)));
        }
    }

    fn wear(&mut self, pen: Pen) {
        self.pen.switch(pen, &mut self.out);
        self.pen = pen;
    }
}

fn csi(out: &mut Vec<u8>, n: usize, last: u8) {
    out.extend_from_slice(b"\x1b[");
    if n != 1 {
        let _ = write!(out, "{n}");
    }
    out.push(last);
}

pub(super) fn cup(out: &mut Vec<u8>, x: usize, y: u16) {
    let _ = match (x, y) {
        (0, 0) => write!(out, "\x1b[H"),
        (0, y) => write!(out, "\x1b[{}H", y + 1),
        (x, y) => write!(out, "\x1b[{};{}H", y + 1, x + 1),
    };
}

fn is_steady(cell: &Cell, width: usize) -> bool {
    if matches!(cell.diff_option, CellDiffOption::ForcedWidth(_)) {
        return true;
    }
    let mut chars = cell.symbol().chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => width == 1 || is_ideograph(c),
        _ => false,
    }
}

fn is_ideograph(c: char) -> bool {
    matches!(c,
        '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}'
        | '\u{ff00}'..='\u{ff60}'
        | '\u{ffe0}'..='\u{ffe6}'
        | '\u{20000}'..='\u{3fffd}')
}
