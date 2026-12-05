use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use rstest::rstest;

use super::super::tests::{AREA, names, render, texts, tree};
use super::*;
use crate::ui::changes::MIN_WIDTH;
use crate::ui::files::{draw, hit};

fn drawn(view: &View, area: Rect, hover: Option<Position>) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).expect("terminal");
    terminal.draw(|f| draw(f, area, view, hover)).expect("draw").buffer.clone()
}

fn narrowest() -> Rect {
    Rect { width: MIN_WIDTH - 1, ..AREA }
}

fn other(mode: Mode) -> Mode {
    if mode == Mode::Text { Mode::Name } else { Mode::Text }
}

fn row_of(buffer: &Buffer, area: Rect) -> String {
    let y = field(area).y;
    (0..area.width).map(|x| buffer[(x, y)].symbol()).collect::<String>().trim_end().to_string()
}

mod draws_the_switch {
    use super::*;

    fn at_minimum(view: &View) -> String {
        row_of(&drawn(view, narrowest(), None), narrowest())
    }

    #[test]
    fn with_an_empty_bar_in_names_mode() {
        insta::assert_snapshot!(render(&View {
            bar: crate::ui::files::Bar { mode: Mode::Name, ..tree().bar },
            ..tree()
        }));
    }

    #[test]
    fn at_the_minimum_width_with_a_query_in_names_mode() {
        insta::assert_snapshot!(at_minimum(&names()));
    }
}

#[rstest]
#[case::text(Mode::Text)]
#[case::names(Mode::Name)]
fn lights_the_mode_in_use_only(#[case] mode: Mode) {
    let view = if mode == Mode::Text { texts() } else { names() };
    let buffer = drawn(&view, AREA, None);
    let cyan = |rect: Rect| (rect.x..rect.right()).all(|x| buffer[(x, rect.y)].bg == Color::Cyan);
    let plain = |rect: Rect| (rect.x..rect.right()).all(|x| buffer[(x, rect.y)].bg != Color::Cyan);
    let unlit = mode_button(AREA, other(mode));
    let soft = (unlit.x + 1..unlit.right() - 1).all(|x| buffer[(x, unlit.y)].fg == view.soft);
    assert_eq!((cyan(mode_button(AREA, mode)), plain(unlit), soft), (true, true, true));
}

#[rstest]
#[case::text(Mode::Text)]
#[case::names(Mode::Name)]
fn the_other_mode_turns_cyan_under_the_pointer(#[case] mode: Mode) {
    let view = if mode == Mode::Text { texts() } else { names() };
    let unlit = mode_button(AREA, other(mode));
    let buffer = drawn(&view, AREA, Some(unlit.as_position()));
    let cell = &buffer[(unlit.x + 1, unlit.y)];
    assert_eq!((cell.fg, cell.bg == Color::Cyan), (Color::Cyan, false));
}

#[test]
fn hits_each_segment_with_its_mode() {
    let view = texts();
    for mode in [Mode::Text, Mode::Name] {
        let rect = mode_button(AREA, mode);
        for x in rect.x..rect.right() {
            assert_eq!(hit(AREA, &view, Position::new(x, rect.y)), Some(Hit::Mode(mode)));
        }
    }
    let left = Position::new(mode_button(AREA, Mode::Text).x - 1, field(AREA).y);
    assert_eq!(hit(AREA, &view, left), Some(Hit::Clear));
    assert_eq!(hit(AREA, &tree(), left), Some(Hit::Field));
    assert!(clear(AREA).right() <= mode_button(AREA, Mode::Text).x);
}

#[test]
fn at_the_narrowest_panel_both_labels_are_whole_and_the_placeholder_is_cut() {
    let area = narrowest();
    let row = row_of(&drawn(&tree(), area, None), area);
    assert!(row.starts_with("  ⌕ text in the …") && row.ends_with(" text  names"), "{row}");
}
