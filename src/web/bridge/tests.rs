use super::*;

#[test]
fn the_page_theme_becomes_the_host_theme() {
    let theme = Theme {
        zone: "Europe/Madrid".into(),
        foreground: Some("#e0e0e0".into()),
        background: Some("#101820".into()),
        palette: vec!["#000000".into(), "#cc0000".into(), "bad".into()],
    };

    let host = host_theme(&theme);

    assert_eq!(host.background, Some(RgbColor { r: 0x10, g: 0x18, b: 0x20 }));
    assert_eq!(
        (host.palette[1], host.palette[2], host.palette[16]),
        (Some(RgbColor { r: 0xcc, g: 0, b: 0 }), None, None)
    );
    assert!(host.truecolor);
}

#[test]
fn the_hello_carries_this_build_and_no_images() {
    let hello = hello(48, 0, &Theme::default());

    assert_eq!((hello.build, hello.cols, hello.rows), (version::build_id(), 48, 1));
    assert_eq!(size(u16::MAX, u16::MAX), (MAX_COLS, MAX_ROWS));
    assert!(hello.graphics.protocol.is_none());
}

#[test]
fn the_hello_says_the_page_has_the_symbols() {
    assert!(hello(48, 0, &Theme::default()).graphics.nerd_font);
}

#[test]
fn page_messages_are_read_by_their_type() {
    let hello: FromPage = serde_json::from_str(r#"{"type":"hello","cols":48,"rows":41}"#).expect("hello");
    let resize: FromPage = serde_json::from_str(r#"{"type":"resize","cols":90,"rows":30}"#).expect("resize");

    assert!(matches!(hello, FromPage::Hello { cols: 48, rows: 41, .. }));
    assert!(matches!(resize, FromPage::Resize { cols: 90, rows: 30 }));
}

mod pacing {
    use std::net::TcpListener;

    use tungstenite::protocol::Role;

    use super::*;

    fn page_and_bridge() -> (WebSocket<TcpStream>, WebSocket<TcpStream>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let page = TcpStream::connect(listener.local_addr().expect("its address")).expect("the page");
        let (bridge, _) = listener.accept().expect("the page arrives");
        (WebSocket::from_raw_socket(page, Role::Client, None), WebSocket::from_raw_socket(bridge, Role::Server, None))
    }

    #[test]
    fn a_frame_that_asks_is_shown_like_any_other() {
        let (mut page, mut bridge) = page_and_bridge();
        let (tx, from_server) = mpsc::channel();
        tx.send(Some(ServerMessage::Paced { bytes: b"a frame\x1b[5n".to_vec(), asks: 1 })).expect("a frame");

        assert_eq!(to_page(&mut bridge, &from_server), None);
        bridge.flush().expect("it leaves");

        assert_eq!(page.read().expect("a message"), Message::binary(b"a frame\x1b[5n".to_vec()));
    }

    #[test]
    fn what_the_page_answers_tells_the_server_it_was_shown() {
        let (mut page, mut bridge) = page_and_bridge();
        let (mut ours, mut server) = UnixStream::pair().expect("a socket pair");
        page.send(Message::binary(b"\x1b[0n".to_vec())).expect("the answer");

        assert_eq!(from_page(&mut bridge, &mut ours, &mut Parser::default()), Ok(true));

        let heard = protocol::recv::<ClientMessage>(&mut server).expect("a message");
        assert!(matches!(heard, Some(ClientMessage::Shown)), "{heard:?}");
    }

    #[test]
    fn the_hello_says_its_terminal_answers_and_has_no_side_margins() {
        let hello = hello(48, 20, &Theme::default());

        assert_eq!((hello.answers, hello.trip, hello.margins), (true, None, false));
    }
}
