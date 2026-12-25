use super::*;

const CURSOR: Position = Position::new(2, 1);

fn at_a_prompt() -> Stage {
    let mut stage = Stage::new(40, 6);
    stage.cursor = Some(CURSOR);
    stage.write(0, 1, "$ ", Style::default()).paint();
    stage
}

#[test]
fn nothing_new_sends_nothing() {
    let mut stage = at_a_prompt();

    assert_eq!(stage.paint(), "");
}

#[test]
fn a_typed_key_costs_its_own_cell() {
    let mut stage = at_a_prompt();
    stage.cursor = Some(Position::new(3, 1));

    assert_eq!(stage.write(2, 1, "l", Style::default()).paint(), "^[2;3Hl");
}

#[test]
fn a_cursor_that_only_moves_is_only_moved() {
    let mut stage = at_a_prompt();
    stage.cursor = Some(Position::new(0, 4));

    assert_eq!(stage.paint(), "^[5H");
}

#[test]
fn a_cursor_shows_and_hides_once() {
    let mut stage = at_a_prompt();

    stage.cursor = None;
    let hidden = stage.paint();
    let still = stage.paint();
    stage.cursor = Some(CURSOR);

    assert_eq!((hidden.as_str(), still.as_str(), stage.paint().as_str()), ("^[?25l", "", "^[?25h"));
}

#[test]
fn a_cursor_outside_the_screen_is_hidden() {
    let mut stage = at_a_prompt();
    stage.cursor = Some(Position::new(40, 1));

    assert_eq!(stage.paint(), "^[?25l");
}

#[test]
fn the_rest_of_a_row_is_erased_at_once() {
    let mut stage = Stage::new(40, 2);
    stage.write(0, 0, "a line of output that goes", style(Color::Red)).paint();

    assert_eq!(stage.write(0, 0, "a line                    ", Style::default()).paint(), "^[1;8H^[K");
}

#[test]
fn a_long_gap_in_a_row_is_erased_without_writing_spaces() {
    let mut stage = Stage::new(40, 2);
    stage.write(0, 0, "one two three four five six seven", Style::default()).paint();

    let shorter = stage.write(4, 0, "                        ", Style::default()).paint();

    assert_eq!(shorter, "^[1;5H^[23X");
}

#[test]
fn cells_that_look_the_same_are_not_sent() {
    let mut stage = Stage::new(40, 3);
    stage.write(0, 0, "text", Style::default()).paint();
    stage.buffer.set_style(Rect::new(0, 1, 40, 2), DIM.fg(Color::Red));

    assert_eq!(stage.paint(), "");
}

#[test]
fn close_words_share_one_move_and_one_colour() {
    let mut stage = Stage::new(40, 1);
    stage.write(0, 0, "x = 1 y = 1", Style::default()).paint();

    assert_eq!(stage.write(0, 0, "x = 2 y = 2", Style::default()).paint(), "^[1;5H2^[5C2");
}

#[test]
fn a_space_takes_the_colour_of_the_word_after_it() {
    let mut stage = Stage::new(40, 1);

    let painted = stage.write(0, 0, "a", style(Color::Red)).write(2, 0, "b", style(Color::Blue)).paint();

    assert_eq!(painted, "^[H^[2J^[31ma ^[34mb^[m^[?25l");
}

#[test]
fn a_coloured_background_is_written_with_spaces() {
    let mut stage = Stage::new(20, 1);
    stage.buffer.set_style(stage.buffer.area, Style::default().bg(Color::Blue));

    assert_eq!(stage.paint(), format!("^[H^[2J^[44m{}^[m^[?25l", " ".repeat(20)));
}

#[test]
fn wide_glyphs_are_followed_without_moving_the_cursor() {
    let mut stage = Stage::new(20, 1);

    assert_eq!(stage.write(0, 0, "日本語 ok", Style::default()).paint(), "^[H^[2J日本語 ok^[?25l");
}

#[test]
fn a_glyph_terminals_do_not_agree_on_is_followed_by_an_absolute_move() {
    let mut stage = Stage::new(20, 1);
    stage.write(0, 0, "abcdef", Style::default()).paint();

    let painted = stage.write(0, 0, "\u{26a0}\u{fe0f} ok", Style::default()).paint();

    assert_eq!(painted, "^[H  ^[G\u{26a0}\u{fe0f}^[3G ok");
}

#[test]
fn half_of_a_wide_glyph_is_never_left_behind() {
    let mut stage = Stage::new(20, 1);
    stage.write(0, 0, "日本", Style::default()).paint();
    stage.write(0, 0, "a日 ", Style::default()).paint();
    stage.write(0, 0, "日日", Style::default()).paint();
}

#[test]
fn a_wide_glyph_that_does_not_fit_leaves_a_blank() {
    let mut stage = Stage::new(4, 1);
    stage.buffer = Buffer::empty(Rect::new(0, 0, 8, 1));

    assert_eq!(stage.write(0, 0, "abc日", Style::default()).paint(), "^[H^[2Jabc^[?25l");
}

#[test]
fn a_smaller_window_gets_only_what_it_shows() {
    let mut stage = Stage::new(4, 2);
    stage.buffer = Buffer::empty(Rect::new(0, 0, 20, 5));

    stage.write(0, 0, "abcdefgh", Style::default()).write(0, 4, "below", Style::default());

    assert_eq!(stage.paint(), "^[H^[2Jabcd^[?25l");
}

