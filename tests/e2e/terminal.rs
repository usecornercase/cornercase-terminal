use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};

use super::*;

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

const MARGINS: &[u8] = b"\x1b[?69$p";
const STATUS: &[u8] = b"\x1b[5n";
const ATTRIBUTES: &[u8] = b"\x1b[c";
const ANSWERED_BY_THE_TEST: usize = 2;

pub(super) struct Upstream {
    to: Sender<(Instant, Vec<u8>)>,
    late: Arc<Mutex<Duration>>,
    travelling: Arc<AtomicUsize>,
}

impl Upstream {
    pub(super) fn new(writer: Writer) -> Self {
        let (to, from) = mpsc::channel::<(Instant, Vec<u8>)>();
        let travelling = Arc::<AtomicUsize>::default();
        let arrived = Arc::clone(&travelling);
        thread::spawn(move || {
            for (due, bytes) in from {
                thread::sleep(due.saturating_duration_since(Instant::now()));
                let _ = writer.lock().write_all(&bytes);
                arrived.fetch_sub(1, Ordering::Relaxed);
            }
        });
        Self { to, late: Arc::default(), travelling }
    }

    pub(super) fn carries(&self) -> impl Fn(Vec<u8>) + Send + 'static {
        let (to, late, travelling) = (self.to.clone(), Arc::clone(&self.late), Arc::clone(&self.travelling));
        move |bytes| {
            if !bytes.is_empty() {
                travelling.fetch_add(1, Ordering::Relaxed);
                let _ = to.send((Instant::now() + *late.lock(), bytes));
            }
        }
    }

    fn takes(&self, late: Duration) {
        *self.late.lock() = late;
    }

    fn travelling(&self) -> usize {
        self.travelling.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub(super) struct Terminal {
    unread: Vec<u8>,
    skipped: usize,
}

impl Terminal {
    pub(super) fn answers(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.unread.extend_from_slice(bytes);
        let mut answers = Vec::new();
        while let Some((at, question)) = self.next() {
            self.unread.drain(..at + question.len());
            answers.extend_from_slice(self.answer(question));
        }
        let kept = self.unread.len().saturating_sub(MARGINS.len() - 1);
        self.unread.drain(..kept);
        answers
    }

    fn answer(&mut self, question: &[u8]) -> &'static [u8] {
        if question == MARGINS {
            self.skipped = ANSWERED_BY_THE_TEST;
            return b"";
        }
        if self.skipped > 0 {
            self.skipped -= 1;
            return b"";
        }
        if question == STATUS { b"\x1b[0n" } else { b"\x1b[?62;22c" }
    }

    fn next(&self) -> Option<(usize, &'static [u8])> {
        let find = |question: &'static [u8]| {
            let at = self.unread.windows(question.len()).position(|window| window == question)?;
            Some((at, question))
        };
        [MARGINS, STATUS, ATTRIBUTES].into_iter().filter_map(find).min()
    }
}

#[test]
fn answers_what_the_start_up_questions_leave_to_the_test_only_afterwards() {
    let mut terminal = Terminal::default();

    assert_eq!(terminal.answers(b"\x1b[>q\x1b[?69$p\x1b[5n\x1b["), b"");
    assert_eq!(terminal.answers(b"cframe\x1b[5"), b"");
    assert_eq!(terminal.answers(b"nframe\x1b[5n"), b"\x1b[0n\x1b[0n");
    assert_eq!(terminal.answers(b"\x1b[c"), b"\x1b[?62;22c");
}

#[rstest]
#[case::as_late_as_the_others(Duration::from_millis(400))]
#[case::held_back_by_a_line_that_stalls(Duration::from_secs(3))]
fn an_answer_on_its_way_when_the_window_closes_is_not_typed_into_the_shell_it_leaves(#[case] late: Duration) {
    let bin = env!("CARGO_BIN_EXE_cornercase");
    let script = ["-c", "\"$0\"; echo left-\"\"it; cat -v", bin];
    let mut app = Harness::run(std::path::Path::new("/bin/sh"), &script, Session::new(), (ROWS, COLS), &[]);
    app.wait_for("app starts with one terminal", |s| s.contains(&first_entry()));
    app.upstream.takes(Duration::from_millis(400));
    app.send(b"while :; do seq -s - 1 5000; done\r");
    wait_until("answers to a program that prints without pause are on their way", || app.upstream.travelling() > 1);

    app.click(areas().more.as_position());
    app.wait_for("the more menu opens", |s| s.contains("quit"));
    let quit = app.position_of("quit");
    app.upstream.takes(late);
    app.click(quit);
    app.wait_for("the window closes", |s| s.contains("left-it"));
    app.upstream.takes(Duration::ZERO);
    app.upstream.carries()(b"the last word\r".to_vec());

    app.wait_for("what was typed last arrives", |s| s.contains("the last word"));
    let answers = ["[0n", "[?62"].map(|answer| app.text().contains(answer));
    assert_eq!(answers, [false; 2], "an answer reached the shell:\n{}", app.text());
}

#[test]
fn an_answer_that_comes_in_the_middle_of_a_paste_is_not_pasted() {
    let mut app = Harness::start();
    let pasted = app.session.folder("pasted").join("text");
    app.upstream.takes(TIMEOUT);
    app.send(format!("while seq -s - 1 5000; do :; done & cat > '{}'\r", pasted.display()).as_bytes());
    wait_until("the file is there to paste into", || pasted.exists());
    wait_until("the window waits for an answer", || app.upstream.travelling() > 0);

    app.send(b"\x1b[200~one \x1b[0ntwo\x1b[201~\r");

    let read = || std::fs::read_to_string(&pasted).unwrap_or_default();
    wait_until("the paste arrives", || read().ends_with('\n'));
    assert_eq!(read(), "one two\n");
}

#[test]
fn escape_that_arrives_in_one_read_with_an_answer_is_all_the_program_gets() {
    let mut app = Harness::start();
    app.send(b"echo cat-\"\"starts; cat -v\r");
    app.wait_for("cat runs", |s| s.contains("cat-starts"));

    app.send(b"\x1b\x1b[0nz\r");

    app.wait_for("cat echoes escape and the key after it", |s| s.matches("^[z").count() >= 2);
}
