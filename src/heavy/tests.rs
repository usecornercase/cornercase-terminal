use std::time::{Duration, Instant};

use rstest::rstest;

use super::*;

pub(super) const GB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;

fn asked(client: u64, needs: u64) -> Asked {
    Asked { client, pid: 100 + i32::try_from(client).expect("small client"), needs, ..Asked::default() }
}

pub(super) fn unknown(needs: u64) -> Asked {
    Asked { needs, ..Asked::default() }
}

pub(super) fn known(needs: u64, takes: u64) -> Asked {
    Asked { needs, source: Source::Measured, takes: Some(Duration::from_secs(takes)), own: true, ..Asked::default() }
}

pub(super) fn room(available: u64) -> Reading {
    Reading { available: Some(available), memory: Level::Normal, cpu: Level::Normal }
}

fn secs(at: Instant, seconds: u64) -> Instant {
    at + Duration::from_secs(seconds)
}

pub(super) struct Line {
    pub(super) turns: Turns,
    t0: Instant,
}

impl Line {
    fn new(needs: &[u64]) -> Self {
        Self::of(needs.iter().map(|needs| unknown(*needs)).collect())
    }

    pub(super) fn of(asked: Vec<Asked>) -> Self {
        let mut line = Self { turns: Turns::default(), t0: Instant::now() };
        for asked in asked {
            line.arrive(asked, 0);
        }
        line
    }

    pub(super) fn arrive(&mut self, asked: Asked, seconds: u64) -> u64 {
        let client = self.turns.next + 1;
        let pid = 100 + i32::try_from(client).expect("small client");
        self.turns.ask(Asked { client, pid, ..asked }, self.at(seconds))
    }

    pub(super) fn end(&mut self, turn: u64) {
        let client = self.turns.get(turn).expect("a turn").asked.client;
        self.turns.leave(client);
    }

    pub(super) fn at(&self, seconds: u64) -> Instant {
        secs(self.t0, seconds)
    }

    pub(super) fn decide(&mut self, reading: Reading, seconds: u64) -> Vec<u64> {
        let now = self.at(seconds);
        self.turns.decide(&reading, now)
    }

    pub(super) fn measure(&mut self, turn: u64, used: Option<u64>, seconds: u64) {
        let now = self.at(seconds);
        self.turns.measured(turn, used, now);
    }

    pub(super) fn settle(&mut self, turn: u64, used: u64) {
        self.measure(turn, Some(used), 2);
        self.measure(turn, Some(used), 12);
    }

    pub(super) fn why(&self, turn: u64, reading: Reading, seconds: u64) -> Option<(usize, Why)> {
        self.turns.why(turn, &reading, self.at(seconds))
    }
}

mod decide {
    use super::*;

    #[test]
    fn the_first_starts_whatever_the_reading_says() {
        let mut line = Line::new(&[64 * GB]);
        let worst = Reading { available: Some(0), memory: Level::Critical, cpu: Level::Critical };
        assert_eq!(line.decide(worst, 0), vec![1]);
    }

    #[test]
    fn two_start_when_there_is_room_for_both() {
        let mut line = Line::new(&[3 * GB, 3 * GB]);
        assert_eq!(line.decide(room(8 * GB), 0), vec![1]);
        line.settle(1, GB);
        assert_eq!(line.decide(room(7 * GB), 12), vec![2]);
    }

    #[test]
    fn the_second_waits_for_room_and_starts_when_the_first_leaves() {
        let mut line = Line::new(&[3 * GB, 3 * GB]);
        line.decide(room(4 * GB), 0);
        line.settle(1, GB);
        assert_eq!(line.decide(room(4 * GB), 12), Vec::<u64>::new());
        assert_eq!(line.why(2, room(4 * GB), 12), Some((1, Why::Room { needs: 3 * GB, free: 2 * GB })));
        assert_eq!(line.turns.leave(1), Some(1));
        assert_eq!(line.decide(room(4 * GB), 13), vec![2]);
    }

    #[test]
    fn a_command_that_needs_more_than_the_computer_has_runs_alone() {
        let mut line = Line::new(&[GB, 64 * GB]);
        line.decide(room(8 * GB), 0);
        line.settle(1, GB);
        assert_eq!(line.decide(room(8 * GB), 12), Vec::<u64>::new());
        line.turns.leave(1);
        assert_eq!(line.decide(room(8 * GB), 13), vec![2]);
    }

