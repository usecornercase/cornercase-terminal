use std::time::{Duration, Instant};

use rstest::rstest;
use serde_json::json;

use super::*;
use crate::text::GB;

fn there(name: &str, available: u64, age: u64) -> Candidate {
    Candidate {
        name: Some(name.into()),
        memory: Some(Memory { total: 32 * GB, available }),
        age: Some(Duration::from_secs(age)),
        left: None,
        taken: Taken::default(),
    }
}

fn here(available: u64) -> Candidate {
    Candidate::here(Some(Memory { total: 32 * GB, available }), Taken::default())
}

fn fits(name: Option<&str>, free: u64) -> Picked {
    Picked::Fits(Best { name: name.map(String::from), free })
}

mod picking {
    use super::*;

    #[rstest]
    #[case::the_most_free_memory(
        vec![here(2 * GB), there("torre", 11 * GB, 5), there("mac", 4 * GB, 5)],
        fits(Some("torre"), 11 * GB)
    )]
    #[case::this_computer_on_a_tie(vec![there("torre", 8 * GB, 5), here(8 * GB)], fits(None, 8 * GB))]
    #[case::this_computer_when_it_has_most(vec![here(20 * GB), there("torre", 11 * GB, 5)], fits(None, 20 * GB))]
    #[case::exactly_what_it_needs(vec![here(GB), there("torre", 6 * GB, 5)], fits(Some("torre"), 6 * GB))]
    fn takes_the_machine_with_most_room(#[case] candidates: Vec<Candidate>, #[case] picked: Picked) {
        assert_eq!(pick(6 * GB, &candidates), picked);
    }

    #[test]
    fn subtracts_what_it_reserved() {
        let reserved = Candidate { taken: Taken { reserved: 8 * GB, growing: 8 * GB }, ..there("torre", 11 * GB, 5) };

        assert_eq!(pick(GB, &[here(4 * GB), reserved]), fits(None, 4 * GB));
    }

    #[test]
    fn leaves_a_machine_whose_memory_is_promised_to_its_runs() {
        let promised = Candidate { taken: Taken { reserved: 31 * GB, growing: 0 }, ..there("torre", 20 * GB, 5) };

        assert_eq!(
            pick(5 * GB, &[promised]),
            Picked::Nowhere { needs: 5 * GB, best: Some(Best { name: Some("torre".into()), free: GB }), left: vec![] }
        );
    }

    #[test]
    fn a_stale_reading_is_left_out() {
        let candidates = [here(GB), there("torre", 30 * GB, 61)];

        assert_eq!(
            pick(6 * GB, &candidates),
            Picked::Nowhere {
                needs: 6 * GB,
                best: Some(Best { name: None, free: GB }),
                left: vec![("torre".into(), Left::Stale)],
            }
        );
    }

    #[rstest]
    #[case::unreachable(Left::Unreachable)]
    #[case::no_project(Left::NoProject)]
    #[case::connecting(Left::Connecting)]
    fn a_machine_it_cannot_use_is_left_out(#[case] why: Left) {
        let candidates = [here(GB), Candidate { left: Some(why.clone()), ..there("torre", 30 * GB, 1) }];

        assert_eq!(
            pick(2 * GB, &candidates),
            Picked::Nowhere {
                needs: 2 * GB,
                best: Some(Best { name: None, free: GB }),
                left: vec![("torre".into(), why)]
            }
        );
    }

    #[test]
    fn an_unknown_memory_is_never_picked() {
        let older = Candidate { memory: None, ..there("old", 0, 1) };

        assert_eq!(
            pick(GB, &[older]),
            Picked::Nowhere { needs: GB, best: None, left: vec![("old".into(), Left::Unknown)] }
        );
    }
}

mod saying_why {
    use super::*;

    #[test]
    fn a_fit_names_the_machine_and_its_room() {
        assert_eq!(fits(Some("torre"), GB * 113 / 10).why("web-shop"), "auto → torre (11.3 GB free)");
    }

    #[test]
    fn a_choice_in_a_dialog_also_says_what_it_needed() {
        let best = Best { name: None, free: GB * 113 / 10 };

        assert_eq!(best.chose(6 * GB), "auto → this computer (11.3 GB free, needs 6 GB)");
    }

    #[test]
    fn a_wait_names_the_best_and_what_is_left_out() {
        let picked = Picked::Nowhere {
            needs: 6 * GB,
            best: Some(Best { name: Some("torre".into()), free: GB * 41 / 10 }),
            left: vec![("mac".into(), Left::Unreachable), ("pi".into(), Left::NoProject)],
        };

        assert_eq!(picked.why("web-shop"), "needs 6 GB · best: torre 4.1 GB · mac unreachable · pi has no web-shop");
        assert_eq!(picked.refusal("web-shop"), "no machine has 6 GB free (best: torre, 4.1 GB)");
    }

