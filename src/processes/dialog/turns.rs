use super::{Action, Dialog, Key, Line};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TurnRow {
    pub(crate) id: u64,
    pub(crate) text: String,
    pub(crate) why: Option<String>,
    pub(crate) place: String,
    pub(crate) command: String,
    pub(crate) memory: u64,
    pub(crate) waiting: bool,
    pub(crate) learned: bool,
}

impl TurnRow {
    pub(super) fn matches(&self, needle: &str) -> bool {
        needle.is_empty() || [&self.place, &self.command].iter().any(|text| text.to_lowercase().contains(needle))
    }
}

impl Dialog {
    pub(crate) fn turns_listed(&mut self, rows: Vec<TurnRow>) {
        self.turns = rows;
        self.refit();
    }

    pub(super) fn turn_lines(&self, needle: &str) -> impl Iterator<Item = Line> {
        let shown: Vec<Line> = self
            .turns
            .iter()
            .enumerate()
            .filter(|(_, turn)| turn.matches(needle))
            .map(|(at, _)| Line::Turn(at))
            .collect();
        shown.into_iter()
    }

    pub(super) fn turn_key(&self, at: usize) -> Option<Key> {
        self.turns.get(at).map(|turn| Key::Turn(turn.id))
    }

    pub(super) fn start_turn(&self, line: Option<Line>) -> Action {
        self.turn_at(line).filter(|turn| turn.waiting).map_or(Action::None, |turn| Action::StartTurn(turn.id))
    }

    pub(super) fn forget_turn(&self, line: Option<Line>) -> Action {
        self.turn_at(line).filter(|turn| turn.learned).map_or(Action::None, |turn| Action::ForgetTurn(turn.id))
    }

    fn turn_at(&self, line: Option<Line>) -> Option<&TurnRow> {
        match line {
            Some(Line::Turn(at)) => self.turns.get(at),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