    #[rstest]
    #[case::memory_high(Level::High, Level::Normal, Why::Pressure(Resource::Memory, Level::High))]
    #[case::cpu_critical(Level::Normal, Level::Critical, Why::Pressure(Resource::Cpu, Level::Critical))]
    #[case::both_name_the_memory(Level::Critical, Level::High, Why::Pressure(Resource::Memory, Level::Critical))]
    fn a_raised_level_holds_the_line(#[case] memory: Level, #[case] cpu: Level, #[case] expected: Why) {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.settle(1, GB);
        let reading = Reading { memory, cpu, ..room(64 * GB) };
        assert_eq!(line.decide(reading, 12), Vec::<u64>::new());
        assert_eq!(line.why(2, reading, 12), Some((1, expected)));
    }

    #[rstest]
    #[case::memory_unread(Reading { available: None, memory: Level::Normal, cpu: Level::Normal })]
    #[case::levels_unknown(Reading { available: Some(64 * GB), memory: Level::Unknown, cpu: Level::Unknown })]
    #[case::nothing_read(Reading::default())]
    fn what_cannot_be_read_holds_nobody(#[case] reading: Reading) {
        let mut line = Line::new(&[GB, GB]);
        line.decide(reading, 0);
        line.settle(1, GB);
        line.decide(reading, 12);
        assert_eq!(line.turns.waiting().count(), 0);
    }

    #[test]
    fn unread_memory_skips_the_wait_for_the_last_start() {
        let mut line = Line::new(&[GB, GB, GB]);
        assert_eq!(line.decide(Reading::default(), 0), vec![1, 2, 3]);
    }

    #[test]
    fn a_small_command_behind_a_big_one_that_does_not_fit_waits() {
        let mut line = Line::new(&[GB, 16 * GB, GB]);
        line.decide(room(8 * GB), 0);
        line.settle(1, GB);
        assert_eq!(line.decide(room(8 * GB), 12), Vec::<u64>::new());
        assert_eq!(line.why(3, room(8 * GB), 12), Some((2, Why::Behind)));
    }
}

mod arriving_together {
    use super::*;

    #[test]
    fn the_second_waits_for_what_the_first_takes() {
        let mut line = Line::new(&[3 * GB, 3 * GB]);
        assert_eq!(line.decide(room(8 * GB), 0), vec![1]);
        assert_eq!(line.why(2, room(8 * GB), 0), Some((1, Why::Settling { since: Duration::ZERO })));
        line.measure(1, Some(2 * GB), 2);
        assert_eq!(line.decide(room(3 * GB), 11), Vec::<u64>::new());
        assert_eq!(line.why(2, room(3 * GB), 11), Some((1, Why::Settling { since: Duration::from_secs(11) })));
        assert_eq!(line.decide(room(3 * GB), 12), Vec::<u64>::new());
        assert_eq!(line.why(2, room(3 * GB), 12), Some((1, Why::Room { needs: 3 * GB, free: 2 * GB })));
    }

    #[test]
    fn the_second_starts_once_the_first_settled_with_room_left() {
        let mut line = Line::new(&[3 * GB, 3 * GB]);
        line.decide(room(16 * GB), 0);
        line.measure(1, Some(2 * GB), 2);
        assert_eq!(line.decide(room(14 * GB), 11), Vec::<u64>::new());
        assert_eq!(line.decide(room(14 * GB), 12), vec![2]);
    }
}

mod settling {
    use super::*;

    fn settles_at(line: &mut Line, seconds: u64) {
        assert_eq!(line.decide(room(64 * GB), seconds - 1), Vec::<u64>::new(), "still settling at {seconds}s - 1");
        assert_eq!(line.decide(room(64 * GB), seconds), vec![2], "settled at {seconds}s");
    }

    #[test]
    fn it_settles_once_it_stops_growing() {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.measure(1, Some(GB), 2);
        line.measure(1, Some(2 * GB), 4);
        line.measure(1, Some(2 * GB), 6);
        settles_at(&mut line, 14);
    }

