use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use rstest::rstest;

use super::*;

const PID: Option<i32> = Some(42);

fn press(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, mods)
}

fn typed(text: &str, now: Instant) -> Typing {
    let mut typing = Typing::default();
    for c in text.chars() {
        typing.key(press(KeyCode::Char(c), KeyModifiers::NONE), PID, now);
    }
    typing
}

mod a_draft {
    use super::*;

    #[test]
    fn starts_with_a_character() {
        let now = Instant::now();
        let typing = typed("fix", now);
        assert!(typing.draft(PID, now));
        assert!(typing.recent(now, Duration::from_secs(2)));
    }

    #[rstest]
    #[case::enter(press(KeyCode::Enter, KeyModifiers::NONE))]
    #[case::esc(press(KeyCode::Esc, KeyModifiers::NONE))]
    #[case::ctrl_c(press(KeyCode::Char('c'), KeyModifiers::CONTROL))]
    #[case::ctrl_u(press(KeyCode::Char('u'), KeyModifiers::CONTROL))]
    fn ends_with_a_key_that_sends_or_drops_the_line(#[case] key: KeyEvent) {
        let now = Instant::now();
        let mut typing = typed("fix", now);
        typing.key(key, PID, now);
        assert!(!typing.draft(PID, now));
        assert!(typing.recent(now, Duration::from_secs(2)), "the key still counts as typing");
    }

    #[rstest]
    #[case::shift_enter(press(KeyCode::Enter, KeyModifiers::SHIFT))]
    #[case::backspace(press(KeyCode::Backspace, KeyModifiers::NONE))]
    #[case::left(press(KeyCode::Left, KeyModifiers::NONE))]
    fn stays_through_editing_keys(#[case] key: KeyEvent) {
        let now = Instant::now();
        let mut typing = typed("fix", now);
        typing.key(key, PID, now);
        assert!(typing.draft(PID, now));
    }

