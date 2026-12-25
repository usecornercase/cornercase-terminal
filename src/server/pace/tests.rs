use rstest::rstest;

use super::*;

const MS: Duration = Duration::from_millis(1);

fn ms(n: u32) -> Duration {
    MS * n
}

struct Link {
    rate: usize,
    trip: Duration,
    free_at: Instant,
    answers: VecDeque<Instant>,
}

impl Link {
    fn new(rate: usize, trip: Duration, now: Instant) -> Self {
        Self { rate, trip, free_at: now, answers: VecDeque::new() }
    }

    fn carry(&mut self, bytes: usize, asks: bool, now: Instant) {
        let took = Duration::from_nanos(wide(bytes) * 1_000_000_000 / wide(self.rate));
        self.free_at = self.free_at.max(now) + took;
        if asks {
            self.answers.push_back(self.free_at + self.trip);
        }
    }

    fn queue(&self, now: Instant) -> Duration {
        self.free_at.saturating_duration_since(now)
    }
}

struct Run {
    pace: Pace,
    link: Link,
    now: Instant,
    carried: usize,
    asked: usize,
    checked: usize,
    longest: Duration,
    queued: (Duration, u32),
}

impl Run {
    fn new(rate: usize, trip: Duration) -> Self {
        let now = Instant::now();
        let link = Link::new(rate, trip, now);
        Self {
            pace: Pace::new(true, Some(trip)),
            link,
            now,
            carried: 0,
            asked: 0,
            checked: 0,
            longest: Duration::ZERO,
            queued: (Duration::ZERO, 0),
        }
    }

    fn send(&mut self, bytes: usize) {
        let marks = self.pace.marks(self.now);
        let mut asked: Vec<usize> = Vec::new();
        while let Some(at) = marks.map(|marks| marks.next(asked.last())).filter(|&at| at <= bytes) {
            asked.push(at);
        }
        let last = self.pace.sent(bytes, &asked, self.now);
        let mut start = 0;
        for &end in &asked {
            self.link.carry(end - start, true, self.now);
            start = end;
        }
        self.link.carry(bytes - start, last, self.now);
        self.asked += asked.len() + usize::from(last);
        self.carried += bytes;
    }

    fn hear(&mut self) {
        while self.link.answers.front().is_some_and(|&at| at <= self.now) {
            let at = self.link.answers.pop_front().expect("an answer");
            self.pace.shown(at);
        }
        if self.pace.check(self.now) {
            self.checked += 1;
            self.link.carry(4, true, self.now);
        }
    }

    fn flood(&mut self, time: Duration, frame: usize) {
        let until = self.now + time;
        while self.now < until {
            self.now += ms(1);
            self.hear();
            let room = self.pace.room(self.now);
            if room > 0 {
                self.send(frame.min(room));
            }
            let queue = self.link.queue(self.now);
            self.longest = self.longest.max(queue);
            self.queued = (self.queued.0 + queue, self.queued.1 + 1);
        }
    }

    fn work(&mut self, time: Duration, frame: usize, every: Duration) {
        let until = self.now + time;
        while self.now < until {
            self.now += every;
            self.hear();
            let room = self.pace.room(self.now);
            if room > 0 {
                self.send(frame.min(room));
            }
        }
    }

    fn average(&self) -> Duration {
        self.queued.0 / self.queued.1
    }

    fn start_over(&mut self) {
        (self.carried, self.longest, self.queued) = (0, Duration::ZERO, (Duration::ZERO, 0));
    }

    fn rest(&mut self) {
        while !self.link.answers.is_empty() {
            self.now += ms(1);
            self.hear();
        }
    }

    fn settled(rate: usize, trip: Duration, frame: usize) -> Self {
        let mut run = Self::new(rate, trip);
        run.flood(Duration::from_secs(5), frame);
        run.start_over();
        run
    }
}

#[rstest]
#[case::a_phone_far_away(20 * 1024, ms(300))]
#[case::a_slow_link(50 * 1024, ms(150))]
#[case::a_middling_one(125 * 1024, ms(80))]
#[case::slow_and_near(30 * 1024, ms(10))]
fn a_flood_never_queues_for_long_and_still_uses_the_link(#[case] rate: usize, #[case] trip: Duration) {
    let mut run = Run::settled(rate, trip, 12 * 1024);

    run.flood(Duration::from_secs(30), 12 * 1024);

    assert!(run.average() <= ms(80), "queued {:?} on average", run.average());
    assert!(run.longest <= trip + ms(120), "queued {:?}", run.longest);
    assert!(run.carried >= rate * 30 * 3 / 4, "carried {} of {}", run.carried, rate * 30);
}

