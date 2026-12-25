use rstest::rstest;

use super::*;

fn asked(questions: &[(u16, u64)], at: Instant) -> Asked {
    let mut asked = Asked::new(true);
    for &(times, link) in questions {
        asked.add(times, link, at);
    }
    asked
}

#[test]
fn each_answer_goes_to_the_link_that_asked() {
    let now = Instant::now();
    let mut asked = asked(&[(2, 1)], now);

    assert_eq!([asked.answered(1, now), asked.answered(1, now)], [true, true]);
}

#[test]
fn an_answer_to_a_link_that_is_gone_is_not_the_new_one_s() {
    let now = Instant::now();
    let mut asked = asked(&[(2, 1), (1, 2)], now);

    assert_eq!([(); 3].map(|()| asked.answered(2, now)), [false, false, true]);
}

#[test]
fn an_answer_that_never_came_to_a_link_that_is_gone_does_not_take_the_new_one_s() {
    let before = Instant::now();
    let mut asked = asked(&[(2, 1)], before);
    let now = before + LONGEST;
    asked.add(1, 2, now);

    assert!(asked.answered(2, now));
}

#[test]
fn an_answer_the_line_held_back_is_still_that_of_the_link_that_is_gone() {
    let before = Instant::now();
    let mut asked = asked(&[(1, 1)], before);
    asked.add(1, 2, before + Duration::from_secs(1));
    let now = before + Duration::from_secs(10);

    assert_eq!([asked.answered(2, now), asked.answered(2, now)], [false, true]);
}

#[test]
fn an_answer_that_takes_long_still_goes_to_the_link_that_asked() {
    let before = Instant::now();
    let mut asked = asked(&[(1, 1)], before);

    assert!(asked.answered(1, before + LONGEST * 5));
    assert!(asked.open.is_empty());
}

#[test]
fn an_answer_nobody_is_waiting_for_says_the_terminal_answers_after_all() {
    let mut asked = Asked::new(false);
    assert!(!asked.answers());

    assert!(asked.answered(1, Instant::now()));
    assert!(asked.answers());
}

#[rstest]
#[case::what_was_pasted_when_nothing_was_asked(&[], "one \x1b[0ntwo", 0, 0)]
#[case::an_answer(&[(2, 1)], "one two", 1, 1)]
#[case::one_to_a_link_that_is_gone(&[(1, 2)], "one two", 0, 0)]
fn a_paste_keeps_all_but_the_answers_waited_for(
    #[case] questions: &[(u16, u64)],
    #[case] left: &str,
    #[case] own: usize,
    #[case] still_open: usize,
) {
    let now = Instant::now();
    let mut asked = asked(questions, now);

    assert_eq!(asked.in_paste("one \x1b[0ntwo", 1, now), (left.into(), own));
    assert_eq!(asked.open.len(), still_open);
}

#[test]
fn a_paste_with_more_answers_than_questions_keeps_the_rest() {
    let before = Instant::now();
    let mut asked = asked(&[(1, 2)], before);
    let now = before + LONGEST;
    asked.add(1, 1, now);

    assert_eq!(asked.in_paste("\x1b[0none \x1b[0ntwo", 1, now), ("one \x1b[0ntwo".into(), 1));
}