    #[test]
    fn is_not_started_by_a_control_key_or_a_release() {
        let now = Instant::now();
        let mut typing = Typing::default();
        typing.key(press(KeyCode::Char('l'), KeyModifiers::CONTROL), PID, now);
        let mut release = press(KeyCode::Char('x'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        typing.key(release, PID, now);
        assert!(!typing.draft(PID, now));
    }

    #[test]
    fn belongs_to_the_program_it_was_typed_into() {
        let now = Instant::now();
        let typing = typed("fix", now);
        assert!(!typing.draft(Some(7), now));
    }

    #[test]
    fn lapses_after_a_minute_without_typing() {
        let now = Instant::now();
        let typing = typed("fix", now);
        assert!(typing.draft(PID, now + DRAFT_FOR.saturating_sub(Duration::from_millis(1))));
        assert!(!typing.draft(PID, now + DRAFT_FOR));
    }

    #[rstest]
    #[case::empty(Some(false), false)]
    #[case::filled(Some(true), true)]
    #[case::unseen(None, true)]
    fn ends_when_the_programs_box_reads_empty(#[case] filled: Option<bool>, #[case] draft: bool) {
        let now = Instant::now();
        let mut typing = typed("fix", now);
        typing.settle(filled, PID, now);
        assert_eq!(typing.drafting(), draft);
    }

    #[rstest]
    #[case::text("a note", true)]
    #[case::line("ls\r", false)]
    #[case::lines("one\ntwo\n", false)]
    #[case::empty("", false)]
    fn follows_a_paste(#[case] text: &str, #[case] draft: bool) {
        let now = Instant::now();
        let mut typing = Typing::default();
        typing.paste(text, PID, now);
        assert_eq!(typing.draft(PID, now), draft);
    }
}

mod a_pasted_file {
    use super::*;

    fn pasted(ids: &[u64], now: Instant) -> Typing {
        let mut typing = Typing::default();
        for id in ids {
            typing.file(*id, PID, now);
        }
        typing
    }

    #[test]
    fn makes_a_draft_only_its_own_send_passes() {
        let now = Instant::now();
        let typing = pasted(&[7], now);
        assert!(typing.draft(PID, now));
        assert!(typing.only_files(&[7]));
        assert!(!typing.only_files(&[8]));
        assert!(!typing.only_files(&[]));
    }

    #[test]
    fn needs_every_file_of_the_line() {
        let typing = pasted(&[7, 8], Instant::now());
        assert!(typing.only_files(&[7, 8]));
        assert!(!typing.only_files(&[8]));
        assert!(!typing.only_files(&[7]));
    }

    #[rstest]
    #[case::character(|t: &mut Typing, now| t.key(press(KeyCode::Char('x'), KeyModifiers::NONE), PID, now))]
    #[case::arrow(|t: &mut Typing, now| t.key(press(KeyCode::Left, KeyModifiers::NONE), PID, now))]
    #[case::text(|t: &mut Typing, now| t.text("x", PID, now))]
    #[case::paste(|t: &mut Typing, now| t.paste("a note", PID, now))]
    #[case::enter(|t: &mut Typing, now| t.key(press(KeyCode::Enter, KeyModifiers::NONE), PID, now))]
    fn stops_being_the_clients_once_a_person_types(#[case] typed: fn(&mut Typing, Instant)) {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typed(&mut typing, now);
        assert!(!typing.only_files(&[7]));
    }

    #[test]
    fn taken_back_ends_the_draft_it_made() {
        let mut typing = pasted(&[7], Instant::now());
        typing.unfile(7);
        assert!(!typing.drafting());
        assert_eq!(typing.files(), &[] as &[u64]);
    }

    #[test]
    fn taken_back_leaves_the_earlier_files_drafting() {
        let now = Instant::now();
        let mut typing = pasted(&[7, 8], now);
        typing.unfile(8);
        assert_eq!(typing.files(), &[7]);
        assert!(typing.draft(PID, now));
    }

    #[test]
    fn written_after_are_followed_and_a_later_one_is_not() {
        let now = Instant::now();
        let mut typing = pasted(&[7, 8], now);
        typing.follow();
        typing.file(9, PID, now);
        assert!(typing.followed(7));
        assert!(typing.followed(8));
        assert!(!typing.followed(9));
        assert_eq!(typing.files(), &[7, 8, 9]);
        assert!(typing.only_files(&[7, 8, 9]));
    }

    #[test]
    fn followed_ends_with_the_draft() {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typing.follow();
        typing.clear();
        typing.file(7, PID, now);
        assert!(!typing.followed(7));
    }

    #[test]
    fn are_none_on_a_persons_draft_or_after_a_key() {
        let now = Instant::now();
        let mut typing = typed("fix", now);
        typing.file(7, PID, now);
        assert_eq!(typing.files(), &[] as &[u64]);
        let mut typing = pasted(&[7], now);
        typing.key(press(KeyCode::Left, KeyModifiers::NONE), PID, now);
        assert_eq!(typing.files(), &[] as &[u64]);
    }

    #[test]
    fn over_a_persons_draft_stays_theirs() {
        let now = Instant::now();
        let mut typing = typed("fix", now);
        typing.file(7, PID, now);
        assert!(!typing.only_files(&[7]));
        assert!(typing.draft(PID, now));
    }

    #[test]
    fn outlasts_an_empty_box_drawn_before_its_path() {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typing.settle(Some(false), PID, now);
        assert!(typing.draft(PID, now));
        assert!(typing.only_files(&[7]));
        typing.settle(Some(true), PID, now);
        typing.settle(Some(false), PID, now);
        assert!(!typing.drafting());
    }

    #[test]
    fn waits_for_its_own_path_after_an_earlier_one_showed() {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typing.settle(Some(true), PID, now);
        typing.file(8, PID, now);
        typing.settle(Some(false), PID, now);
        assert!(typing.only_files(&[7, 8]));
    }

    #[rstest]
    #[case::unseen(None)]
    #[case::empty(Some(false))]
    fn still_lapses_after_a_minute(#[case] filled: Option<bool>) {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typing.settle(filled, PID, now + DRAFT_FOR);
        assert!(!typing.drafting());
    }

    #[rstest]
    #[case::lapsed(PID, DRAFT_FOR)]
    #[case::another_program(Some(7), Duration::ZERO)]
    fn after_a_draft_that_ended_starts_again(#[case] pid: Option<i32>, #[case] later: Duration) {
        let now = Instant::now();
        let mut typing = pasted(&[7], now);
        typing.file(8, pid, now + later);
        assert!(typing.only_files(&[8]));
        assert!(!typing.only_files(&[7]));
    }
}
