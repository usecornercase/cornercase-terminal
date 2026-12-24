use std::ops::Range;

use crossterm::style::Colored;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect, Size};

mod brush;
mod grid;
mod pen;
mod scroll;

use super::pace::Marks;
use brush::{Brush, Line, Scroll, cup};
use grid::{Grid, differs};

const HIDE: &[u8] = b"\x1b[?25l";
const SHOW: &[u8] = b"\x1b[?25h";
const LONG: usize = 1200;
const BETWEEN_MARGINS: u16 = 2;

#[derive(Debug, Clone, Copy, Default)]
struct Cursor {
    at: Option<Position>,
    visible: Option<bool>,
}

pub(super) struct Paint {
    size: Size,
    shown: Grid,
    next: Grid,
    cursor: Cursor,
    resume: u16,
    yields: bool,
    margins: bool,
    clears: bool,
}

pub(super) struct Wish<'a> {
    pub(super) cursor: Option<Position>,
    pub(super) columns: &'a [Rect],
    pub(super) watched: Option<Rect>,
    pub(super) room: usize,
    pub(super) marks: Option<Marks>,
}

#[derive(Debug, Default)]
pub(super) struct Painted {
    pub(super) bytes: Vec<u8>,
    pub(super) asked: Vec<usize>,
    pub(super) damaged: bool,
    pub(super) cut: bool,
}

impl Paint {
    pub(super) fn new(size: Size, margins: bool) -> Self {
        let (shown, next) = (Grid::new(size), Grid::new(size));
        Self { size, shown, next, cursor: Cursor::default(), resume: 0, yields: false, margins, clears: true }
    }

    pub(super) fn load(&mut self, buffer: &Buffer) {
        self.next.load(buffer, !Colored::ansi_color_disabled_memoized());
    }

    pub(super) fn forget_all(&mut self) {
        self.shown.forget_all();
        self.cursor = Cursor::default();
    }

    pub(super) fn forget(&mut self, rect: Rect) {
        self.shown.forget(rect.intersection(self.area()));
    }

    pub(super) fn paint(&mut self, wish: &Wish<'_>) -> Painted {
        let mut brush = Brush::default();
        if std::mem::take(&mut self.clears) {
            brush.clear_screen();
        }
        for column in wish.columns {
            self.scroll(&mut brush, column.intersection(self.area()));
        }
        let (mut painted, mut others) = (Painted::default(), false);
        let before = brush.len();
        for y in self.order(wish.cursor) {
            if !self.differs(y, 0..self.size.width) {
                continue;
            }
            if brush.len() - before >= wish.room {
                painted.cut = true;
                self.resume = y;
                break;
            }
            let watched = wish.watched.filter(|rect| (rect.top()..rect.bottom()).contains(&y));
            painted.damaged |= watched.is_some_and(|rect| self.differs(y, rect.left()..rect.right()));
            brush.line(Line::new(y, self.next.row(y), self.shown.row_mut(y)));
            others |= wish.cursor.is_none_or(|cursor| cursor.y != y);
            if wish.marks.is_some_and(|marks| brush.len() >= marks.next(painted.asked.last())) {
                brush.ask();
                painted.asked.push(brush.len());
            }
        }
        if !painted.cut {
            self.resume = 0;
        }
        self.yields = painted.cut && !others;
        painted.bytes = self.finish(brush, wish.cursor);
        painted
    }

    fn area(&self) -> Rect {
        Rect::from((Position::ORIGIN, self.size))
    }

    fn order(&self, cursor: Option<Position>) -> impl Iterator<Item = u16> + use<> {
        let height = self.size.height;
        let first = cursor.map(|cursor| cursor.y).filter(|&y| y < height && !self.yields);
        first.into_iter().chain(self.resume..height).chain(0..self.resume.min(height))
    }

    fn differs(&self, y: u16, columns: Range<u16>) -> bool {
        let columns = usize::from(columns.start)..usize::from(columns.end.min(self.size.width));
        let (next, shown) = (self.next.row(y), self.shown.row(y));
        columns.into_iter().any(|x| differs(&next[x], &shown[x]))
    }

    fn scroll(&mut self, brush: &mut Brush, column: Rect) {
        let whole = column.width == self.size.width;
        let fits = whole || (self.margins && column.width >= BETWEEN_MARGINS);
        if column.is_empty() || !fits {
            return;
        }
        if let Some(scroll) = scroll::find(&self.shown, &self.next, column, whole) {
            brush.scroll(&scroll);
            self.shift(&scroll, column);
        }
    }

    fn shift(&mut self, scroll: &Scroll, column: Rect) {
        let columns = usize::from(column.left())..usize::from(column.right());
        let Scroll { rows, up, by, .. } = scroll;
        if *up {
            for y in rows.start..rows.end - by {
                self.shown.copy_row(y + by, y, &columns);
            }
            self.shown.clear(rows.end - by..rows.end, &columns);
        } else {
            for y in (rows.start + by..rows.end).rev() {
                self.shown.copy_row(y - by, y, &columns);
            }
            self.shown.clear(rows.start..rows.start + by, &columns);
        }
    }

    fn finish(&mut self, brush: Brush, wanted: Option<Position>) -> Vec<u8> {
        let (mut bytes, at) = brush.done();
        if !bytes.is_empty() {
            self.cursor.at = at;
        }
        if bytes.len() > LONG && self.cursor.visible != Some(false) {
            bytes.splice(0..0, HIDE.iter().copied());
            self.cursor.visible = Some(false);
        }
        let area = self.area();
        if let Some(position) = wanted.filter(|position| area.contains(*position)) {
            if self.cursor.at != Some(position) {
                cup(&mut bytes, usize::from(position.x), position.y);
                self.cursor.at = Some(position);
            }
            self.turn(true, &mut bytes);
        } else {
            self.turn(false, &mut bytes);
        }
        bytes
    }

    fn turn(&mut self, visible: bool, bytes: &mut Vec<u8>) {
        if self.cursor.visible != Some(visible) {
            bytes.extend_from_slice(if visible { SHOW } else { HIDE });
            self.cursor.visible = Some(visible);
        }
    }
}

#[cfg(test)]
mod tests;