    #[test]
    fn a_refusal_with_no_candidate_says_why_each_was_left_out() {
        let picked = Picked::Nowhere { needs: 6 * GB, best: None, left: vec![("torre".into(), Left::Unreachable)] };

        assert_eq!(picked.refusal("web-shop"), "no machine has 6 GB free: needs 6 GB · torre unreachable");
    }
}

mod room {
    use super::*;

    #[rstest]
    #[case::three_unfinished_runs_on_a_machine_that_shows_few(16, 9, 15, 0, 1)]
    #[case::other_programs_hold_the_memory(16, 6, 5, 5, 1)]
    #[case::an_idle_machine(16, 15, 0, 0, 15)]
    #[case::more_promised_than_it_has(16, 15, 20, 0, 0)]
    fn takes_the_smaller_of_free_memory_and_what_runs_have_not_reserved(
        #[case] total: u64,
        #[case] available: u64,
        #[case] reserved: u64,
        #[case] growing: u64,
        #[case] left: u64,
    ) {
        let memory = Memory { total: total * GB, available: available * GB };
        let taken = Taken { reserved: reserved * GB, growing: growing * GB };

        assert_eq!(room(memory, taken), left * GB);
    }
}

mod reservations {
    use super::*;

    fn reporting(asked: Instant) -> Reading {
        Reading { asked: Some(asked), reports: true }
    }

    #[test]
    fn an_agent_counts_for_five_minutes() {
        let start = Instant::now();
        let mut reservations = Reservations::default();
        reservations.reserve_agent(Some("Torre"), 3 * GB, start);
        reservations.reserve_agent(Some("torre"), 2 * GB, start + Duration::from_mins(2));
        reservations.reserve_agent(None, GB, start);

        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(3), None), 5 * GB);
        assert_eq!(reservations.on(None, start + Duration::from_mins(3), None), GB);
        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(6), None), 2 * GB);
        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(8), None), 0);
    }

    #[test]
    fn a_run_counts_until_a_reading_asked_after_its_answer() {
        let start = Instant::now();
        let answered = start + Duration::from_secs(10);
        let mut reservations = Reservations::default();
        reservations.reserve_run("torre", 5 * GB, 7, start);
        let later = start + Duration::from_mins(6);

        assert_eq!(reservations.on(Some("torre"), later, Some(reporting(answered + Duration::from_secs(1)))), 5 * GB);
        reservations.answered(7, true, answered);
        assert_eq!(reservations.on(Some("torre"), later, Some(reporting(start))), 5 * GB);
        assert_eq!(reservations.on(Some("torre"), later, Some(reporting(start + Duration::from_secs(5)))), 5 * GB);
        assert_eq!(reservations.on(Some("torre"), later, Some(reporting(answered + Duration::from_secs(1)))), 0);
    }

    #[test]
    fn a_covering_reading_forgets_the_run() {
        let start = Instant::now();
        let mut reservations = Reservations::default();
        reservations.reserve_run("torre", 5 * GB, 7, start);
        reservations.answered(7, true, start + Duration::from_secs(10));

        reservations.covered("Torre", start + Duration::from_secs(5));
        assert_eq!(reservations.on(Some("torre"), start, None), 5 * GB);
        reservations.covered("Torre", start + Duration::from_secs(20));
        assert_eq!(reservations.on(Some("torre"), start, None), 0);
    }

    #[test]
    fn a_refused_run_counts_nothing() {
        let start = Instant::now();
        let mut reservations = Reservations::default();
        reservations.reserve_run("torre", 5 * GB, 7, start);
        reservations.answered(7, false, start + Duration::from_secs(1));

        assert_eq!(reservations.on(Some("torre"), start + Duration::from_secs(2), Some(reporting(start))), 0);
    }

    #[test]
    fn a_run_on_a_machine_that_reports_no_reservations_counts_five_minutes() {
        let start = Instant::now();
        let mut reservations = Reservations::default();
        reservations.reserve_run("torre", 5 * GB, 7, start);
        reservations.answered(7, true, start + Duration::from_secs(1));
        let silent = Some(Reading { asked: Some(start), reports: false });

        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(4), silent), 5 * GB);
        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(6), silent), 0);
        assert_eq!(reservations.on(Some("torre"), start + Duration::from_mins(6), None), 0);
    }
}

mod own_count {
    use super::*;

    #[test]
    fn adds_every_unfinished_run_and_marks_the_new_ones_as_growing() {
        let runs = [(5 * GB, None), (3 * GB, Some(Duration::from_mins(2))), (4 * GB, Some(Duration::from_mins(10)))];

        assert_eq!(taken_by(runs), Taken { reserved: 12 * GB, growing: 8 * GB });
    }

    #[test]
    fn counts_nothing_without_runs() {
        assert_eq!(taken_by([]), Taken::default());
    }
}

mod refusing {
    use super::*;

    fn named(available: u64, taken: Taken) -> Candidate {
        Candidate { taken, ..there("vps", available, 1) }
    }

