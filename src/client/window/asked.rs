use std::collections::VecDeque;

#[derive(Debug, Default)]
pub(in crate::client) struct Asked {
    by: VecDeque<u64>,
    answers: bool,
}

impl Asked {
    pub(in crate::client) fn new(answers: bool) -> Self {
        Self { by: VecDeque::new(), answers }
    }

    pub(super) fn add(&mut self, times: u16, link: u64) {
        self.by.extend((0..times).map(|_| link));
    }

    pub(super) fn answered(&mut self, link: u64) -> bool {
        self.answers = true;
        self.by.pop_front().is_none_or(|by| by == link)
    }

    pub(in crate::client) fn answers(&self) -> bool {
        self.answers
    }
}

#[cfg(test)]
mod tests;
