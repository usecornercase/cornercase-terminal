use std::collections::VecDeque;
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy)]
struct Question {
    link: u64,
    at: Instant,
}

#[derive(Debug, Default)]
pub(in crate::client) struct Asked {
    open: VecDeque<Question>,
    answers: bool,
}

impl Asked {
    pub(in crate::client) fn new(answers: bool) -> Self {
        Self { open: VecDeque::new(), answers }
    }

    pub(super) fn add(&mut self, times: u16, link: u64, at: Instant) {
        self.open.extend((0..times).map(|_| Question { link, at }));
    }

    pub(super) fn answered(&mut self, link: u64, now: Instant) -> bool {
        self.answers = true;
        let fresh = |at: Instant| now.saturating_duration_since(at) < LONGEST;
        self.open.retain(|question| question.link == link || fresh(question.at));
        self.open.pop_front().is_none_or(|question| question.link == link)
    }

    pub(in crate::client) fn answers(&self) -> bool {
        self.answers
    }
}

#[cfg(test)]
mod tests;
