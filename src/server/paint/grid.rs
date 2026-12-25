use std::ops::Range;

use ratatui::buffer::{Buffer, Cell, CellDiffOption, CellWidth as _};
use ratatui::layout::{Rect, Size};
use ratatui::style::{Color, Modifier};

use super::pen::{ON_BLANK, tone};

pub(super) const BLANK: Cell = Cell::EMPTY;
const TAIL: Cell = Cell::new("");
const UNKNOWN: Cell = {
    let mut cell = Cell::EMPTY;
    cell.diff_option = CellDiffOption::Skip;
    cell
};

pub(super) fn is_foreign(cell: &Cell) -> bool {
    cell.diff_option == CellDiffOption::Skip
}

pub(super) fn is_tail(cell: &Cell) -> bool {
    cell.symbol().is_empty()
}

pub(super) fn is_blank(cell: &Cell) -> bool {
    cell.symbol() == " " && !cell.modifier.intersects(ON_BLANK) && !is_foreign(cell)
}

pub(super) fn is_plain(cell: &Cell) -> bool {
    is_blank(cell) && cell.bg == Color::Reset
}

pub(super) fn differs(next: &Cell, shown: &Cell) -> bool {
    !is_foreign(next) && next != shown
}

pub(super) fn part(row: &mut [Cell], range: &Range<usize>) {
    if row.get(range.start).is_some_and(is_tail) {
        let head = (0..range.start).rev().find(|&x| !is_tail(&row[x])).unwrap_or(0);
        row[head..range.start].fill(UNKNOWN);
    }
    let left = row[range.end..].iter().take_while(|cell| is_tail(cell)).count();
    row[range.end..range.end + left].fill(UNKNOWN);
}

pub(super) struct Grid {
    width: usize,
    cells: Vec<Cell>,
}

impl Grid {
    pub(super) fn new(size: Size) -> Self {
        let width = usize::from(size.width);
        Self { width, cells: vec![BLANK; width * usize::from(size.height)] }
    }

    fn at(&self, y: u16) -> Range<usize> {
        let start = usize::from(y) * self.width;
        start..start + self.width
    }

    pub(super) fn row(&self, y: u16) -> &[Cell] {
        &self.cells[self.at(y)]
    }

    pub(super) fn row_mut(&mut self, y: u16) -> &mut [Cell] {
        let at = self.at(y);
        &mut self.cells[at]
    }

    pub(super) fn load(&mut self, buffer: &Buffer, colours: bool) {
        if self.width == 0 {
            return;
        }
        for (row, y) in self.cells.chunks_mut(self.width).zip(0..) {
            let mut x = 0;
            while x < row.len() {
                let cell = u16::try_from(x).ok().and_then(|x| buffer.cell((x, y)));
                x += place(&mut row[x..], cell.unwrap_or(&BLANK), colours);
            }
        }
    }

    pub(super) fn forget_all(&mut self) {
        self.cells.fill(UNKNOWN);
    }

    pub(super) fn forget(&mut self, rect: Rect) {
        let columns = usize::from(rect.left())..usize::from(rect.right());
        for y in rect.top()..rect.bottom() {
            let row = self.row_mut(y);
            part(row, &columns);
            row[columns.clone()].fill(UNKNOWN);
        }
    }

    pub(super) fn clear(&mut self, rows: Range<u16>, columns: &Range<usize>) {
        for y in rows {
            self.row_mut(y)[columns.clone()].fill(BLANK);
        }
    }

    pub(super) fn copy_row(&mut self, from: u16, to: u16, columns: &Range<usize>) {
        let (from, to) = (self.at(from).start, self.at(to).start);
        for x in columns.clone() {
            self.cells[to + x] = self.cells[from + x].clone();
        }
    }
}

fn stays(was: &Cell, cell: &Cell) -> bool {
    cell.symbol().len() == 1 && cell.diff_option == CellDiffOption::None && was == cell
}

fn place(row: &mut [Cell], cell: &Cell, colours: bool) -> usize {
    if stays(&row[0], cell) {
        return 1;
    }
    if is_foreign(cell) {
        row[0] = UNKNOWN;
        return 1;
    }
    let width = usize::from(cell.cell_width());
    if width == 0 || width > row.len() {
        row[0] = settled(cell, " ", colours);
        return 1;
    }
    row[0] = settled(cell, cell.symbol(), colours);
    row[1..width].fill(TAIL);
    width
}

fn settled(cell: &Cell, symbol: &str, colours: bool) -> Cell {
    let tone = |colour| if colours { tone(colour) } else { Color::Reset };
    let mut settled = BLANK;
    settled.bg = tone(cell.bg);
    if symbol == " " && !cell.modifier.intersects(ON_BLANK) {
        return settled;
    }
    if symbol != " " {
        settled.set_symbol(symbol);
    }
    settled.fg = tone(cell.fg);
    settled.modifier = cell.modifier;
    if cell.modifier.contains(Modifier::UNDERLINED) {
        settled.underline_color = tone(cell.underline_color);
    }
    if matches!(cell.diff_option, CellDiffOption::ForcedWidth(_)) {
        settled.diff_option = cell.diff_option;
    }
    settled
}
