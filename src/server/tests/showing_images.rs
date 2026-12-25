use super::a_bug::{Attached, Client};
use super::*;
use crate::graphics::{CellSize, Protocol, Support, Tmux};
use crate::ui;

const TRANSMIT: &[u8] = b"a=t,";
const PLACE: &[u8] = b"a=p,";
const KITTY: &[u8] = b"\x1b_G";
const ITERM: &[u8] = b"\x1b]1337;File=";

fn support(protocol: Protocol) -> Support {
    Support {
        protocol: Some(protocol),
        missing: None,
        cell: Some(CellSize { width: 10, height: 20 }),
        tmux: Tmux::None,
        id_hi: 42,
        nerd_font: false,
    }
}

fn with_image(graphics: Support) -> Attached {
    let attached = Attached::seeing(graphics);
    let pixels = image::RgbaImage::from_pixel(400, 200, image::Rgba([200, 30, 30, 255]));
    pixels.save_with_format(attached.dir().join("logo.png"), image::ImageFormat::Png).expect("a png");
    attached
}

fn open_the_image(client: &mut Client) {
    client.type_line("echo lo\"\"go.png");
    client.click_on("logo.png");
    client.shows("400×200");
}

fn more() -> Position {
    ui::full_layout(
        Rect::new(0, 0, 100, 20),
        state::Widths::default(),
        ui::Screen { changes: true, ..ui::Screen::default() },
    )
    .more
    .as_position()
}

#[test]
fn kitty_gets_the_image_once_and_only_a_new_placement_when_the_window_shrinks() {
    let attached = with_image(support(Protocol::Kitty));
    attached.serve(Server::step, |client| {
        open_the_image(client);
        client.until("the image is sent", |c| c.count(TRANSMIT) == 1);
        let placed = client.count(PLACE);

        client.input(Event::Resize(100, 12));

        client.until("the image is placed again", |c| c.count(PLACE) > placed);
        assert_eq!(client.count(TRANSMIT), 1);
    });
}

#[test]
fn an_inline_image_waits_while_a_dialog_is_open_and_comes_back_after() {
    let attached = with_image(support(Protocol::Iterm));
    attached.serve(Server::step, |client| {
        open_the_image(client);
        client.until("the image is sent", |c| c.count(ITERM) == 1);

        let at = more();
        client.click(at.x, at.y);
        client.click_on("settings");
        client.shows("Worktrees");
        assert_eq!(client.count(ITERM), 1, "nothing while the dialog is open");
        client.key(KeyCode::Esc);

        client.until("the image is sent again", |c| c.count(ITERM) == 2);
    });
}

#[test]
fn a_window_without_images_gets_none_while_another_gets_its_own() {
    let mut attached = with_image(support(Protocol::Kitty));
    let mut blind = attached.join(Support::default());
    attached.serve(Server::step, move |client| {
        open_the_image(client);
        client.until("the image is sent", |c| c.count(TRANSMIT) == 1);

        blind.shows("400×200");
        blind.until("the window says why", |c| !c.text().contains("reading"));
        assert_eq!((blind.count(KITTY), blind.count(ITERM)), (0, 0));
    });
}
