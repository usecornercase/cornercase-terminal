use std::time::Instant;

use super::Server;
use crate::app::Surfaced;
use crate::protocol::ServerMessage;

pub(super) const SURFACES_QUEUED: usize = 2;

impl Server {
    fn with_room(&self) -> Vec<u64> {
        self.clients.iter().filter(|c| c.out.queued() < SURFACES_QUEUED).map(|c| c.id).collect()
    }

    fn surfaced(&mut self, id: u64, text: String, now: Instant) {
        let Some(client) = self.client_mut(id) else { return };
        let asks = client.pace.sent(text.len(), &[], now);
        client.send(if asks {
            ServerMessage::Paced { bytes: text.into_bytes(), asks: 1 }
        } else {
            ServerMessage::Response(text)
        });
    }

    pub(super) fn surfaces(&mut self) {
        if !self.app.streams_surfaces() {
            return;
        }
        let now = Instant::now();
        let waiting: Vec<u64> = self.clients.iter().filter(|c| c.pace.room(now) == 0).map(|c| c.id).collect();
        self.app.put_off_surfaces(&waiting, now);
        let ready = self.with_room();
        let mut ended = Vec::new();
        for (id, surfaced) in self.app.render_surfaces(&ready, now) {
            match surfaced {
                Surfaced::Frame(text) => self.surfaced(id, text, now),
                Surfaced::End => ended.push(id),
            }
        }
        for id in ended {
            self.send_to(id, ServerMessage::Detached);
            self.remove(id);
        }
    }
}

#[cfg(test)]
mod tests;