    #[test]
    fn a_named_machine_says_what_the_flow_needs_and_what_is_left() {
        let candidate = Candidate {
            memory: Some(Memory { total: 16 * GB, available: 9 * GB }),
            ..named(0, Taken { reserved: 15 * GB, growing: 0 })
        };

        assert_eq!(
            candidate.verdict(5 * GB),
            Verdict::Short(
                "vps has 1 GB free and the flow needs 5 GB (15 GB of its 16 GB reserved by unfinished runs); \
                 --ignore-memory starts it anyway"
                    .into()
            )
        );
    }

    #[test]
    fn a_machine_filled_by_other_programs_does_not_blame_runs() {
        let candidate =
            Candidate { memory: Some(Memory { total: 8 * GB, available: 2 * GB }), ..named(0, Taken::default()) };

        assert_eq!(
            candidate.verdict(4 * GB),
            Verdict::Short("vps has 2 GB free and the flow needs 4 GB; --ignore-memory starts it anyway".into())
        );
    }

    #[test]
    fn a_machine_with_room_fits() {
        assert_eq!(named(20 * GB, Taken::default()).verdict(5 * GB), Verdict::Fits);
    }

    #[rstest]
    #[case::unknown(Candidate { memory: None, ..named(0, Taken::default()) })]
    #[case::stale(there("vps", 20 * GB, 61))]
    fn a_reading_that_cannot_be_trusted_is_not_checked(#[case] candidate: Candidate) {
        assert_eq!(candidate.verdict(5 * GB), Verdict::Unchecked);
    }
}

#[rstest]
#[case::lower("auto", true)]
#[case::upper(" AUTO ", true)]
#[case::a_name("torre", false)]
fn auto_is_a_word_not_a_machine(#[case] text: &str, #[case] auto: bool) {
    assert_eq!(is_auto(text), auto);
}

#[rstest]
#[case::read(json!({"total": 8 * GB, "available": 3 * GB}), Some(Memory { total: 8 * GB, available: 3 * GB }))]
#[case::more_available_than_total(json!({"total": GB, "available": 2 * GB}), Some(Memory { total: GB, available: GB }))]
#[case::no_total(json!({"available": GB}), None)]
fn a_reading_is_known_only_with_a_total(#[case] sent: serde_json::Value, #[case] memory: Option<Memory>) {
    let info: MemoryInfo = serde_json::from_value(sent).expect("a reading");

    assert_eq!(info.memory(), memory);
}

mod running_short {
    use super::*;

    fn holding(available: u64, reserved: u64) -> Candidate {
        let memory = Memory { total: 16 * GB, available };
        Candidate::here(Some(memory), Taken { reserved, growing: 0 })
    }

    #[test]
    fn says_what_is_needed_free_and_reserved() {
        let short = holding(12 * GB, 12 * GB).short(6 * GB);

        assert_eq!(short, Some(Short { needs: 6 * GB, free: 4 * GB, reserved: 12 * GB, total: 16 * GB }));
    }

    #[test]
    fn never_reserves_more_than_there_is() {
        let short = holding(12 * GB, 40 * GB).short(6 * GB).expect("no room");

        assert_eq!((short.free, short.reserved), (0, 16 * GB));
    }

    #[rstest]
    #[case::with_room(holding(8 * GB, 0))]
    #[case::with_exactly_enough(holding(6 * GB, 0))]
    #[case::with_its_memory_unknown(Candidate::here(None, Taken { reserved: 32 * GB, growing: 32 * GB }))]
    #[case::with_an_old_reading(there("torre", GB, 61))]
    fn is_never_said_of_a_computer(#[case] candidate: Candidate) {
        assert_eq!(candidate.short(6 * GB), None);
    }

    #[rstest]
    #[case::with_runs(8 * GB, "this computer has 2 GB free and the flow needs 6 GB (8 GB of its 16 GB reserved by unfinished runs)")]
    #[case::without_runs(0, "this computer has 2 GB free and the flow needs 6 GB")]
    fn is_a_sentence_about_the_computer(#[case] reserved: u64, #[case] said: &str) {
        let short = holding(2 * GB, reserved).short(6 * GB).expect("no room");

        assert_eq!(short.sentence(HERE), said);
    }

    #[rstest]
    #[case::without_runs((0, 0), "needs 6 GB, 2.1 GB free here")]
    #[case::with_one((4 * GB, 1), "needs 6 GB, 2.1 GB free here (4 GB reserved by 1 run)")]
    #[case::with_two((8 * GB, 2), "needs 6 GB, 2.1 GB free here (8 GB reserved by 2 runs)")]
    fn is_a_line_in_the_dialog(#[case] runs: (u64, usize), #[case] line: &str) {
        let short = holding(2 * GB + GB / 10, 0).short(6 * GB).expect("no room");

        assert_eq!(short.here(runs), line);
    }

    #[rstest]
    #[case::as_it_is_shown("this computer", true)]
    #[case::in_any_case(" This Computer ", true)]
    #[case::a_machine("vps", false)]
    #[case::auto("auto", false)]
    fn knows_this_computer_by_its_name(#[case] machine: &str, #[case] here: bool) {
        assert_eq!(is_here(machine), here);
    }
}
