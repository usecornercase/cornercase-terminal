use ratatui::style::{Color, Modifier};
use rstest::rstest;

use super::{Pen, tone};

fn pen(fg: Color, bg: Color, modifier: Modifier) -> Pen {
    Pen { fg: tone(fg), bg: tone(bg), underline: Color::Reset, modifier }
}

fn switched(from: Pen, to: Pen) -> String {
    let mut out = Vec::new();
    from.switch(to, &mut out);
    String::from_utf8(out).expect("ascii").replace('\x1b', "^")
}

const NONE: Modifier = Modifier::empty();
const PLAIN: Pen = Pen { fg: Color::Reset, bg: Color::Reset, underline: Color::Reset, modifier: Modifier::empty() };

#[rstest]
#[case::nothing_for_the_same_pen(PLAIN, PLAIN, "")]
#[case::a_basic_colour(PLAIN, pen(Color::Cyan, Color::Reset, NONE), "^[36m")]
#[case::a_bright_colour(PLAIN, pen(Color::DarkGray, Color::LightRed, NONE), "^[90;101m")]
#[case::a_palette_colour(PLAIN, pen(Color::Indexed(238), Color::Reset, NONE), "^[38;5;238m")]
#[case::a_true_colour(PLAIN, pen(Color::Reset, Color::Rgb(1, 2, 3), NONE), "^[48;2;1;2;3m")]
#[case::back_to_the_default(pen(Color::Red, Color::Blue, Modifier::BOLD), PLAIN, "^[m")]
#[case::only_what_changes(
    pen(Color::Indexed(238), Color::Indexed(240), Modifier::ITALIC),
    pen(Color::Indexed(238), Color::Indexed(240), NONE),
    "^[23m"
)]
#[case::from_scratch_when_it_is_shorter(
    pen(Color::Indexed(238), Color::Indexed(240), Modifier::ITALIC.union(Modifier::UNDERLINED)),
    pen(Color::Red, Color::Reset, NONE),
    "^[0;31m"
)]
#[case::dim_stays_when_bold_goes(
    pen(Color::Reset, Color::Indexed(240), Modifier::BOLD.union(Modifier::DIM)),
    pen(Color::Reset, Color::Indexed(240), Modifier::DIM),
    "^[22;2m"
)]
fn a_change_of_pen_writes_the_shortest_sequence(#[case] from: Pen, #[case] to: Pen, #[case] expected: &str) {
    assert_eq!(switched(from, to), expected);
}

#[rstest]
#[case::written_with_the_attribute(PLAIN, "^[1;38;5;1m")]
#[case::written_before_it(pen(Color::Red, Color::Reset, NONE), "^[1;38;5;1m")]
fn a_bold_basic_colour_is_never_left_to_terminals_that_brighten_it(#[case] from: Pen, #[case] expected: &str) {
    assert_eq!(switched(from, pen(Color::Red, Color::Reset, Modifier::BOLD)), expected);
}

#[test]
fn an_underline_colour_has_no_short_form() {
    let to = Pen { underline: Color::Indexed(1), modifier: Modifier::UNDERLINED, ..PLAIN };

    assert_eq!(switched(PLAIN, to), "^[4;58;5;1m");
}
