use super::*;

#[test]
fn each_answer_goes_to_the_link_that_asked() {
    let mut asked = Asked::new(true);
    asked.add(2, 1);

    assert_eq!([asked.answered(1), asked.answered(1)], [true, true]);
}

#[test]
fn an_answer_to_a_link_that_is_gone_is_not_the_new_one_s() {
    let mut asked = Asked::new(true);
    asked.add(2, 1);
    asked.add(1, 2);

    assert_eq!([asked.answered(2), asked.answered(2), asked.answered(2)], [false, false, true]);
}

#[test]
fn an_answer_nobody_is_waiting_for_says_the_terminal_answers_after_all() {
    let mut asked = Asked::new(false);
    assert!(!asked.answers());

    assert!(asked.answered(1));
    assert!(asked.answers());
}