    #[test]
    fn one_that_grows_for_ever_lets_the_next_go_at_the_limit() {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(256 * GB), 0);
        for seconds in (2..60).step_by(2) {
            line.measure(1, Some(seconds * GB / 2), seconds);
        }
        settles_at(&mut line, SETTLE_LIMIT.as_secs());
    }

    #[test]
    fn a_tree_that_cannot_be_read_is_settled_at_once() {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.measure(1, Some(4 * GB), 1);
        line.measure(1, None, 2);
        assert_eq!(line.decide(room(64 * GB), 2), vec![2]);
    }

    #[test]
    fn a_rise_under_the_floor_does_not_count() {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.measure(1, Some(GB), 2);
        line.measure(1, Some(GB + 10 * MIB), 4);
        line.measure(1, Some(GB + 20 * MIB), 8);
        settles_at(&mut line, 12);
    }

    #[rstest]
    #[case::the_floor_exactly(GB, 64 * MIB, 12)]
    #[case::just_over_the_floor(GB, 64 * MIB + 1, 16)]
    #[case::the_share_exactly(20 * GB, GB, 12)]
    #[case::just_over_the_share(20 * GB, GB + 1, 16)]
    fn a_rise_counts_only_past_the_larger_of_the_floor_and_the_share(
        #[case] from: u64,
        #[case] rise: u64,
        #[case] settled: u64,
    ) {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.measure(1, Some(from), 2);
        line.measure(1, Some(from + rise), 6);
        settles_at(&mut line, settled);
    }

    #[test]
    fn a_measured_command_does_not_hold_the_next() {
        let mut line = Line::of(vec![known(GB, 30), unknown(GB)]);
        assert_eq!(line.decide(room(64 * GB), 0), vec![1, 2]);
    }

    #[test]
    fn a_command_not_measured_still_holds_the_line_after_a_measured_one_starts() {
        let mut line = Line::of(vec![unknown(GB), known(GB, 30), unknown(GB)]);
        assert_eq!(line.decide(room(64 * GB), 0), vec![1]);
        line.turns.start_now(2, line.at(1)).expect("starts");
        assert_eq!(line.decide(room(64 * GB), 1), Vec::<u64>::new());
        assert_eq!(line.why(3, room(64 * GB), 1), Some((1, Why::Settling { since: Duration::from_secs(1) })));
        line.settle(1, GB);
        assert_eq!(line.decide(room(64 * GB), 12), vec![3]);
    }

    #[test]
    fn a_rise_of_more_than_the_share_counts() {
        let mut line = Line::new(&[GB, GB]);
        line.decide(room(64 * GB), 0);
        line.measure(1, Some(4 * GB), 2);
        line.measure(1, Some(4 * GB + 300 * MIB), 6);
        settles_at(&mut line, 16);
    }
}

mod by_hand {
    use super::*;

    #[test]
    fn a_turn_started_now_is_the_newest_start() {
        let mut line = Line::new(&[GB, GB, GB]);
        line.decide(room(64 * GB), 0);
        line.settle(1, GB);
        assert_eq!(line.turns.start_now(3, line.at(12)), Ok(()));
        assert_eq!(line.decide(room(64 * GB), 12), Vec::<u64>::new());
        assert_eq!(line.why(2, room(64 * GB), 13), Some((1, Why::Settling { since: Duration::from_secs(1) })));
    }

    #[test]
    fn a_running_or_unknown_turn_cannot_be_started() {
        let mut line = Line::new(&[GB]);
        line.decide(room(64 * GB), 0);
        assert_eq!(line.turns.start_now(1, line.at(1)), Err(Missing::Running));
        assert_eq!(line.turns.start_now(9, line.at(1)), Err(Missing::NoTurn));
    }

    #[test]
    fn leaving_frees_a_running_place_and_moves_the_waiting_up() {
        let mut line = Line::new(&[GB, 64 * GB, GB, GB]);
        line.decide(room(8 * GB), 0);
        assert_eq!(line.turns.leave(2), Some(2));
        assert_eq!(line.why(4, room(8 * GB), 0).map(|(position, _)| position), Some(2));
        assert_eq!(line.turns.leave(1), Some(1));
        assert_eq!(line.turns.leave(1), None);
        assert_eq!(line.decide(room(8 * GB), 1), vec![3]);
    }

    #[test]
    fn running_turns_are_listed_by_start() {
        let mut line = Line::new(&[GB, GB, GB]);
        line.decide(room(64 * GB), 0);
        line.turns.start_now(3, line.at(1)).expect("starts");
        let running: Vec<u64> = line.turns.running().map(Turn::id).collect();
        let waiting: Vec<u64> = line.turns.waiting().map(Turn::id).collect();
        assert_eq!((running, waiting), (vec![1, 3], vec![2]));
    }
}

mod sampling {
    use super::*;

    #[test]
    fn nothing_is_measured_with_no_turn_running() {
        let line = Line::new(&[GB]);
        assert_eq!(line.turns.sample_every(line.at(0)), None);
    }

