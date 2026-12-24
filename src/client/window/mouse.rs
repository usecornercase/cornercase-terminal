use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crossterm::event::{Event, MouseEventKind};

use crate::protocol::ClientMessage;

const EVERY: Duration = Duration::from_millis(20);

#[derive(Debug, Default)]
struct Mouse {
    held: Vec<ClientMessage>,
    last: Option<Instant>,
}

fn kind(message: &ClientMessage) -> Option<MouseEventKind> {
    match message {
        ClientMessage::Event(Event::Mouse(mouse)) => Some(mouse.kind),
        _ => None,
    }
}

fn is_move(message: &ClientMessage) -> bool {
    kind(message) == Some(MouseEventKind::Moved)
}

fn waits(message: &ClientMessage) -> bool {
    kind(message).is_some_and(|kind| !matches!(kind, MouseEventKind::Down(_) | MouseEventKind::Up(_)))
}

impl Mouse {
    fn take(&mut self, message: ClientMessage, now: Instant) -> Vec<ClientMessage> {
        if waits(&message) {
            self.held.pop_if(|last| is_move(last) && is_move(&message));
            self.held.push(message);
            return self.due(now);
        }
        let mut ready = Vec::new();
        if matches!(message, ClientMessage::Event(_)) {
            ready.append(&mut self.held);
        }
        ready.push(message);
        ready
    }

    fn due(&mut self, now: Instant) -> Vec<ClientMessage> {
        if self.wait(now).is_none_or(|wait| !wait.is_zero()) {
            return Vec::new();
        }
        self.last = Some(now);
        std::mem::take(&mut self.held)
    }

    fn wait(&self, now: Instant) -> Option<Duration> {
        let since = self.last.map_or(EVERY, |last| now.saturating_duration_since(last));
        (!self.held.is_empty()).then(|| EVERY.saturating_sub(since))
    }
}

pub(super) fn batched(
    from: &Receiver<ClientMessage>,
    mut send: impl FnMut(&[ClientMessage]) -> io::Result<()>,
) -> io::Result<()> {
    let mut mouse = Mouse::default();
    loop {
        let message = match mouse.wait(Instant::now()) {
            Some(wait) => from.recv_timeout(wait),
            None => from.recv().map_err(RecvTimeoutError::from),
        };
        let now = Instant::now();
        let ready = match message {
            Ok(message) => mouse.take(message, now),
            Err(RecvTimeoutError::Timeout) => mouse.due(now),
            Err(RecvTimeoutError::Disconnected) => return send(&mouse.held),
        };
        if !ready.is_empty() {
            send(&ready)?;
        }
    }
}

#[cfg(test)]
mod tests;
