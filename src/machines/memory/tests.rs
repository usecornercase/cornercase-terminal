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
        pressure: PressureInfo::default(),
    }
}

fn here(available: u64) -> Candidate {
    Candidate::here(Some(Memory { total: 32 * GB, available }), Taken::default())
}

fn best(name: Option<&str>, free: u64) -> Best {
    Best { name: name.map(String::from), free, pressure: PressureInfo::default() }
}

fn fits(name: Option<&str>, free: u64) -> Picked {
    Picked::Fits(best(name, free))
}

fn pressed(candidate: Candidate, memory: Level, cpu: Level) -> Candidate {
    candidate.under(PressureInfo { memory, cpu })
}

fn calm(name: Option<&str>, free: u64, memory: Level, cpu: Level) -> Picked {
    Picked::Fits(Best { pressure: PressureInfo { memory, cpu }, ..best(name, free) })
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
            Picked::Nowhere { needs: 5 * GB, best: Some(best(Some("torre"), GB)), left: vec![] }
        );
    }

    #[test]
    fn a_stale_reading_is_left_out() {
        let candidates = [here(GB), there("torre", 30 * GB, 61)];

        assert_eq!(
            pick(6 * GB, &candidates),
            Picked::Nowhere { needs: 6 * GB, best: Some(best(None, GB)), left: vec![("torre".into(), Left::Stale)] }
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
            Picked::Nowhere { needs: 2 * GB, best: Some(best(None, GB)), left: vec![("torre".into(), why)] }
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

mod picking_by_pressure {
    use super::*;

    use Level::{Critical, High, Normal, Unknown};

    #[test]
    fn a_calm_machine_with_less_room_wins_over_a_busy_one() {
        let candidates = [pressed(here(6 * GB), Normal, Normal), pressed(there("vps", 11 * GB, 5), Normal, High)];

        assert_eq!(pick(4 * GB, &candidates), calm(None, 6 * GB, Normal, Normal));
    }

    #[rstest]
    #[case::cpu_high_before_memory_high((Normal, High), (High, Normal), "a")]
    #[case::the_same_pressure_by_room((Normal, High), (Normal, High), "b")]
    #[case::unknown_and_normal_by_room((Unknown, Unknown), (Normal, Normal), "b")]
    #[case::unknown_before_high((Unknown, Unknown), (Normal, High), "a")]
    fn orders_by_memory_then_cpu_then_room(#[case] a: (Level, Level), #[case] b: (Level, Level), #[case] winner: &str) {
        let candidates = [pressed(there("a", 6 * GB, 5), a.0, a.1), pressed(there("b", 9 * GB, 5), b.0, b.1)];

        let Picked::Fits(best) = pick(4 * GB, &candidates) else { panic!("nothing fits") };
        assert_eq!(best.label(), winner);
    }

    #[test]
    fn a_busy_machine_that_fits_wins_over_a_calm_one_that_does_not() {
        let candidates = [pressed(here(2 * GB), Normal, Normal), pressed(there("vps", 11 * GB, 5), High, High)];

        assert_eq!(pick(4 * GB, &candidates), calm(Some("vps"), 11 * GB, High, High));
    }

    #[rstest]
    #[case::cpu((Normal, Critical), Resource::Cpu)]
    #[case::memory((Critical, Normal), Resource::Memory)]
    #[case::both((Critical, Critical), Resource::Memory)]
    #[case::memory_high_and_cpu_critical((High, Critical), Resource::Cpu)]
    fn a_critical_computer_is_left_out(#[case] levels: (Level, Level), #[case] resource: Resource) {
        let candidates = [here(6 * GB), pressed(there("vps", 11 * GB, 5), levels.0, levels.1)];

        assert_eq!(pick(4 * GB, &candidates), fits(None, 6 * GB));
        assert_eq!(
            pick(8 * GB, &candidates),
            Picked::Nowhere {
                needs: 8 * GB,
                best: Some(best(None, 6 * GB)),
                left: vec![("vps".into(), Left::Critical(resource))]
            }
        );
    }

    #[test]
    fn a_critical_computer_alone_leaves_no_best() {
        let picked = pick(4 * GB, &[pressed(here(16 * GB), Normal, Critical)]);

        assert_eq!(
            picked,
            Picked::Nowhere { needs: 4 * GB, best: None, left: vec![(HERE.into(), Left::Critical(Resource::Cpu))] }
        );
        assert!(!picked.unread());
        assert_eq!(picked.pressed(), vec![(HERE.to_string(), Resource::Cpu)]);
    }

    #[rstest]
    #[case::unreachable(Candidate { left: Some(Left::Unreachable), ..there("vps", 11 * GB, 5) }, Left::Unreachable)]
    #[case::stale(there("vps", 11 * GB, 61), Left::Stale)]
    #[case::unknown_memory(Candidate { memory: None, ..there("vps", 0, 5) }, Left::Critical(Resource::Cpu))]
    fn a_reason_to_leave_it_out_comes_before_its_pressure(#[case] candidate: Candidate, #[case] why: Left) {
        let picked = pick(4 * GB, &[pressed(candidate, Normal, Critical)]);

        assert_eq!(picked, Picked::Nowhere { needs: 4 * GB, best: None, left: vec![("vps".into(), why)] });
    }

    #[rstest]
    #[case::unread(vec![("vps".into(), Left::Unknown)], true)]
    #[case::critical(vec![("vps".into(), Left::Critical(Resource::Cpu))], false)]
    #[case::nothing(vec![], false)]
    fn knows_when_nothing_could_be_read(#[case] left: Vec<(String, Left)>, #[case] unread: bool) {
        assert_eq!(Picked::Nowhere { needs: GB, best: None, left }.unread(), unread);
    }

    #[test]
    fn a_fit_is_never_unread_nor_pressed() {
        assert!(!fits(None, GB).unread());
        assert_eq!(fits(None, GB).pressed(), []);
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
        let chosen = best(None, GB * 113 / 10);

        assert_eq!(chosen.chose(6 * GB), "auto → this computer (11.3 GB free, needs 6 GB)");
    }

    #[test]
    fn a_wait_names_the_best_and_what_is_left_out() {
        let picked = Picked::Nowhere {
            needs: 6 * GB,
            best: Some(best(Some("torre"), GB * 41 / 10)),
            left: vec![("mac".into(), Left::Unreachable), ("pi".into(), Left::NoProject)],
        };

        assert_eq!(picked.why("web-shop"), "needs 6 GB · best: torre 4.1 GB · mac unreachable · pi has no web-shop");
        assert_eq!(picked.refusal("web-shop"), "no machine has 6 GB free (best: torre, 4.1 GB)");
    }

    #[rstest]
    #[case::cpu_known(Level::Normal, Level::Normal, "auto → vps (11 GB free, cpu normal)")]
    #[case::both_raised(Level::High, Level::High, "auto → vps (11 GB free, memory high, cpu high)")]
    #[case::cpu_unknown(Level::Normal, Level::Unknown, "auto → vps (11 GB free)")]
    #[case::an_older_machine(Level::Unknown, Level::Unknown, "auto → vps (11 GB free)")]
    fn a_fit_names_its_raised_memory_and_its_cpu(#[case] memory: Level, #[case] cpu: Level, #[case] said: &str) {
        assert_eq!(calm(Some("vps"), 11 * GB, memory, cpu).why("web-shop"), said);
    }

    #[test]
    fn a_choice_in_a_dialog_says_the_levels_last() {
        let chosen =
            Best { pressure: PressureInfo { memory: Level::Normal, cpu: Level::Normal }, ..best(Some("vps"), 11 * GB) };

        assert_eq!(chosen.chose(4 * GB), "auto → vps (11 GB free, needs 4 GB, cpu normal)");
    }

    #[test]
    fn a_wait_names_the_computers_left_out_for_pressure() {
        let picked = Picked::Nowhere {
            needs: 6 * GB,
            best: Some(best(Some("mac"), GB * 41 / 10)),
            left: vec![
                ("vps".into(), Left::Critical(Resource::Cpu)),
                ("pi".into(), Left::Unreachable),
                (HERE.into(), Left::Critical(Resource::Memory)),
            ],
        };

        assert_eq!(
            picked.why("web-shop"),
            "needs 6 GB · best: mac 4.1 GB · vps cpu critical · pi unreachable · this computer memory critical"
        );
        assert_eq!(
            picked.refusal("web-shop"),
            "no machine has 6 GB free (best: mac, 4.1 GB) · vps cpu critical · this computer memory critical"
        );
    }

    #[test]
    fn a_refusal_with_no_candidate_names_the_pressure() {
        let picked =
            Picked::Nowhere { needs: 6 * GB, best: None, left: vec![("vps".into(), Left::Critical(Resource::Cpu))] };

        assert_eq!(picked.refusal("web-shop"), "no machine has 6 GB free: needs 6 GB · vps cpu critical");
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

    #[test]
    fn a_critical_machine_is_still_checked_for_room() {
        let critical = |available| pressed(named(available, Taken::default()), Level::Critical, Level::Critical);

        assert_eq!(critical(20 * GB).verdict(5 * GB), Verdict::Fits);
        assert!(matches!(critical(2 * GB).verdict(5 * GB), Verdict::Short(_)));
    }

    #[rstest]
    #[case::cpu_critical(Level::Normal, Level::Critical, Some("vps's cpu is critical; the flow starts there anyway"))]
    #[case::memory_critical(
        Level::Critical,
        Level::High,
        Some("vps's memory is critical; the flow starts there anyway")
    )]
    #[case::high(Level::High, Level::High, None)]
    #[case::unknown(Level::Unknown, Level::Unknown, None)]
    fn warns_only_of_a_critical_machine(#[case] memory: Level, #[case] cpu: Level, #[case] warning: Option<&str>) {
        let candidate = pressed(named(20 * GB, Taken::default()), memory, cpu);

        assert_eq!(candidate.warning().as_deref(), warning);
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

    #[test]
    fn is_said_of_a_critical_computer() {
        let critical = holding(2 * GB, 0).under(PressureInfo { memory: Level::Critical, cpu: Level::Critical });

        assert_eq!(critical.short(6 * GB).map(|short| short.free), Some(2 * GB));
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