#[test]
fn a_bigger_window_stays_blank_around_the_screen() {
    let mut stage = Stage::new(20, 5);
    stage.paint.forget_all();
    stage.host.terminal.feed(b"\x1b[5;15Hstale");
    stage.buffer = Buffer::empty(Rect::new(0, 0, 4, 2));

    stage.write(0, 0, "abcd", Style::default()).paint();
}

#[test]
fn a_forgotten_screen_is_repainted_over_whatever_is_there() {
    let mut stage = at_a_prompt();
    stage.host.terminal.feed(b"\x1b[44m\x1b[2J\x1b[mgarbage\x1b[3;3Hmore");

    stage.paint.forget_all();

    assert_ne!(stage.paint(), "");
}

#[test]
fn a_long_frame_hides_the_cursor_while_it_paints() {
    let mut stage = Stage::new(120, 20);
    stage.cursor = Some(CURSOR);
    stage.paint();
    for y in 0..20 {
        stage.write(0, y, &"x".repeat(100), Style::default());
    }

    let painted = stage.paint();

    assert!(painted.starts_with("^[?25l") && painted.ends_with("^[2;3H^[?25h"), "{painted}");
}

mod with_little_room {
    use super::*;

    fn full_of(stage: &mut Stage, text: &str) {
        for y in 0..stage.host.size.height {
            stage.write(0, y, &text.repeat(40), Style::default());
        }
    }

    fn rows_showing(stage: &mut Stage, text: &str) -> Vec<u16> {
        let screen = stage.host.screen();
        (0..stage.host.size.height).filter(|&y| screen.row(y)[0].symbol() == text).collect()
    }

    #[test]
    fn the_row_with_the_cursor_goes_first() {
        let mut stage = Stage::new(40, 6);
        stage.cursor = Some(Position::new(0, 4));
        full_of(&mut stage, "a");

        let painted = stage.paint_within(1);

        assert!(painted.cut);
        assert_eq!(rows_showing(&mut stage, "a"), [4]);
    }

    #[test]
    fn no_row_waits_for_ever_while_the_others_keep_changing() {
        let mut stage = Stage::new(40, 6);
        full_of(&mut stage, "a");
        stage.paint();
        for text in ["b", "c", "d"] {
            full_of(&mut stage, text);
            stage.paint_within(50);
        }

        assert_eq!(rows_showing(&mut stage, "a"), [0_u16; 0]);
    }

    #[test]
    fn no_row_waits_for_ever_while_the_one_with_the_cursor_takes_all_the_room() {
        let mut stage = Stage::new(40, 6);
        stage.cursor = Some(Position::new(0, 2));
        full_of(&mut stage, "a");
        for text in ["b", "c"].repeat(6) {
            stage.write(0, 2, &text.repeat(40), Style::default());
            stage.paint_within(1);
        }

        assert_eq!(rows_showing(&mut stage, "a"), [0, 1, 3, 4, 5]);
    }

    #[test]
    fn the_rest_follows_once_there_is_room() {
        let mut stage = Stage::new(40, 6);
        full_of(&mut stage, "a");
        while stage.paint_within(1).cut {}

        assert_eq!(stage.paint(), "");
    }
}

mod a_picture {
    use super::*;

    const PICTURE: Rect = Rect::new(4, 1, 8, 3);

    fn with_a_picture() -> Stage {
        let mut stage = Stage::new(20, 6);
        for y in 0..6 {
            stage.write(0, y, &"t".repeat(20), Style::default());
        }
        stage.paint();
        for position in PICTURE.positions() {
            stage.buffer[position].set_symbol("\u{10fffd}").set_diff_option(CellDiffOption::Skip);
        }
        stage
    }

    fn painted(stage: &mut Stage) -> Painted {
        stage.paint.load(&stage.buffer);
        stage.paint.paint(&Wish { cursor: None, columns: &[], watched: Some(PICTURE), room: usize::MAX, marks: None })
    }

    #[test]
    fn its_cells_are_never_written() {
        let mut stage = with_a_picture();

        let first = painted(&mut stage);
        stage.paint.forget(PICTURE);

        assert_eq!((first.bytes.len(), painted(&mut stage).bytes.len(), first.damaged), (0, 0, false));
    }

    #[test]
    fn text_over_it_damages_it() {
        let mut stage = with_a_picture();
        stage.paint.forget(PICTURE);
        stage.buffer[(6, 2)] = Cell::new("m");

        let over = painted(&mut stage);

        assert_eq!((readable(&over.bytes).as_str(), over.damaged), ("^[3;7Hm", true));
    }

    #[test]
    fn text_beside_it_does_not() {
        let mut stage = with_a_picture();
        stage.paint.forget(PICTURE);
        stage.write(0, 2, "row", Style::default()).write(12, 2, "end", Style::default());

        let beside = painted(&mut stage);

        assert_eq!((readable(&beside.bytes).as_str(), beside.damaged), ("^[3Hrow^[9Cend", false));
    }

    #[test]
    fn every_cell_is_written_again_once_it_goes() {
        let mut stage = with_a_picture();
        stage.paint.forget(PICTURE);
        stage.host.terminal.feed(b"\x1b[2;5Hpicture\x1b[3;5Hpicture\x1b[4;5Hpicture");
        for y in 0..6 {
            stage.buffer.set_string(0, y, "t".repeat(20), Style::default());
            (0..20).for_each(|x| {
                stage.buffer[(x, y)].set_diff_option(CellDiffOption::None);
            });
        }

        stage.paint();
    }
}
