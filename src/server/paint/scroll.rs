use std::cmp::Reverse;
use std::collections::HashMap;
use std::iter;
use std::ops::Range;

use ratatui::buffer::Cell;
use ratatui::layout::Rect;

use super::brush::Scroll;
use super::grid::{BLANK, Grid, is_blank, is_foreign, is_tail};

const LEAST_CHANGED: usize = 2;
const WITH_COLUMNS: i64 = 48;
const WHOLE_ROWS: i64 = 24;
const ERASED: usize = 6;
const SEED: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;

type Step = (bool, usize);

struct Rows<'a> {
    shown: Vec<&'a [Cell]>,
    next: Vec<&'a [Cell]>,
}

pub(super) fn find(shown: &Grid, next: &Grid, column: Rect, whole: bool) -> Option<Scroll> {
    let columns = usize::from(column.left())..usize::from(column.right());
    let lines = column.top()..column.bottom();
    let rows = Rows {
        shown: lines.clone().map(|y| &shown.row(y)[columns.clone()]).collect(),
        next: lines.clone().map(|y| &next.row(y)[columns.clone()]).collect(),
    };
    let changed = rows.changed();
    if changed.len() < LEAST_CHANGED {
        return None;
    }
    if lines.into_iter().any(|y| is_cut(shown.row(y), &columns) || is_cut(next.row(y), &columns)) {
        return None;
    }
    let (up, by) = rows.step(&changed)?;
    let (region, gain) = rows.region((up, by))?;
    if gain <= if whole { WHOLE_ROWS } else { WITH_COLUMNS } {
        return None;
    }
    let row = |y: usize| u16::try_from(y).ok().map(|y| column.top() + y);
    Some(Scroll {
        rows: row(region.start)?..row(region.end)?,
        columns: (!whole).then(|| column.left()..column.right()),
        up,
        by: u16::try_from(by).ok()?,
    })
}

impl Rows<'_> {
    fn changed(&self) -> Vec<usize> {
        (0..self.next.len()).filter(|&y| self.shown[y] != self.next[y]).collect()
    }

    fn step(&self, changed: &[usize]) -> Option<Step> {
        let before: Vec<Option<u64>> = self.shown.iter().map(|row| print(row)).collect();
        let mut votes: HashMap<Step, usize> = HashMap::new();
        for &y in changed {
            let Some(after) = print(self.next[y]) else { continue };
            for from in (0..before.len()).filter(|&from| from != y && before[from] == Some(after)) {
                *votes.entry((from > y, from.abs_diff(y))).or_default() += 1;
            }
        }
        votes.into_iter().max_by_key(|&((up, by), count)| (count, Reverse(by), up)).map(|(step, _)| step)
    }

    fn region(&self, (up, by): Step) -> Option<(Range<usize>, i64)> {
        let rows = self.next.len();
        let moved = if up { 0..rows - by } else { by..rows };
        let source = |y: usize| self.shown[if up { y + by } else { y - by }];
        let gain = |y: usize| cost(self.shown[y], self.next[y]) - cost(source(y), self.next[y]);
        let (run, gained) = best_run(moved, gain)?;
        let freed = if up { run.end..run.end + by } else { run.start - by..run.start };
        let lost: i64 =
            freed.clone().map(|y| cost(iter::repeat(&BLANK), self.next[y]) - cost(self.shown[y], self.next[y])).sum();
        Some((run.start.min(freed.start)..run.end.max(freed.end), gained - lost))
    }
}

fn best_run(rows: Range<usize>, gain: impl Fn(usize) -> i64) -> Option<(Range<usize>, i64)> {
    let mut best: Option<(Range<usize>, i64)> = None;
    let (mut start, mut sum) = (rows.start, 0);
    for y in rows {
        if sum <= 0 {
            (start, sum) = (y, 0);
        }
        sum += gain(y);
        if best.as_ref().is_none_or(|(_, most)| sum > *most) {
            best = Some((start..y + 1, sum));
        }
    }
    best
}

fn cost<'a>(from: impl IntoIterator<Item = &'a Cell>, to: &[Cell]) -> i64 {
    let (mut ink, mut erased) = (0, 0);
    for (_, cell) in from.into_iter().zip(to).filter(|(was, cell)| was != cell) {
        if is_blank(cell) {
            erased += 1;
        } else {
            ink += cell.symbol().len();
        }
    }
    i64::try_from(ink + erased.min(ERASED)).unwrap_or(i64::MAX)
}

fn print(row: &[Cell]) -> Option<u64> {
    let bytes = row.iter().flat_map(|cell| cell.symbol().bytes());
    let inked = !row.iter().all(is_blank);
    inked.then(|| bytes.fold(SEED, |print, byte| (print ^ u64::from(byte)).wrapping_mul(PRIME)))
}

fn is_cut(row: &[Cell], columns: &Range<usize>) -> bool {
    row[columns.clone()].iter().any(is_foreign)
        || row.get(columns.start).is_some_and(is_tail)
        || row.get(columns.end).is_some_and(is_tail)
}