    #[test]
    fn it_samples_quickly_in_the_first_seconds_of_a_start() {
        let mut line = Line::new(&[GB]);
        line.decide(room(64 * GB), 0);
        assert_eq!(line.turns.sample_every(line.at(0)), Some(SAMPLE_QUICK));
        assert_eq!(line.turns.sample_every(line.at(3)), Some(SAMPLE_QUICK));
        assert_eq!(line.turns.sample_every(line.at(4)), Some(SAMPLE));
    }

    #[test]
    fn it_samples_often_while_the_newest_settles_or_someone_waits() {
        let mut line = Line::new(&[GB]);
        line.decide(room(64 * GB), 0);
        assert_eq!(line.turns.sample_every(line.at(5)), Some(SAMPLE));
        line.settle(1, GB);
        assert_eq!(line.turns.sample_every(line.at(12)), Some(SAMPLE_SETTLED));
        line.turns.ask(asked(7, GB), line.at(12));
        assert_eq!(line.turns.sample_every(line.at(12)), Some(SAMPLE));
    }
}

mod texts {
    use super::*;

    #[rstest]
    #[case::room(Why::Room { needs: 3 * GB, free: 1_288_490_189 }, 2, "2nd in line, needs 3 GB, 1.2 GB free")]
    #[case::memory(Why::Pressure(Resource::Memory, Level::High), 1, "1st in line, memory is high on this computer")]
    #[case::cpu(Why::Pressure(Resource::Cpu, Level::Critical), 1, "1st in line, cpu is critical on this computer")]
    #[case::settling(
        Why::Settling { since: Duration::from_secs(8) },
        1,
        "1st in line, the last command started 8s ago and its memory is still growing"
    )]
    #[case::behind(Why::Behind, 3, "3rd in line")]
    fn a_wait_says_why(#[case] why: Why, #[case] position: usize, #[case] expected: &str) {
        assert_eq!(why.text(position), expected);
    }

    #[rstest]
    #[case::room(Why::Room { needs: 3 * GB, free: 1_288_490_189 }, 2, "2nd in line, 1.2 GB free")]
    #[case::memory(Why::Pressure(Resource::Memory, Level::High), 1, "1st in line, memory is high on this computer")]
    #[case::settling(
        Why::Settling { since: Duration::from_secs(8) },
        1,
        "1st in line, the last command started 8s ago and its memory is still growing"
    )]
    #[case::behind(Why::Behind, 3, "3rd in line")]
    fn a_brief_wait_leaves_the_need_to_the_row(#[case] why: Why, #[case] position: usize, #[case] expected: &str) {
        assert_eq!(why.brief(position), expected);
    }

    #[rstest]
    #[case::under_a_second(Duration::from_millis(600), 1)]
    #[case::a_part_of_a_second_more(Duration::from_millis(40_100), 41)]
    #[case::whole_seconds(Duration::from_secs(40), 40)]
    fn about_rounds_a_duration_up_to_a_second_at_least(#[case] takes: Duration, #[case] seconds: u64) {
        assert_eq!(about(takes), Duration::from_secs(seconds));
    }

    #[rstest]
    #[case::seconds(8, "8s")]
    #[case::minutes(130, "2m 10s")]
    #[case::hours(3_900, "1h 5m")]
    fn a_duration_is_short(#[case] seconds: u64, #[case] expected: &str) {
        assert_eq!(lasted(Duration::from_secs(seconds)), expected);
    }
}

mod of_pane {
    use super::*;

    fn in_pane(turns: &mut Turns, client: u64, pane: Option<u64>) -> u64 {
        turns.ask(Asked { pane, ..asked(client, GB) }, Instant::now())
    }

    #[test]
    fn a_pane_s_waiting_turn_is_found() {
        let mut turns = Turns::default();
        in_pane(&mut turns, 1, Some(7));
        let waiting = in_pane(&mut turns, 2, Some(12));
        assert_eq!(turns.of_pane(12).map(Turn::id), Some(waiting));
    }

    #[test]
    fn a_pane_s_running_turn_comes_before_its_waiting_one() {
        let mut turns = Turns::default();
        in_pane(&mut turns, 1, Some(12));
        let running = in_pane(&mut turns, 2, Some(12));
        turns.start_now(running, Instant::now()).expect("starts");
        assert_eq!(turns.of_pane(12).map(Turn::id), Some(running));
    }

    #[test]
    fn another_pane_or_a_turn_with_no_pane_gives_nothing() {
        let mut turns = Turns::default();
        in_pane(&mut turns, 1, None);
        in_pane(&mut turns, 2, Some(7));
        assert!(turns.of_pane(12).is_none());
    }
}