#[test]
fn a_link_more_than_a_second_away_is_used_too_and_seldom_emptied_to_measure_it() {
    let mut run = Run::settled(50 * 1024, ms(1450), 12 * 1024);

    run.flood(Duration::from_secs(60), 12 * 1024);

    assert!(run.carried >= 50 * 1024 * 60 * 3 / 5, "carried {} of {}", run.carried, 50 * 1024 * 60);
    assert!(run.longest <= ms(1450) + ms(120), "queued {:?}", run.longest);
    assert!(run.checked <= 5, "asked alone {} times", run.checked);
}

#[rstest]
#[case::a_few_words_at_a_time(400, ms(33))]
#[case::some_lines_at_a_time(1500, ms(100))]
fn a_key_finds_room_at_any_moment_of_an_agent_s_work(#[case] frame: usize, #[case] every: Duration) {
    let mut run = Run::new(50 * 1024, ms(150));

    for moment in 0..600 {
        run.work(every, frame, every);

        assert!(run.pace.room(run.now) > 0, "no room at {moment}");
    }
}

#[test]
fn a_flood_after_a_minute_of_an_agent_queues_no_longer_than_the_first_one() {
    let mut run = Run::new(50 * 1024, ms(150));
    run.work(Duration::from_secs(60), 1500, ms(100));
    run.start_over();

    run.flood(Duration::from_secs(5), 12 * 1024);

    assert!(run.longest <= ms(330), "queued {:?}", run.longest);
    assert!(run.carried >= 50 * 1024 * 5 / 2, "carried {}", run.carried);
}

#[test]
fn the_first_frames_on_a_slow_link_drain_within_a_second() {
    let mut run = Run::new(50 * 1024, ms(150));

    run.flood(Duration::from_secs(5), 12 * 1024);

    assert!(run.longest <= ms(400), "queued {:?}", run.longest);
}

#[rstest]
#[case::this_computer(200 * 1024 * 1024, Duration::from_micros(300))]
#[case::the_local_network(20 * 1024 * 1024, ms(2))]
#[case::a_good_connection(4 * 1024 * 1024, ms(30))]
fn a_fast_link_is_not_held_back(#[case] rate: usize, #[case] trip: Duration) {
    let mut run = Run::settled(rate, trip, 12 * 1024);
    let mut held = 0;
    run.rest();

    for _ in 0..600 {
        run.now += ms(16);
        run.hear();
        held += usize::from(run.pace.room(run.now) < 12 * 1024);
        run.send(12 * 1024);
    }

    assert_eq!(held, 0);
}

#[test]
fn a_link_that_slows_down_is_noticed_and_one_that_recovers_too() {
    let mut run = Run::settled(4 * 1024 * 1024, ms(40), 12 * 1024);
    run.link.rate = 30 * 1024;
    run.flood(Duration::from_secs(5), 12 * 1024);
    run.start_over();
    run.flood(Duration::from_secs(5), 12 * 1024);
    let slow = run.average();
    run.link.rate = 4 * 1024 * 1024;
    run.flood(Duration::from_secs(5), 12 * 1024);
    run.start_over();
    run.flood(Duration::from_secs(1), 12 * 1024);

    assert!(slow <= ms(80), "queued {slow:?} on average");
    assert!(run.carried >= 512 * 1024, "carried {}", run.carried);
}

#[test]
fn a_link_that_moves_further_away_is_measured_again() {
    let mut run = Run::settled(50 * 1024, ms(40), 12 * 1024);
    run.link.trip = ms(300);
    run.flood(Duration::from_secs(20), 12 * 1024);
    run.start_over();

    run.flood(Duration::from_secs(20), 12 * 1024);

    assert!(run.carried >= 50 * 1024 * 20 * 3 / 4, "carried {}", run.carried);
}

mod asking {
    use super::*;

    #[test]
    fn a_terminal_that_does_not_answer_is_never_asked_nor_held_back() {
        let (mut pace, now) = (Pace::new(false, None), Instant::now());

        assert!(!pace.sent(1024 * 1024, &[], now));
        assert_eq!(pace.marks(now), None);
        assert_eq!(pace.room(now), usize::MAX);
    }

    #[test]
    fn an_answer_nobody_waited_for_says_that_it_does() {
        let (mut pace, now) = (Pace::new(false, None), Instant::now());

        pace.shown(now);

        assert!(pace.sent(32 * 1024, &[], now));
    }

    fn words(run: &mut Run, time: Duration) {
        run.work(time, 150, ms(50));
    }

    #[test]
    fn the_first_screen_and_an_agent_s_words_go_without_a_question() {
        let mut run = Run::new(50 * 1024, ms(150));
        run.send(6 * 1024);

        words(&mut run, Duration::from_secs(7));

        assert_eq!(run.asked, 0);
    }

