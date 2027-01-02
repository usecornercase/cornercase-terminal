use std::time::{Duration, Instant};

use botijo_ratatui::{Blocks, Botijo, BotijoState, Rgb, State};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use ratatui::widgets::StatefulWidget as _;

use super::shown::Shown;
use crate::app::{App, Sight};
use crate::bots::chat::Kind;
use crate::bots::face::{self, Doing, Last, Look};
use crate::ui;

const RESTS_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Header,
    Card,
    Lobby,
}

struct Face {
    bot: String,
    spot: Spot,
    botijo: BotijoState,
    at: Instant,
}

#[derive(Default)]
pub(in crate::app) struct Faces {
    wanted: bool,
    drawn: Vec<Face>,
    pointer: Option<(Position, Instant)>,
}

struct Wish {
    bot: String,
    look: Look,
    spot: Spot,
    rect: Rect,
    state: State,
}

impl Face {
    fn new(wish: &Wish, now: Instant) -> Self {
        Self {
            bot: wish.bot.clone(),
            spot: wish.spot,
            botijo: BotijoState::new(face::options(&wish.bot, wish.look, wish.state)),
            at: now,
        }
    }

    fn live(&mut self, wish: &Wish, pointer: Option<Position>, now: Instant) {
        if self.botijo.is_awake() {
            self.botijo.advance(now.saturating_duration_since(self.at));
        }
        self.at = now;
        self.botijo.update(face::options(&wish.bot, wish.look, wish.state));
        self.botijo.set_pointer(pointer);
    }
}

fn darken(face: &mut Buffer, (red, green, blue): (u8, u8, u8)) {
    for cell in &mut face.content {
        if let Color::Rgb(r, g, b) = cell.bg {
            cell.bg = Color::Rgb(r.midpoint(red), g.midpoint(green), b.midpoint(blue));
        }
    }
}

pub(in crate::app) fn behind_a_dialog(shown: Option<&mut Shown>, lobby: &mut [Buffer], sight: &Sight) {
    let shown = shown.into_iter().flat_map(|shown| [shown.view.face.as_mut(), shown.card.face.as_mut()]);
    for face in shown.flatten().chain(lobby) {
        darken(face, sight.background.unwrap_or_default());
    }
}

impl Faces {
    fn pointer(&mut self, hover: Option<Position>, now: Instant) -> Option<Position> {
        if self.pointer.map(|(at, _)| at) != hover {
            self.pointer = hover.map(|at| (at, now));
        }
        self.pointer.filter(|(_, since)| now.saturating_duration_since(*since) < RESTS_AFTER).map(|(at, _)| at)
    }

    fn draw(&mut self, widget: &Botijo, wish: &Wish, pointer: Option<Position>, now: Instant) -> Buffer {
        let found = self.drawn.iter().position(|face| face.bot == wish.bot && face.spot == wish.spot);
        let at = found.unwrap_or_else(|| {
            self.drawn.push(Face::new(wish, now));
            self.drawn.len() - 1
        });
        let face = &mut self.drawn[at];
        face.live(wish, pointer, now);
        let mut buffer = Buffer::empty(wish.rect);
        widget.render(wish.rect, &mut buffer, &mut face.botijo);
        buffer
    }
}

impl App {
    pub(crate) fn set_faces(&mut self, wanted: bool) {
        self.panels.bots.faces.wanted = wanted;
    }

    pub(in crate::app) fn faces_wanted(&self) -> bool {
        self.panels.bots.faces.wanted
    }

    pub(crate) fn faces_awake(&self) -> bool {
        self.panels.bots.faces.drawn.iter().any(|face| face.botijo.is_awake())
    }

    fn doing(&self, at: usize) -> Doing {
        let live = &self.panels.bots.live[at];
        let answered = live.last.as_ref().is_some_and(|line| line.kind == Kind::Bot);
        let last = match live.failed {
            true => Last::Failed,
            false if answered && live.unread > 0 => Last::Unread,
            false => Last::Read,
        };
        let (thinking, routine) = (live.turn.is_some(), !live.runs.is_empty());
        Doing { thinking, routine, asking: !live.asks.is_empty(), last }
    }

    fn face_wishes(&self, area: Rect, card: Option<&ui::BotCard>) -> Vec<Wish> {
        if !self.bots_page() || self.screen.nav.is_some() || self.file_full_screen() {
            return Vec::new();
        }
        let wish = |at: usize, spot, rect| Wish {
            bot: self.panels.bots.live[at].bot.id.clone(),
            look: self.panels.bots.live[at].bot.look_in_use(),
            spot,
            rect,
            state: self.doing(at).state(),
        };
        let areas = self.layout(area).shown(None);
        let Some(shown) = self.shown_bot() else {
            let rects = ui::lobby_faces(areas.pane, self.panels.bots.live.len());
            return rects.into_iter().enumerate().map(|(at, rect)| wish(at, Spot::Lobby, rect)).collect();
        };
        let header = (Spot::Header, self.chat_geometry(area).face);
        let card = (Spot::Card, card.map_or_else(Rect::default, |card| ui::card_face(areas.workspaces_list, card)));
        [header, card].into_iter().filter(|(_, rect)| !rect.is_empty()).map(|(s, r)| wish(shown, s, r)).collect()
    }

    pub(in crate::app) fn draw_faces(
        &mut self,
        area: Rect,
        sight: &Sight,
        shown: Option<&mut Shown>,
        now: Instant,
    ) -> Vec<Buffer> {
        if !self.bots_page() {
            self.panels.bots.faces.drawn.clear();
        }
        if !sight.faces {
            return Vec::new();
        }
        let wishes = self.face_wishes(area, shown.as_ref().map(|shown| &shown.card));
        let hover = self.screen.hover.filter(|_| self.overlay.is_none());
        let widget = Botijo::new()
            .blocks(Blocks::Half)
            .background(sight.background.map(|(red, green, blue)| Rgb(red, green, blue)));
        let faces = &mut self.panels.bots.faces;
        faces.drawn.retain(|face| wishes.iter().any(|wish| wish.bot == face.bot && wish.spot == face.spot));
        let pointer = faces.pointer(hover, now);
        let mut lobby = Vec::new();
        let (mut header, mut card) = (None, None);
        for wish in &wishes {
            let drawn = faces.draw(&widget, wish, pointer, now);
            match wish.spot {
                Spot::Header => header = Some(drawn),
                Spot::Card => card = Some(drawn),
                Spot::Lobby => lobby.push(drawn),
            }
        }
        if let Some(shown) = shown {
            shown.view.face = header;
            shown.card.face = card;
        }
        lobby
    }
}
