use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub(crate) const DRAFT_FOR: Duration = Duration::from_secs(60);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Typing {
    pub(crate) at: Option<Instant>,
    draft: Option<Draft>,
    files: Vec<u64>,
    followed: usize,
    shown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Draft {
    pid: Option<i32>,
}

impl Typing {
    pub(crate) fn key(&mut self, key: KeyEvent, pid: Option<i32>, now: Instant) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        self.at = Some(now);
        self.files.clear();
        let held = key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER);
        match key.code {
            KeyCode::Enter if !key.modifiers.intersects(KeyModifiers::SHIFT | KeyModifiers::ALT) => self.clear(),
            KeyCode::Esc => self.clear(),
            KeyCode::Char('c' | 'u') if key.modifiers.contains(KeyModifiers::CONTROL) => self.clear(),
            KeyCode::Char(_) if !held => self.draft = Some(Draft { pid }),
            _ => {}
        }
    }

    pub(crate) fn text(&mut self, text: &str, pid: Option<i32>, now: Instant) {
        self.at = Some(now);
        self.files.clear();
        if !text.is_empty() {
            self.draft = Some(Draft { pid });
        }
    }

    pub(crate) fn paste(&mut self, text: &str, pid: Option<i32>, now: Instant) {
        if text.ends_with(['\r', '\n']) {
            self.at = Some(now);
            self.clear();
        } else {
            self.text(text, pid, now);
        }
    }

    pub(crate) fn file(&mut self, id: u64, pid: Option<i32>, now: Instant) {
        let live = self.draft(pid, now);
        if !live {
            self.files.clear();
            self.followed = 0;
        }
        if !live || !self.files.is_empty() {
            self.files.push(id);
        }
        self.at = Some(now);
        self.draft = Some(Draft { pid });
        self.shown = false;
    }

    pub(crate) fn settle(&mut self, filled: Option<bool>, pid: Option<i32>, now: Instant) {
        self.shown |= filled == Some(true);
        let emptied = filled == Some(false) && (self.shown || self.files.is_empty());
        if emptied || !self.draft(pid, now) {
            self.clear();
        }
    }

    pub(crate) fn files(&self) -> &[u64] {
        &self.files
    }

    pub(crate) fn follow(&mut self) {
        self.followed = self.files.len();
    }

    pub(crate) fn followed(&self, id: u64) -> bool {
        self.files.iter().take(self.followed).any(|file| *file == id)
    }

    pub(crate) fn unfile(&mut self, id: u64) {
        self.files.retain(|file| *file != id);
        if self.files.is_empty() {
            self.clear();
        }
    }

    pub(crate) fn only_files(&self, ids: &[u64]) -> bool {
        !self.files.is_empty() && self.files.iter().all(|id| ids.contains(id))
    }

    pub(crate) fn draft(&self, pid: Option<i32>, now: Instant) -> bool {
        self.draft == Some(Draft { pid }) && self.at.is_some_and(|at| now.saturating_duration_since(at) < DRAFT_FOR)
    }

    pub(crate) fn drafting(&self) -> bool {
        self.draft.is_some()
    }

    pub(crate) fn recent(&self, now: Instant, within: Duration) -> bool {
        self.at.is_some_and(|at| now.saturating_duration_since(at) < within)
    }

    pub(crate) fn clear(&mut self) {
        self.draft = None;
        self.files.clear();
        self.followed = 0;
    }
}

#[cfg(test)]
mod tests;
