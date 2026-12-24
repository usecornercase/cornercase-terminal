use rstest::rstest;

use super::*;

const PANE: Rect = Rect::new(10, 1, 40, 8);

fn lines(stage: &mut Stage, pane: Rect, first: usize) {
    for y in pane.top()..pane.bottom() {
        let n = first + usize::from(y - pane.top());
        let line = format!("line {n:<4} of a log that says this much  ");
        stage.write(pane.x, y, &line, style(Color::Indexed(u8::try_from(n % 200).expect("small"))));
    }
}

fn a_pane(margins: bool) -> Stage {
    let mut stage = Stage::new(60, 10);
    stage.paint = Paint::new(stage.host.size, margins);
    stage.columns = vec![PANE];
    for y in 0..10 {
        stage.write(0, y, "side bar", Style::default()).write(52, y, "panel", Style::default());
    }
    lines(&mut stage, PANE, 0);
    stage.paint();
    stage
}

#[test]
fn a_pane_that_scrolls_moves_its_rows_and_paints_the_new_one() {
    let mut stage = a_pane(true);
    lines(&mut stage, PANE, 1);

    let painted = stage.paint();

    assert!(painted.starts_with("^[?69h^[2;9r^[11;50s^[S^[r^[?69l^[9;11H"), "{painted}");
    assert!(painted.contains("line 8") && !painted.contains("line 7"), "{painted}");
}

#[test]
fn a_pane_that_goes_back_moves_its_rows_down() {
    let mut stage = a_pane(true);
    lines(&mut stage, PANE, 5);
    stage.paint();
    lines(&mut stage, PANE, 2);

    let painted = stage.paint();

    assert!(painted.starts_with("^[?69h^[2;9r^[11;50s^[3T^[r^[?69l"), "{painted}");
}

#[test]
fn the_rows_that_stay_are_left_out_of_the_move() {
    let mut stage = a_pane(true);
    let prompt = Rect::new(PANE.x, PANE.bottom() - 2, PANE.width, 2);
    lines(&mut stage, prompt, 900);
    stage.paint();
    lines(&mut stage, Rect { height: PANE.height - 2, ..PANE }, 1);

    let painted = stage.paint();

    assert!(painted.starts_with("^[?69h^[2;7r^[11;50s^[S"), "{painted}");
}

#[test]
fn a_terminal_without_side_margins_gets_the_rows_written() {
    let mut stage = a_pane(false);
    lines(&mut stage, PANE, 1);

    let painted = stage.paint();

    assert!(!painted.contains("^[S") && !painted.contains("^[?69h"), "{painted}");
}

#[rstest]
#[case::forward(2, "^[2;7r^[2H^[2M^[r")]
#[case::back(0, "^[2;7r^[2H^[2L^[r")]
fn a_pane_as_wide_as_the_window_moves_by_deleting_and_inserting_lines(#[case] first: usize, #[case] moves: &str) {
    let mut stage = Stage::new(40, 8);
    stage.paint = Paint::new(stage.host.size, false);
    let pane = Rect::new(0, 1, 40, 6);
    stage.columns = vec![pane];
    lines(&mut stage, pane, 2 - first);
    stage.paint();
    lines(&mut stage, pane, first);

    let painted = stage.paint();

    assert!(painted.starts_with(moves), "{painted}");
}

#[test]
fn a_move_that_saves_nothing_is_not_made() {
    let mut stage = Stage::new(60, 10);
    stage.columns = vec![PANE];
    stage.write(PANE.x, 1, "a", Style::default()).write(PANE.x, 2, "b", Style::default()).paint();

    let painted = stage.write(PANE.x, 1, "b", Style::default()).write(PANE.x, 2, "c", Style::default()).paint();

    assert_eq!(painted, "^[2;11Hb^[3;11Hc");
}

#[test]
fn a_pane_the_window_cuts_to_one_column_is_painted() {
    let mut stage = Stage::new(20, 80);
    let sliver = Rect::new(19, 1, 1, 78);
    stage.columns = vec![sliver];
    for y in 0..80 {
        stage.write(0, y, &format!("beside it {y}"), Style::default());
    }
    lines(&mut stage, sliver, 0);
    stage.paint();
    lines(&mut stage, sliver, 1);

    let painted = stage.paint();

    assert!(!painted.contains("^[?69h"), "{painted}");
}

#[test]
fn a_picture_is_never_moved() {
    let mut stage = a_pane(true);
    for position in Rect::new(20, 3, 6, 2).positions() {
        stage.buffer[position].set_diff_option(CellDiffOption::Skip);
    }
    lines(&mut stage, PANE, 1);

    let painted = readable(&stage.paint_within(usize::MAX).bytes);

    assert!(!painted.contains("^[?69h"), "{painted}");
}

#[test]
fn a_wide_glyph_across_the_edge_is_never_cut() {
    let mut stage = a_pane(true);
    stage.write(PANE.right() - 1, 4, "日", Style::default()).paint();
    lines(&mut stage, PANE, 1);

    stage.paint();
}
