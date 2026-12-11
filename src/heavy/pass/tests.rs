use rstest::rstest;

use super::*;
use crate::heavy::learned::Source;
use crate::heavy::tests::{GB, Line, known, room, unknown};

const AVAILABLE: u64 = 8 * GB;

fn similar(needs: u64, takes: u64) -> Asked {
    Asked { source: Source::Similar, own: false, ..known(needs, takes) }
}

fn late(line: &Line, turn: u64) -> Duration {
    line.turns.get(turn).expect("the turn").held.late
}

mod going_ahead {
    use super::*;

    fn long_runs_and_another_waits() -> Line {
        let mut line = Line::of(vec![known(4 * GB, 100), unknown(6 * GB)]);
        assert_eq!(line.decide(room(AVAILABLE), 0), vec![1]);
        line
    }

    fn the_second_starts_when_the_long_one_ends(with_short: bool) {
        let mut line = long_runs_and_another_waits();
        if with_short {
            let short = line.arrive(known(GB, 5), 10);
            assert_eq!(line.decide(room(AVAILABLE), 10), vec![short]);
            assert_eq!(line.decide(room(AVAILABLE), 15), Vec::<u64>::new());
            line.end(short);
        }
        for second in (20..100).step_by(10) {
            assert_eq!(line.decide(room(AVAILABLE), second), Vec::<u64>::new(), "{second}");
        }
        line.end(1);
        assert_eq!(line.decide(room(AVAILABLE), 100), vec![2]);
    }

    #[test]
    fn a_short_command_goes_ahead_and_the_waiting_one_starts_when_it_would_have() {
        the_second_starts_when_the_long_one_ends(false);
        the_second_starts_when_the_long_one_ends(true);
    }

    #[rstest]
    #[case::figures_of_a_similar_command(similar(GB, 5))]
    #[case::it_does_not_fit(known(5 * GB, 5))]
    #[case::it_ends_after_the_first_in_line_can_start_and_leaves_no_room(known(3 * GB, 200))]
    fn a_command_does_not_go_ahead(#[case] asked: Asked) {
        let mut line = long_runs_and_another_waits();
        line.arrive(asked, 10);
        assert_eq!(line.decide(room(AVAILABLE), 10), Vec::<u64>::new());
    }

    #[test]
    fn a_command_that_leaves_room_goes_ahead_though_it_ends_later() {
        let mut line = long_runs_and_another_waits();
        let after = line.arrive(known(GB, 200), 10);
        assert_eq!(line.decide(room(AVAILABLE), 10), vec![after]);
    }

    #[test]
    fn a_command_with_its_memory_given_that_goes_ahead_never_holds_the_first_in_line_to_settle() {
        let mut line = long_runs_and_another_waits();
        let given = line.arrive(Asked { source: Source::Given, ..known(GB, 200) }, 95);
        assert_eq!(line.decide(room(AVAILABLE), 95), vec![given]);
        line.end(1);
        assert_eq!(line.decide(room(AVAILABLE), 100), vec![2]);
    }

    #[rstest]
    #[case::ten_seconds(10, true)]
    #[case::eleven_seconds(11, false)]
    fn when_what_runs_has_no_known_end_only_a_short_command_goes_ahead(#[case] takes: u64, #[case] goes: bool) {
        let mut line = Line::of(vec![unknown(4 * GB), unknown(6 * GB)]);
        line.decide(room(AVAILABLE), 0);
        line.settle(1, GB);
        let short = line.arrive(known(GB, takes), 12);
        let expected = if goes { vec![short] } else { Vec::new() };
        assert_eq!(line.decide(room(AVAILABLE), 12), expected);
    }

    #[rstest]
    #[case::memory_high(Level::High, Level::Normal)]
    #[case::memory_critical(Level::Critical, Level::Normal)]
    #[case::cpu_critical(Level::Normal, Level::Critical)]
    fn under_pressure_nobody_goes_ahead(#[case] memory: Level, #[case] cpu: Level) {
        let mut line = long_runs_and_another_waits();
        line.arrive(known(GB, 5), 10);
        let reading = Reading { memory, cpu, ..room(AVAILABLE) };
        assert_eq!(line.decide(reading, 10), Vec::<u64>::new());
    }

    fn busy_cpu() -> Reading {
        Reading { cpu: Level::High, ..room(64 * GB) }
    }

    #[test]
    fn a_busy_cpu_holds_no_short_command_first_in_line() {
        let mut line = Line::of(vec![known(GB, 100), known(GB, 5)]);
        assert_eq!(line.decide(busy_cpu(), 0), vec![1, 2]);
    }

