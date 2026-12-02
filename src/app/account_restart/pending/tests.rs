use super::*;

mod notes {
    use super::*;

    #[test]
    fn a_second_note_for_a_run_joins_the_one_still_held() {
        let mut restarts = Restarts::default();
        restarts.hold_note(7, "the coder's turn was cut".into(), vec![3]);
        restarts.hold_note(7, "the tester starts over".into(), vec![4, 3]);

        assert_eq!(restarts.notes(), [(7, vec![3, 4])]);
        assert_eq!(restarts.take_note(7).as_deref(), Some("the coder's turn was cut\n\nthe tester starts over"));
        assert_eq!(restarts.take_note(7), None);
    }
}