    #[test]
    fn an_agent_nobody_types_to_is_checked_less_and_less_often() {
        let mut run = Run::new(50 * 1024, ms(150));

        words(&mut run, Duration::from_secs(120));

        assert!((2..=5).contains(&run.asked), "asked {} times", run.asked);
    }

    #[test]
    fn while_the_person_types_it_is_checked_every_other_second() {
        let mut run = Run::new(50 * 1024, ms(150));

        for _ in 0..5 * 20 {
            run.pace.used(run.now);
            words(&mut run, ms(200));
        }

        assert!((8..=11).contains(&run.asked), "asked {} times", run.asked);
    }

    #[test]
    fn what_comes_at_once_is_asked_about_before_it_can_queue() {
        let mut run = Run::new(50 * 1024, ms(150));

        run.send(6 * 1024);
        let first = run.asked;
        run.send(6 * 1024);

        assert_eq!(first, 0);
        assert!(run.asked > 0);
    }

    #[test]
    fn a_window_that_shrinks_under_what_it_was_not_asked_about_opens_again_by_itself() {
        let mut run = Run::new(3 * 1024, ms(150));
        run.send(8 * 1024);
        run.now += ms(1);
        run.send(3 * 1024);
        while !run.link.answers.is_empty() {
            run.now += ms(1);
            run.hear();
            if run.pace.room(run.now) > 2 * 1024 {
                run.send(1024);
            }
        }

        let wake = run.pace.wake(run.now);

        assert!(run.pace.room(run.now + wake) > 0, "still no room after {wake:?}");
    }

    #[test]
    fn a_link_too_slow_for_the_spinner_is_found_out() {
        let mut run = Run::new(2 * 1024, ms(150));
        run.send(1024);
        let mut longest = Duration::ZERO;

        run.work(Duration::from_secs(20), 200, ms(50));
        for _ in 0..20 * 40 {
            run.work(ms(50), 200, ms(50));
            longest = longest.max(run.link.queue(run.now));
        }

        assert!(longest <= Duration::from_secs(2), "queued {longest:?}");
    }
}

mod silence {
    use super::*;

    fn silent(run: &mut Run, time: Duration) {
        let until = run.now + time;
        while run.now < until {
            run.now += ms(10);
            let room = run.pace.room(run.now);
            if room > 0 {
                run.pace.sent(room.min(4096), &[], run.now);
                run.carried += room.min(4096);
            }
        }
    }

    #[test]
    fn a_link_that_stalls_gets_little_until_it_answers_again() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        run.link.answers.clear();

        silent(&mut run, Duration::from_secs(60));