    #[test]
    fn a_busy_cpu_lets_nobody_go_ahead_while_the_newest_start_settles() {
        let mut line = Line::of(vec![unknown(GB), unknown(GB)]);
        assert_eq!(line.decide(busy_cpu(), 0), vec![1]);
        let short = line.arrive(known(GB, 5), 1);
        assert_eq!(line.decide(busy_cpu(), 1), Vec::<u64>::new());
        line.settle(1, GB);
        assert_eq!(line.decide(busy_cpu(), 12), vec![short]);
    }

    #[rstest]
    #[case::short(5, true)]
    #[case::long(30, false)]
    fn a_busy_cpu_lets_only_a_short_command_go_ahead_of_a_long_one(#[case] takes: u64, #[case] goes: bool) {
        let mut line = Line::of(vec![known(GB, 100), unknown(GB)]);
        assert_eq!(line.decide(busy_cpu(), 0), vec![1]);
        let behind = line.arrive(known(GB, takes), 1);
        let expected = if goes { vec![behind] } else { Vec::new() };
        assert_eq!(line.decide(busy_cpu(), 1), expected);
    }
}

mod the_limit {
    use super::*;

    const HEAD: u64 = 2;
    const RUNS_FOR: u64 = 8;
    const EVERY: u64 = 6;

    fn wrong_guesses() -> (Line, Vec<(u64, u64)>) {
        let mut line = Line::of(vec![known(2 * GB, 5), unknown(7 * GB)]);
        assert_eq!(line.decide(room(AVAILABLE), 0), vec![1]);
        (line, vec![(1, RUNS_FOR)])
    }

    #[test]
    fn short_commands_that_run_long_delay_the_first_in_line_by_the_limit_at_most() {
        let (mut line, mut running) = wrong_guesses();
        let mut last_passed = 0;
        for second in 1..200 {
            for (turn, _) in running.iter().filter(|(_, ends)| *ends == second) {
                line.end(*turn);
            }
            running.retain(|(_, ends)| *ends != second);
            if second % EVERY == 0 {
                line.arrive(known(2 * GB, 5), second);
            }
            let started = line.decide(room(AVAILABLE), second);
            if started.contains(&HEAD) {
                assert!(late(&line, HEAD) <= PASS_LIMIT + Duration::from_secs(EVERY), "{:?}", late(&line, HEAD));
                assert_eq!(second, last_passed + RUNS_FOR, "the first in line starts once the last one ends");
                return;
            }
            for turn in started {
                assert!(late(&line, HEAD) < PASS_LIMIT, "{turn} went ahead at {second}s");
                last_passed = second;
                running.push((turn, second + RUNS_FOR));
            }
        }
        panic!("the first in line never started");
    }

    #[test]
    fn guesses_that_hold_never_use_the_limit_up() {
        let mut line = Line::of(vec![known(4 * GB, 100), unknown(6 * GB)]);
        line.decide(room(AVAILABLE), 0);
        for second in (10..95).step_by(EVERY.try_into().expect("small")) {
            let short = line.arrive(known(GB, 5), second);
            assert_eq!(line.decide(room(AVAILABLE), second), vec![short], "{second}");
            line.end(short);
            line.decide(room(AVAILABLE), second + 5);
        }
        assert_eq!(late(&line, 2), Duration::ZERO);
        line.end(1);
        assert_eq!(line.decide(room(AVAILABLE), 100), vec![2]);
    }

    #[test]
    fn counting_twice_at_one_instant_adds_nothing() {
        let (mut line, _) = wrong_guesses();
        let passer = line.arrive(known(2 * GB, 5), 6);
        assert_eq!(line.decide(room(AVAILABLE), 6), vec![passer]);
        line.end(1);
        let why = Why::Room { needs: 7 * GB, free: 6 * GB };
        line.turns.count_late(why, line.at(8));
        line.turns.count_late(why, line.at(10));
        line.turns.count_late(why, line.at(10));
        assert_eq!(late(&line, HEAD), Duration::from_secs(2));
    }

    #[test]
    fn the_time_up_to_a_passer_s_end_counts_though_it_ends_between_two_decisions() {
        let (mut line, _) = wrong_guesses();
        let passer = line.arrive(known(2 * GB, 5), 6);
        assert_eq!(line.decide(room(AVAILABLE), 6), vec![passer]);
        line.end(1);
        let why = Why::Room { needs: 7 * GB, free: 6 * GB };
        line.turns.count_late(why, line.at(8));

        line.end(passer);
        line.turns.count_late(why, line.at(13));

        assert_eq!(late(&line, HEAD), Duration::from_secs(5));
    }
}
