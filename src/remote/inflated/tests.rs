use std::io::Write;
use std::sync::mpsc;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use rstest::rstest;

use super::*;

struct Arriving(mpsc::Receiver<Vec<u8>>);

impl Read for Arriving {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let Ok(bytes) = self.0.try_recv() else { return Err(io::ErrorKind::WouldBlock.into()) };
        into[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }
}

fn deflated(messages: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    let mut parts = Vec::new();
    for message in messages {
        encoder.write_all(message).expect("deflate");
        encoder.flush().expect("flush");
        parts.push(std::mem::take(encoder.get_mut()));
    }
    parts
}

#[rstest]
#[case::a_byte_at_a_time(1)]
#[case::a_few(7)]
#[case::more_than_a_message(8192)]
fn a_whole_message_is_read_as_soon_as_it_arrives(#[case] size: usize) {
    let messages: [&[u8]; 3] = [&b"\x1b[31mred\x1b[m ".repeat(300), b"x", &[7; 5000]];
    let (tx, rx) = mpsc::channel();
    let mut reader = Inflated::new(BufReader::with_capacity(16 * 1024, Arriving(rx)), true);

    for (message, part) in messages.iter().zip(deflated(&messages)) {
        tx.send(part).expect("send");
        let mut got = Vec::new();
        while got.len() < message.len() {
            let mut into = vec![0; size];
            let read = reader.read(&mut into).expect("the rest is already here");
            got.extend_from_slice(&into[..read]);
        }
        assert_eq!(got, *message);
    }
}

#[test]
fn it_says_when_it_still_holds_something() {
    let (tx, rx) = mpsc::channel();
    let mut reader = Inflated::new(BufReader::new(Arriving(rx)), true);
    tx.send(deflated(&[b"abcdef"]).remove(0)).expect("send");
    let before = reader.buffered();

    reader.read_exact(&mut [0; 3]).expect("half of it");
    let halfway = reader.buffered();
    reader.read_exact(&mut [0; 3]).expect("the rest");

    assert_eq!((before, halfway, reader.buffered()), (false, true, false));
}

#[test]
fn it_says_so_when_what_it_holds_is_more_than_it_inflates_at_once() {
    let (tx, rx) = mpsc::channel();
    let mut reader = Inflated::new(BufReader::new(Arriving(rx)), true);
    tx.send(deflated(&[&vec![b'x'; HELD * 2]]).remove(0)).expect("send");
    let mut half = vec![0; HELD];

    reader.read_exact(&mut half).expect("half of it");
    let halfway = reader.buffered();
    reader.read_exact(&mut half).expect("the rest");

    assert_eq!((halfway, reader.buffered()), (true, false));
}

#[test]
fn the_end_of_the_stream_is_the_end_of_what_is_read() {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(b"the last words").expect("deflate");
    let mut bytes = encoder.finish().expect("finish");
    bytes.extend_from_slice(b"trailing");
    let mut got = String::new();

    Inflated::new(BufReader::new(&bytes[..]), true).read_to_string(&mut got).expect("read to the end");

    assert_eq!(got, "the last words");
}

#[test]
fn a_link_cut_halfway_ends_instead_of_failing() {
    let bytes = deflated(&[b"all of this", b"and this"]).concat();
    let mut got = Vec::new();

    Inflated::new(BufReader::new(&bytes[..bytes.len() - 6]), true).read_to_end(&mut got).expect("read to the end");

    assert!(got.starts_with(b"all of this"), "{got:?}");
}

#[test]
fn garbage_is_an_error() {
    let mut got = Vec::new();

    assert!(Inflated::new(BufReader::new(&[0xff; 64][..]), true).read_to_end(&mut got).is_err());
}

#[test]
fn a_plain_stream_is_read_as_it_is() {
    let mut got = Vec::new();

    Inflated::new(BufReader::new(&b"as it is"[..]), false).read_to_end(&mut got).expect("read");

    assert_eq!(got, b"as it is");
}
