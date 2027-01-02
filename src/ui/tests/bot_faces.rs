use botijo_ratatui::{Blocks, Botijo, BotijoState, State};
use ratatui::buffer::Buffer;
use ratatui::widgets::StatefulWidget as _;

use super::*;
use crate::bots::face::{self, Look};
use crate::editor::Editor;

const TONE: Tone = Tone { muted: Color::DarkGray, surface: DARK_SURFACE };
const PAGE: Rect = Rect { x: 0, y: 0, width: 110, height: 30 };
const PANE: Rect = Rect { x: 0, y: 0, width: 80, height: 24 };

fn botijo(name: &str, area: Rect) -> Buffer {
    let mut buffer = Buffer::empty(area);
    let mut state = BotijoState::new(face::options(name, Look::of(name), State::Idle));
    Botijo::new().blocks(Blocks::Half).render(area, &mut buffer, &mut state);
    buffer
}

fn lobby(faces: bool) -> Terminal<TestBackend> {
    let names = ["prs", "digest", "inbox"];
    let entries = names.map(|name| BotEntry {
        name: name.into(),
        detail: "claude".into(),
        fallback: String::new(),
        thinking: false,
        unread: 0,
        active: false,
        asking: false,
    });
    let bots = Some(BotsView { entries: entries.to_vec(), scroll: 0, page: true });
    let view = View { bots, ..view(&["cornercase"]) };
    let pane = full_layout(PAGE, view.widths, screen_of(&view)).pane;
    let rects = if faces { lobby_faces(pane, names.len()) } else { Vec::new() };
    let lobby_faces = names.iter().zip(rects).map(|(name, rect)| botijo(name, rect)).collect();
    render_sized(&View { lobby_faces, ..view }, PAGE.width, PAGE.height)
}

fn chat(faces: bool) -> Terminal<TestBackend> {
    let area = chat_layout(PANE, 1, 1, faces).face;
    let chat = ChatView {
        name: "prs".into(),
        detail: "claude · opus".into(),
        rows: chat_rows(&[ChatEntry::You { text: "hi".into(), stamp: "09:12".into() }], PANE.width - 4, TONE),
        empty: false,
        thinking: None,
        news: false,
        busy: false,
        input: Editor::default(),
        focused: true,
        placeholder: "Message prs…".into(),
        selected: Vec::new(),
        face: (!area.is_empty()).then(|| botijo("prs", area)),
    };
    let view = View { chat: Some(chat), ..view(&[]) };
    let mut t = Terminal::new(TestBackend::new(PANE.width, PANE.height)).expect("test backend");
    t.draw(|f| bots::chat::draw(f, &view, view.chat.as_ref().expect("a chat"), PANE, 1)).expect("draw");
    t
}

#[test]
fn the_lobby_draws_the_botijo_of_each_bot_over_its_name() {
    insta::assert_snapshot!(lobby(true).backend());
}

#[test]
fn the_lobby_without_all_colours_is_as_it_was() {
    insta::assert_snapshot!(lobby(false).backend());
}

#[test]
fn the_chat_header_draws_the_botijo_beside_the_name() {
    insta::assert_snapshot!(chat(true).backend());
}

#[test]
fn the_chat_header_without_all_colours_is_as_it_was() {
    insta::assert_snapshot!(chat(false).backend());
}

#[rstest]
#[case::low(Rect { height: 19, ..PANE })]
#[case::narrow(Rect { width: 59, ..PANE })]
fn a_chat_without_room_for_a_face_keeps_its_layout(#[case] pane: Rect) {
    assert_eq!(chat_layout(pane, 1, 2, true), chat_areas(pane, 1, 2));
}

#[rstest]
#[case::one(PANE, 1, 1)]
#[case::a_second_line(PANE, 6, 6)]
#[case::more_than_fit(PANE, 50, 10)]
#[case::low(Rect { height: 12, ..PANE }, 3, 0)]
#[case::narrow(Rect { width: 14, ..PANE }, 3, 0)]
fn the_lobby_draws_the_faces_that_fit(#[case] pane: Rect, #[case] bots: usize, #[case] drawn: usize) {
    let faces = lobby_faces(pane, bots);
    assert_eq!(faces.len(), drawn);
    assert!(faces.iter().all(|face| pane.intersection(*face) == *face));
}

#[test]
fn new_bot_is_hit_where_it_is_drawn_below_the_faces() {
    let hit = |faces: usize| {
        PANE.positions()
            .find(|pos| lobby_hit(Lobby::Pick, faces, PANE, *pos) == Some(LobbyHit::New))
            .expect("the button")
    };
    let last = lobby_faces(PANE, 3).iter().map(|face| face.bottom()).max().expect("faces");
    assert!(hit(3).y > last, "{last}");
    assert_eq!(hit(3).y - hit(0).y, 4);
}

#[rstest]
#[case::tall(20, false)]
#[case::low(8, true)]
fn the_card_keeps_a_face_only_below_all_its_rows(#[case] height: u16, #[case] empty: bool) {
    let card = BotCard { name: "prs".into(), rows: vec![CardRow::new("agent", "Claude Code"); 3], face: None };
    let list = Rect { x: 0, y: 2, width: 26, height };
    let face = card_face(list, &card);
    assert_eq!(face.is_empty(), empty);
    assert!(empty || (face.y == list.y + 5 && card_row_at(list, &card, face.as_position()).is_none()));
}
