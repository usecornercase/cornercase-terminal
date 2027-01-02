use ratatui::buffer::Buffer;

use super::*;

const WIDE: Rect = Rect { x: 0, y: 0, width: 140, height: 40 };
const STEP: Duration = Duration::from_millis(33);

impl App {
    pub(crate) fn fail_the_first_bot(&mut self) {
        self.panels.bots.live[0].failed = true;
    }
}

struct Window {
    chat: Chat,
    now: Instant,
}

impl Window {
    fn new() -> Self {
        let mut chat = chat(ANSWER);
        chat.app.window_attached();
        Self { chat, now: Instant::now() }
    }

    fn draw(&mut self, faces: bool) -> Buffer {
        let sight = Sight { faces, ..Sight::default() };
        let mut terminal = Terminal::new(TestBackend::new(WIDE.width, WIDE.height)).expect("terminal");
        terminal.draw(|f| _ = self.chat.app.draw(f, &sight, self.now)).expect("draw").buffer.clone()
    }

    fn rest(&mut self) -> Buffer {
        for _ in 0..200 {
            let drawn = self.draw(true);
            if !self.chat.app.faces_awake() {
                return drawn;
            }
            self.now += STEP;
        }
        panic!("the botijos never rest");
    }

    fn face(&self) -> Rect {
        self.chat.app.chat_geometry(WIDE).face
    }
}

fn painted(buffer: &Buffer, rect: Rect) -> bool {
    rect.positions().any(|pos| matches!(buffer[pos].fg, ratatui::style::Color::Rgb(..)))
}

#[test]
fn a_window_without_all_colours_draws_no_face_and_keeps_its_layout() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    w.draw(false);
    let pane = w.chat.app.layout(WIDE).pane;
    assert_eq!(w.chat.app.chat_geometry(WIDE), ui::chat_layout(pane, 1, w.chat.app.layout(WIDE).pitch, false));
    assert!(!w.chat.app.faces_awake());
}

#[test]
fn a_shown_bot_has_a_face_in_its_header_and_rests() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    let drawn = w.rest();
    assert!(!w.face().is_empty() && painted(&drawn, w.face()));
    w.now += Duration::from_mins(1);
    assert_eq!(w.draw(true), drawn);
    assert!(!w.chat.app.faces_awake());
}

#[test]
fn the_lobby_has_a_face_for_each_bot_and_leaving_the_page_drops_them() {
    let mut w = Window::new();
    w.chat.app.panels.bots.page = true;
    let drawn = w.draw(true);
    let pane = w.chat.app.layout(WIDE).pane;
    assert!(ui::lobby_faces(pane, 1).iter().all(|face| painted(&drawn, *face)));
    w.chat.app.leave_bot();
    w.draw(true);
    assert!(!w.chat.app.faces_awake());
}

#[test]
fn a_change_of_state_wakes_the_face_until_it_settles() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    let idle = w.rest();
    w.chat.hold();
    w.chat.say("hi");
    w.draw(true);
    assert!(w.chat.app.faces_awake());
    let thinking = w.rest();
    let face = w.face();
    assert!(face.positions().any(|pos| idle[pos] != thinking[pos]));
    std::fs::remove_file(w.chat.claude.with_extension("hold")).expect("release");
}

#[test]
fn a_pointer_that_stays_on_the_face_moves_it_for_a_while_only() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    w.rest();
    let face = w.face();
    w.chat.app.screen.hover = Some(Position::new(face.x + 4, face.y + 2));
    w.draw(true);
    assert!(w.chat.app.faces_awake());
    w.now += Duration::from_secs(4);
    w.draw(true);
    assert!(w.chat.app.faces_awake(), "it moves while the pointer is new");
    w.now += Duration::from_secs(2);
    w.rest();
}

#[test]
fn a_menu_over_the_page_hides_no_state_from_the_next_draw() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    w.rest();
    w.chat.app.screen.nav = Some(ui::Nav::Bots);
    w.draw(true);
    assert!(!w.chat.app.faces_awake());
}

#[test]
fn a_failure_shows_on_the_face() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    let idle = w.rest();
    w.chat.app.fail_the_first_bot();
    w.draw(true);
    assert!(w.chat.app.faces_awake());
    let failed = w.rest();
    assert!(w.face().positions().any(|pos| idle[pos] != failed[pos]));
}

#[test]
fn a_face_behind_a_dialog_darkens_its_backgrounds_too() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    let lit = w.rest();
    w.chat.app.open_bot_form(None);
    let dark = w.draw(true);
    let brightness = |color| match color {
        ratatui::style::Color::Rgb(r, g, b) => Some(u16::from(r) + u16::from(g) + u16::from(b)),
        _ => None,
    };
    let both = |pos| Some((brightness(lit[pos].bg)?, brightness(dark[pos].bg)?));
    let cells: Vec<(u16, u16)> = w.face().positions().filter_map(both).collect();
    assert!(!cells.is_empty() && cells.iter().all(|(lit, dark)| dark <= &(lit / 2)), "{cells:?}");
}

#[test]
fn a_chosen_look_changes_the_face_at_the_next_draw() {
    let mut w = Window::new();
    w.chat.app.show_bot(0);
    let own = w.rest();
    w.chat.app.panels.bots.live[0].bot.look = Some(crate::bots::face::Look::Ghost);
    w.draw(true);
    let chosen = w.rest();
    assert!(w.face().positions().any(|pos| own[pos] != chosen[pos]));
}
