use ratatui::buffer::{Cell, CellDiffOption};
use ratatui::style::{Color, Modifier, Style};

use super::*;
use crate::host::theme::HostTheme;
use crate::term::emulator::Emulator;

mod frames;
mod scrolling;
mod shuffled;

struct Host {
    terminal: Emulator,
    size: Size,
}

impl Host {
    fn new(size: Size) -> Self {
        let terminal = Emulator::new(size.height, size.width, 0, &HostTheme::default(), Box::new(|_| {}));
        Self { terminal: terminal.expect("a terminal"), size }
    }

    fn screen(&mut self) -> Grid {
        let mut buffer = Buffer::empty(Rect::from((Position::ORIGIN, self.size)));
        for (row, y) in self.terminal.snapshot().expect("a snapshot").rows.iter().zip(0..) {
            for (cell, x) in row.iter().zip(0..) {
                buffer[(x, y)].set_symbol(&cell.symbol).set_style(cell.style);
            }
        }
        let mut screen = Grid::new(self.size);
        screen.load(&buffer, true);
        screen
    }

    fn cursor(&mut self) -> Option<Position> {
        self.terminal.snapshot().expect("a snapshot").cursor
    }
}

struct Stage {
    host: Host,
    paint: Paint,
    buffer: Buffer,
    cursor: Option<Position>,
    columns: Vec<Rect>,
}

impl Stage {
    fn new(width: u16, height: u16) -> Self {
        let size = Size::new(width, height);
        Self {
            host: Host::new(size),
            paint: Paint::new(size, true),
            buffer: Buffer::empty(Rect::from((Position::ORIGIN, size))),
            cursor: None,
            columns: Vec::new(),
        }
    }

    fn write(&mut self, x: u16, y: u16, text: &str, style: impl Into<Style>) -> &mut Self {
        self.buffer.set_string(x, y, text, style);
        self
    }

    fn paint_within(&mut self, room: usize) -> Painted {
        self.paint.load(&self.buffer);
        let painted =
            self.paint.paint(&Wish { cursor: self.cursor, columns: &self.columns, watched: None, room, marks: None });
        self.host.terminal.feed(&painted.bytes);
        painted
    }

    fn paint(&mut self) -> String {
        let painted = self.paint_within(usize::MAX);
        assert!(!painted.cut);
        self.check();
        readable(&painted.bytes)
    }

    fn check(&mut self) {
        let shown = self.host.screen();
        for y in 0..self.host.size.height {
            let (next, shown) = (self.paint.next.row(y), shown.row(y));
            let off: Vec<_> = (0..next.len()).filter(|&x| differs(&next[x], &unforced(&shown[x], &next[x]))).collect();
            assert!(off.is_empty(), "row {y}, columns {off:?}\nwanted {next:?}\nshown  {shown:?}");
        }
        let wanted = self.cursor.filter(|cursor| self.paint.area().contains(*cursor));
        assert_eq!(self.host.cursor(), wanted, "the cursor");
    }
}

fn unforced(shown: &Cell, next: &Cell) -> Cell {
    let mut shown = shown.clone();
    if matches!(next.diff_option, CellDiffOption::ForcedWidth(_)) {
        shown.diff_option = next.diff_option;
    }
    shown
}

fn readable(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("text").replace('\x1b', "^")
}

fn style(fg: Color) -> Style {
    Style::default().fg(fg)
}

const DIM: Style = Style::new().add_modifier(Modifier::DIM);
