use rstest::rstest;

use super::*;

const SIZE: Size = Size::new(64, 14);
const FRAMES: usize = 400;
const TEXTS: [&str; 12] = [
    "warning: unused variable `x`",
    "ok",
    "日本語のテキスト",
    "🚀 deploy done",
    "\u{2764}\u{fe0f} vs16 \u{26a0}\u{fe0f}",
    "e\u{301}te\u{301} combined",
    "│ box ├─┤ drawing ─────────",
    "                       ",
    "    indented    twice    ",
    "\u{f07b} icon",
    "a",
    "The quick brown fox jumps over the lazy dog, twice over the lazy dog",
];
const COLOURS: [Color; 7] =
    [Color::Reset, Color::Red, Color::Cyan, Color::DarkGray, Color::Indexed(238), Color::Rgb(12, 200, 7), Color::White];
const MODIFIERS: [Modifier; 8] = [
    Modifier::empty(),
    Modifier::empty(),
    Modifier::BOLD,
    Modifier::DIM,
    Modifier::ITALIC,
    Modifier::UNDERLINED,
    Modifier::REVERSED,
    Modifier::CROSSED_OUT,
];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("fits") % sides
    }

    fn cell(&mut self, below: u16) -> u16 {
        u16::try_from(self.roll(usize::from(below))).expect("fits")
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }

    fn rect(&mut self) -> Rect {
        let (x, y) = (self.cell(SIZE.width), self.cell(SIZE.height));
        Rect::new(x, y, 1 + self.cell(SIZE.width - x), 1 + self.cell(SIZE.height - y))
    }

    fn style(&mut self) -> Style {
        let (fg, bg) = (self.pick(&COLOURS), self.pick(&COLOURS));
        let bg = if self.roll(3) == 0 { bg } else { Color::Reset };
        Style::default().fg(fg).bg(bg).add_modifier(self.pick(&MODIFIERS))
    }
}

fn scroll(stage: &mut Stage, dice: &mut Dice) {
    let (column, by) = (dice.pick(&stage.columns), 1 + dice.cell(3));
    let before = stage.buffer.clone();
    let up = dice.roll(2) == 0;
    for position in column.positions() {
        let from = if up { position.y + by } else { position.y.wrapping_sub(by) };
        let inside = (column.top()..column.bottom()).contains(&from);
        stage.buffer[position] = if inside { before[(position.x, from)].clone() } else { Cell::EMPTY };
    }
}

fn shuffle(stage: &mut Stage, dice: &mut Dice) {
    let area = stage.buffer.area;
    match dice.roll(12) {
        0..=4 => {
            let (rect, style) = (dice.rect(), dice.style());
            stage.write(rect.x, rect.y, dice.pick(&TEXTS), style);
        }
        5..=7 => scroll(stage, dice),
        8 => {
            let (rect, style) = (dice.rect().intersection(area), dice.style());
            stage.buffer.set_style(rect, style);
        }
        9 => {
            let rect = dice.rect().intersection(area);
            rect.positions().for_each(|position| stage.buffer[position].reset());
        }
        10 => stage.buffer.set_style(area, DIM),
        _ => {
            let position = Position::new(dice.cell(SIZE.width), dice.cell(SIZE.height));
            stage.cursor = (dice.roll(4) != 0).then_some(position);
        }
    }
}

#[rstest]
#[case::one(1, true, false)]
#[case::two(2, true, true)]
#[case::three(3, false, false)]
#[case::four(4, false, true)]
fn any_run_of_frames_leaves_the_terminal_showing_the_last_one(
    #[case] seed: u64,
    #[case] margins: bool,
    #[case] graphemes: bool,
) {
    let mut dice = Dice(seed);
    let mut stage = Stage::new(SIZE.width, SIZE.height);
    stage.paint = Paint::new(SIZE, margins);
    stage.columns = vec![Rect::new(12, 0, 30, 14), Rect::new(43, 2, 21, 10), Rect::new(0, 4, 64, 6)];
    if graphemes {
        stage.host.terminal.feed(b"\x1b[?2027h");
    }
    for frame in 0..FRAMES {
        for _ in 0..=dice.roll(4) {
            shuffle(&mut stage, &mut dice);
        }
        if frame % 5 == 0 {
            stage.paint_within(dice.roll(400));
        } else {
            stage.paint();
        }
    }
}
