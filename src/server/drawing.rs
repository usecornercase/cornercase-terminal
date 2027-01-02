use std::time::{Duration, Instant};

use ratatui::layout::{Rect, Size};
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::backend::Canvas;
use super::pace::Pace;
use super::paint::{Paint, Painted, Wish};
use super::{Client, FACE, FRAME, Server, TICK};
use crate::app::App;
use crate::protocol::{ASK, ServerMessage};

pub(super) struct Screen {
    terminal: Terminal<Canvas>,
    paint: Paint,
}

#[derive(Default)]
pub(super) struct Unsent {
    bytes: Vec<u8>,
    asked: Vec<usize>,
}

impl Unsent {
    fn add(&mut self, painted: Painted) {
        let start = self.bytes.len();
        self.asked.extend(painted.asked.iter().map(|at| start + at));
        self.bytes.extend(painted.bytes);
    }

    fn message(self, pace: &mut Pace, now: Instant) -> ServerMessage {
        let Self { mut bytes, asked } = self;
        let last = pace.sent(bytes.len(), &asked, now);
        if last {
            bytes.extend_from_slice(ASK);
        }
        match u16::try_from(asked.len() + usize::from(last)).unwrap_or(u16::MAX) {
            0 => ServerMessage::Frame(bytes),
            asks => ServerMessage::Paced { bytes, asks },
        }
    }
}

impl Screen {
    fn new(area: Rect, size: Size, margins: bool) -> Option<Self> {
        let canvas = Canvas { area, cursor: None };
        let terminal = Terminal::with_options(canvas, TerminalOptions { viewport: Viewport::Fixed(area) }).ok()?;
        Some(Self { terminal, paint: Paint::new(size, margins) })
    }
}

impl Client {
    pub(super) fn reset_screen(&mut self, area: Rect) {
        let Some((width, height)) = self.size else { return };
        self.graphics.reset(Instant::now());
        self.screen = Screen::new(area, Size::new(width, height), self.margins);
        self.behind = false;
    }

    pub(super) fn repaint(&mut self) {
        self.graphics.reset(Instant::now());
        if let Some(screen) = &mut self.screen {
            screen.paint.forget_all();
        }
    }

    pub(super) fn write(&mut self, bytes: &[u8]) {
        self.unsent.bytes.extend_from_slice(bytes);
    }

    pub(super) fn deliver(&mut self, now: Instant) {
        if self.pace.check(now) {
            let bytes = if self.size.is_some() { ASK.to_vec() } else { Vec::new() };
            self.out.send(ServerMessage::Paced { bytes, asks: 1 });
        }
        if !self.unsent.bytes.is_empty() {
            let message = std::mem::take(&mut self.unsent).message(&mut self.pace, now);
            self.out.send(message);
        }
    }

    fn waits(&self, now: Instant) -> bool {
        self.behind && self.pace.room(now) > 0
    }

    fn draw(&mut self, app: &mut App, picture: Option<u64>, now: Instant) {
        let (Some(screen), Some((cols, rows))) = (self.screen.as_mut(), self.size) else { return };
        let sight = self.graphics.sight(Rect::new(0, 0, cols, rows), picture);
        let Screen { terminal, paint } = screen;
        let mut placed = None;
        let _ = terminal.draw(|f| {
            placed = app.draw(f, &sight, now);
            paint.load(f.buffer_mut());
        });
        let canvas = terminal.backend();
        let columns = app.scrolling(canvas.area);
        let (watched, room, marks) = (self.graphics.watched(), self.pace.room(now), self.pace.marks(now));
        let painted = paint.paint(&Wish { cursor: canvas.cursor, columns: &columns, watched, room, marks });
        self.behind = painted.cut;
        if painted.damaged {
            self.graphics.damaged();
        }
        let picture = self.graphics.after(picture, placed.as_ref(), now);
        if let Some(rect) = self.graphics.watched().filter(|_| !picture.is_empty()) {
            paint.forget(rect);
        }
        self.unsent.add(painted);
        self.write(&picture);
    }
}

impl Server {
    pub(super) fn due(&self, now: Instant) -> bool {
        self.fresh(now) || self.clients.iter().any(|client| client.waits(now))
    }

    fn fresh(&self, now: Instant) -> bool {
        let since = |at: Option<Instant>| at.map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        let quiet = if self.faces_move() { FACE } else { TICK };
        self.changed || since(self.drawn) >= quiet || (self.printed && since(self.printed_at) >= FRAME)
    }

    fn faces_move(&self) -> bool {
        self.app.faces_awake() && self.clients.iter().any(|c| c.screen.is_some() && c.graphics.faces())
    }

    pub(super) fn next_frame(&self, now: Instant) -> Option<Duration> {
        let images = self.clients.iter().filter_map(|c| c.graphics.wake(now)).min();
        let at = self.printed_at.filter(|_| self.printed);
        let printed = at.map(|at| FRAME.saturating_sub(now.saturating_duration_since(at)));
        let behind = self.clients.iter().filter(|c| c.behind);
        let room = behind.map(|c| if c.waits(now) { Duration::ZERO } else { c.pace.wake(now) }).min();
        let drawn = self.drawn.filter(|_| self.faces_move());
        let faces = drawn.map(|at| FACE.saturating_sub(now.saturating_duration_since(at)));
        printed.into_iter().chain(images).chain(room).chain(faces).min()
    }

    pub(super) fn draw(&mut self) {
        let now = Instant::now();
        if self.fresh(now) || !self.clients.iter().any(|client| client.behind) {
            self.drawn = Some(now);
            if self.printed {
                self.printed_at = Some(now);
            }
            self.changed = false;
            self.printed = false;
            self.clients.iter_mut().for_each(|client| client.behind = client.screen.is_some());
        }
        let Self { app, clients, area, .. } = self;
        let Some(area) = *area else { return };
        app.resize(area);
        let picture = app.picture();
        for client in clients.iter_mut().filter(|client| client.waits(now)) {
            client.draw(app, picture, now);
        }
    }

    pub(super) fn deliver(&mut self) {
        let now = Instant::now();
        self.clients.iter_mut().for_each(|client| client.deliver(now));
    }

    pub(super) fn shown(&mut self, id: u64, at: Instant) {
        if let Some(client) = self.client_mut(id) {
            client.pace.shown(at);
        }
    }
}