        assert!((1..=64 * 1024).contains(&run.carried), "carried {}", run.carried);
    }

    #[test]
    fn it_wakes_by_itself_when_an_answer_is_lost() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        run.link.answers.clear();
        while run.pace.room(run.now) > 0 {
            run.pace.sent(1024, &[], run.now);
        }

        let wake = run.pace.wake(run.now);

        assert!(wake <= Duration::from_secs(2), "{wake:?}");
        assert!(run.pace.room(run.now + wake) > 0);
    }

    #[test]
    fn a_terminal_that_types_and_never_answers_is_not_asked_again() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        run.link.answers.clear();
        silent(&mut run, Duration::from_secs(5));
        run.pace.used(run.now);
        let early = run.pace.room(run.now) == usize::MAX;

        silent(&mut run, Duration::from_secs(60));
        run.pace.used(run.now);

        assert_eq!((early, run.pace.room(run.now)), (false, usize::MAX));
    }

    fn stall(run: &mut Run, time: Duration) {
        run.link.free_at = run.link.free_at.max(run.now) + time;
        run.link.answers.iter_mut().for_each(|at| *at += time);
    }

    fn goes_as_before(run: &mut Run, trip: Duration) {
        run.flood(Duration::from_secs(5), 12 * 1024);
        run.start_over();
        run.flood(Duration::from_secs(10), 12 * 1024);

        assert_eq!(run.pace.base.trip().as_millis(), trip.as_millis());
        assert!(run.average() <= ms(80).max(trip / 5), "queued {:?} on average", run.average());
        assert!(run.carried >= 50 * 1024 * 10 * 3 / 5, "carried {}", run.carried);
    }

    #[rstest]
    #[case::of_three_seconds(ms(150), &[3])]
    #[case::of_twelve_seconds(ms(150), &[12])]
    #[case::twice_in_a_row(ms(150), &[6, 6])]
    #[case::on_a_link_far_away(ms(1080), &[12])]
    fn a_stall_leaves_nothing_behind_once_it_ends(#[case] trip: Duration, #[case] stalls: &[u64]) {
        let mut run = Run::settled(50 * 1024, trip, 12 * 1024);

        for time in stalls.iter().copied().map(Duration::from_secs) {
            stall(&mut run, time);
            run.flood(time + ms(60), 12 * 1024);
        }

        goes_as_before(&mut run, trip);
    }

    #[test]
    fn a_late_answer_is_not_taken_for_that_of_a_question_asked_after_it_came() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        stall(&mut run, Duration::from_secs(20));
        run.link.answers[0] = run.now + ms(2200);

        run.work(Duration::from_secs(15), 100, ms(50));

        assert_eq!(run.pace.flights.len(), run.link.answers.len());
    }

    #[test]
    fn answers_that_start_to_come_as_a_long_wait_ends_are_all_waited_for() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        stall(&mut run, Duration::from_secs(120));
        run.flood(Duration::from_secs(70), 12 * 1024);
        let first = run.now + run.pace.wake(run.now).saturating_sub(ms(10));
        for (at, n) in run.link.answers.iter_mut().zip(0..) {
            *at = first + ms(30) * n;
        }

        run.flood(first + ms(20) - run.now, 12 * 1024);

        assert_eq!(run.pace.flights.len(), run.link.answers.len());
    }

    #[test]
    fn after_a_silence_a_frame_holds_no_question_until_one_is_answered() {
        let (mut pace, now) = (Pace::new(true, Some(ms(150))), Instant::now());
        pace.sent(8 * 1024, &[], now);
        let later = now + LOST;

        let when_it_ends = pace.marks(later);
        pace.sent(100, &[], later);

        assert_eq!([when_it_ends, pace.marks(later)], [None, None]);
    }

    #[test]
    fn a_terminal_no_longer_asked_goes_as_before_once_it_answers() {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        stall(&mut run, Duration::from_secs(60));
        run.work(Duration::from_secs(50), 100, ms(50));
        run.pace.used(run.now);
        let asked = run.pace.room(run.now) < usize::MAX;

        while run.pace.room(run.now) == usize::MAX {
            run.work(ms(10), 10, ms(10));
        }

        assert!(!asked);
        goes_as_before(&mut run, ms(150));
    }

    #[rstest]
    #[case::one(1)]
    #[case::three(3)]
    fn answers_that_never_come_are_not_waited_for_for_ever(#[case] lost: usize) {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        run.link.answers.drain(..lost);
        run.flood(Duration::from_secs(12), 12 * 1024);
        run.start_over();

        run.flood(Duration::from_secs(10), 12 * 1024);

        assert!(run.carried >= 50 * 1024 * 10 * 3 / 4, "carried {}", run.carried);
    }

    #[test]
    fn nor_while_an_agent_writes_a_few_words_at_a_time() {
        let mut run = Run::settled(50 * 1024, ms(300), 12 * 1024);
        run.link.answers.drain(..3);
        run.work(Duration::from_secs(12), 150, ms(20));
        run.start_over();

        run.work(Duration::from_secs(10), 150, ms(20));

        assert!(run.carried >= 150 * 450, "carried {}", run.carried);
    }

    #[rstest]
    #[case::a_little(ms(2050))]
    #[case::a_lot(ms(4500))]
    fn a_link_that_gets_slower_than_the_wait_is_learned(#[case] trip: Duration) {
        let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
        run.link.trip = trip;

        run.flood(Duration::from_secs(24), 12 * 1024);

        assert_eq!(run.pace.base.trip().as_millis(), trip.as_millis());
    }

    #[test]
    fn one_that_was_so_from_the_start_is_learned_too() {
        let mut run = Run::new(50 * 1024, ms(2500));
        run.pace = Pace::new(true, None);

        run.flood(Duration::from_secs(20), 12 * 1024);

        assert!((2500..2600).contains(&run.pace.base.trip().as_millis()), "a trip of {:?}", run.pace.base.trip());
    }
}

#[test]
fn a_trip_no_window_can_have_measured_does_not_stop_the_loop() {
    let (mut pace, now) = (Pace::new(true, Some(Duration::MAX)), Instant::now());
    pace.sent(32 * 1024, &[16 * 1024], now);

    let (room, wakes) = (pace.room(now), pace.wake(now));
    pace.shown(now + ms(150));

    assert_eq!(room, 0);
    assert!(wakes <= LONGEST * 4, "it would wake in {wakes:?}");
    assert_eq!(pace.base.trip(), ms(150));
}

#[test]
fn a_picture_that_takes_long_to_arrive_is_not_taken_for_lost() {
    let mut run = Run::settled(50 * 1024, ms(150), 12 * 1024);
    run.rest();
    let asks = run.pace.sent(1024 * 1024, &[], run.now);
    run.link.carry(1024 * 1024, asks, run.now);
    let arrives = run.link.queue(run.now) + ms(150);

    let wake = run.pace.wake(run.now);

    assert!(wake > arrives, "looks again after {wake:?}, but it takes {arrives:?}");
    assert_eq!(run.pace.room(run.now + arrives.saturating_sub(ms(1))), 0);
}
