use std::time::{Duration, Instant};

use rstest::rstest;

use super::*;

const GB: u64 = 1 << 30;

fn room(available_percent: u64, commit: Option<(u64, u64)>, low: bool, paging: Option<f64>) -> MemorySignal {
    MemorySignal::Room(Room { total: 100 * GB, available: available_percent * GB, commit, low, paging })
}

mod classify {
    use super::*;

    fn mac(level: KernelLevel, swapins_mib: f64, decompressions_mib: f64) -> MemorySignal {
        MemorySignal::Kernel { level, swapins: swapins_mib * MIB, decompressions: decompressions_mib * MIB }
    }

    #[rstest]
    #[case::memory_at_rest(MemorySignal::Stall { some10: 0.0, full10: 0.0 }, Level::Normal)]
    #[case::memory_some_twelve(MemorySignal::Stall { some10: 12.0, full10: 2.0 }, Level::High)]
    #[case::memory_full_fifteen(MemorySignal::Stall { some10: 30.0, full10: 15.0 }, Level::Critical)]
    #[case::mac_warning_alone_is_normal(
        MemorySignal::Kernel { level: KernelLevel::Warning, swapins: 0.0, decompressions: 0.0 },
        Level::Normal
    )]
    #[case::mac_warning_and_swapins(
        MemorySignal::Kernel { level: KernelLevel::Warning, swapins: 10.0 * MIB, decompressions: 0.0 },
        Level::High
    )]
    #[case::mac_warning_and_heavy_decompression(
        MemorySignal::Kernel { level: KernelLevel::Warning, swapins: 0.0, decompressions: 300.0 * MIB },
        Level::High
    )]
    #[case::mac_heavy_swapins(
        MemorySignal::Kernel { level: KernelLevel::Warning, swapins: 40.0 * MIB, decompressions: 0.0 },
        Level::Critical
    )]
    #[case::mac_recorded_warning_held_at_rest(mac(KernelLevel::Warning, 0.4, 28.0), Level::Normal)]
    #[case::mac_recorded_programs_paging_back_in(mac(KernelLevel::Warning, 3.0, 28.0), Level::Normal)]
    #[case::mac_recorded_decompressions_at_warning(mac(KernelLevel::Warning, 0.4, 83.0), Level::Normal)]
    #[case::mac_recorded_filling_memory(mac(KernelLevel::Warning, 2.3, 60.0), Level::Normal)]
    #[case::mac_recorded_thrashing(mac(KernelLevel::Warning, 190.0, 230.0), Level::Critical)]
    #[case::mac_recorded_build(mac(KernelLevel::Normal, 17.0, 650.0), Level::Normal)]
    #[case::mac_recorded_compressor_thrashing(mac(KernelLevel::Normal, 0.0, 3_800.0), Level::Normal)]
    #[case::mac_kernel_critical(
        MemorySignal::Kernel { level: KernelLevel::Critical, swapins: 0.0, decompressions: 0.0 },
        Level::Critical
    )]
    #[case::mac_normal_with_swapins(
        MemorySignal::Kernel { level: KernelLevel::Normal, swapins: 50.0 * MIB, decompressions: 500.0 * MIB },
        Level::Normal
    )]
    #[case::full_file_cache(room(40, None, false, None), Level::Normal)]
    #[case::available_under_ten(room(8, None, false, None), Level::High)]
    #[case::available_under_five(room(4, None, false, None), Level::Critical)]
    #[case::commit_near_limit(room(40, Some((91, 100)), false, None), Level::High)]
    #[case::commit_at_limit(room(40, Some((96, 100)), false, None), Level::Critical)]
    #[case::low_memory_notification(room(40, None, true, None), Level::Critical)]
    #[case::paging_with_little_room(room(20, None, false, Some(10.0 * MIB)), Level::High)]
    #[case::paging_with_room_to_spare(room(40, None, false, Some(10.0 * MIB)), Level::Normal)]
    fn memory(#[case] signal: MemorySignal, #[case] level: Level) {
        assert_eq!(classify_memory(&signal), level);
    }

    #[rstest]
    #[case::all_cores_busy_nothing_waiting_with_psi(CpuSignal::Stall { some10: 4.7 }, Level::Normal)]
    #[case::all_cores_busy_nothing_waiting(CpuSignal::Queue { busy: 1.0, waiting: 0.0 }, Level::Normal)]
    #[case::load_with_idle_cpus(CpuSignal::Queue { busy: 0.2, waiting: 3.0 }, Level::Normal)]
    #[case::eight_loops_on_four_cores(CpuSignal::Stall { some10: 57.0 }, Level::High)]
    #[case::saturated(CpuSignal::Stall { some10: 95.0 }, Level::Critical)]
    #[case::queue_as_long_as_the_cores(CpuSignal::Queue { busy: 0.92, waiting: 1.2 }, Level::High)]
    #[case::queue_twice_the_cores(CpuSignal::Queue { busy: 0.97, waiting: 2.1 }, Level::Critical)]
    fn cpu(#[case] signal: CpuSignal, #[case] level: Level) {
        assert_eq!(classify_cpu(&signal), level);
    }
}

mod gauge {
    use super::*;

    const N: Level = Level::Normal;
    const H: Level = Level::High;
    const C: Level = Level::Critical;
    const U: Level = Level::Unknown;

    fn run(gauge: Gauge, steps: &[(u64, Level)]) -> Vec<(u64, Level)> {
        run_in(gauge, steps, Duration::from_secs(1))
    }

    fn run_in(mut gauge: Gauge, steps: &[(u64, Level)], unit: Duration) -> Vec<(u64, Level)> {
        let start = Instant::now();
        steps
            .iter()
            .map(|(at, raw)| {
                gauge.step(*raw, start + unit * u32::try_from(*at).expect("a small time"));
                (*at, gauge.shown())
            })
            .collect()
    }

    fn apart(intervals: &[u64], until: u64, raw: impl Fn(u64) -> Level) -> Vec<(u64, Level)> {
        let times = intervals.iter().cycle().scan(0, |at, interval| {
            let now = *at;
            *at += interval;
            Some(now)
        });
        times.take_while(|at| *at <= until).map(|at| (at, raw(at))).collect()
    }

    fn levels_between(shown: &[(u64, Level)], from: u64, to: u64) -> Vec<Level> {
        shown.iter().filter(|(at, _)| (from..to).contains(at)).map(|(_, level)| *level).collect()
    }

    fn every_five(from: u64, to: u64, raw: Level) -> Vec<(u64, Level)> {
        (from..=to).step_by(5).map(|second| (second, raw)).collect()
    }

    fn shown_at(shown: &[(u64, Level)], second: u64) -> Level {
        shown.iter().find(|(at, _)| *at == second).map(|(_, level)| *level).expect("a step at that second")
    }

    #[test]
    fn a_short_memory_spike_shows_nothing() {
        let steps = [every_five(0, 5, N), every_five(10, 20, H), every_five(25, 120, N)].concat();

        assert!(run(Gauge::memory(), &steps).iter().all(|(_, level)| *level == N));
    }

    #[test]
    fn memory_rises_after_twenty_seconds() {
        let shown = run(Gauge::memory(), &every_five(0, 30, H));

        assert_eq!(shown_at(&shown, 15), N);
        assert_eq!(shown_at(&shown, 20), H);
    }

    #[test]
    fn cpu_needs_sixty_seconds() {
        let shown = run(Gauge::cpu(), &every_five(0, 70, H));

        assert_eq!(shown_at(&shown, 55), N);
        assert_eq!(shown_at(&shown, 60), H);
    }

    #[rstest]
    #[case::steady_5_43_seconds(&[5_430])]
    #[case::between_5_and_5_5_seconds(&[5_000, 5_500])]
    #[case::slowed_to_11_seconds(&[11_000])]
    fn cpu_rises_when_samples_are_not_five_seconds_apart(#[case] intervals: &[u64]) {
        let late = intervals.iter().max().copied().unwrap_or_default();
        let shown = run_in(Gauge::cpu(), &apart(intervals, 90_000, |_| H), Duration::from_millis(1));

        assert!(levels_between(&shown, 0, 60_000).iter().all(|level| *level == N), "{shown:?}");
        assert!(levels_between(&shown, 60_000 + late, 90_001).iter().all(|level| *level == H), "{shown:?}");
    }

    #[rstest]
    #[case::steady_5_43_seconds(&[5_430])]
    #[case::between_5_and_5_5_seconds(&[5_000, 5_500])]
    #[case::slowed_to_11_seconds(&[11_000])]
    fn a_level_falls_when_samples_are_not_five_seconds_apart(#[case] intervals: &[u64]) {
        let late = intervals.iter().max().copied().unwrap_or_default();
        let raw = |at| if at <= 30_000 { H } else { N };
        let shown = run_in(Gauge::memory(), &apart(intervals, 180_000, raw), Duration::from_millis(1));
        let last_high = shown.iter().filter(|(at, _)| *at <= 30_000).map(|(at, _)| *at).max().unwrap_or_default();

        assert_eq!(levels_between(&shown, last_high, last_high + 1), [H], "{shown:?}");
        assert!(
            levels_between(&shown, last_high + 60_000 + late, 180_001).iter().all(|level| *level == N),
            "{shown:?}"
        );
    }

    #[test]
    fn a_mac_paging_programs_back_in_stays_normal() {
        let swapins = [0.2, 1.5, 3.0, 2.0, 2.8, 1.1, 3.0, 0.4, 8.0, 2.0, 0.6, 22.0, 0.9, 1.7, 2.5, 6.0, 2.2, 1.3, 0.3];
        let mac = |mib: f64| {
            let signal =
                MemorySignal::Kernel { level: KernelLevel::Warning, swapins: mib * MIB, decompressions: 28.0 * MIB };
            classify_memory(&signal)
        };
        let steps: Vec<(u64, Level)> = (0_u64..).step_by(5).zip(swapins).map(|(at, mib)| (at, mac(mib))).collect();

        assert!(run(Gauge::memory(), &steps).iter().all(|(_, level)| *level == N), "{steps:?}");
    }

    #[test]
    fn high_stays_until_sixty_seconds_of_normal() {
        let steps = [every_five(0, 20, H), every_five(25, 120, N)].concat();
        let shown = run(Gauge::memory(), &steps);

        assert_eq!(shown_at(&shown, 25), H);
        assert_eq!(shown_at(&shown, 80), H);
        assert_eq!(shown_at(&shown, 85), N);
    }

    #[test]
    fn alternating_samples_never_rise() {
        let steps: Vec<(u64, Level)> = (0..40).map(|n| (n * 5, if n % 2 == 0 { H } else { N })).collect();

        assert!(run(Gauge::memory(), &steps).iter().all(|(_, level)| *level == N));
    }

    #[test]
    fn one_normal_sample_does_not_drop_it() {
        let steps = [every_five(0, 20, H), vec![(25, N)], every_five(30, 50, H)].concat();

        assert!(run(Gauge::memory(), &steps).iter().skip(4).all(|(_, level)| *level == H));
    }

    #[test]
    fn critical_falls_to_high_after_sixty_seconds_without_it() {
        let steps = [every_five(0, 20, C), every_five(25, 120, H)].concat();
        let shown = run(Gauge::memory(), &steps);

        assert_eq!(shown_at(&shown, 20), C);
        assert_eq!(shown_at(&shown, 80), C);
        assert_eq!(shown_at(&shown, 85), H);
    }

    #[test]
    fn a_gap_clears_what_came_before() {
        let steps = [every_five(0, 15, H), every_five(45, 60, H)].concat();
        let shown = run(Gauge::memory(), &steps);

        assert_eq!(shown_at(&shown, 60), N);
    }

    #[rstest]
    #[case::high(H)]
    #[case::critical(C)]
    fn a_gap_drops_a_raised_level_at_once(#[case] raised: Level) {
        let mut gauge = Gauge::memory();
        let start = Instant::now();
        for second in (0..=30).step_by(5) {
            gauge.step(raised, start + Duration::from_secs(second));
        }
        assert_eq!(gauge.shown(), raised);

        assert_eq!(gauge.step(N, start + Duration::from_secs(100)), Some(N));
        assert_eq!(gauge.step(raised, start + Duration::from_secs(105)), None);
    }

    #[test]
    fn unknown_shows_at_once_and_the_next_reading_is_normal_at_once() {
        let steps = [every_five(0, 20, H), vec![(25, U), (30, H)]].concat();
        let shown = run(Gauge::memory(), &steps);

        assert_eq!(shown_at(&shown, 0), N);
        assert_eq!(shown_at(&shown, 25), U);
        assert_eq!(shown_at(&shown, 30), N);
    }

    #[test]
    fn a_given_level_shows_at_once() {
        let mut gauge = Gauge::cpu();

        assert_eq!(gauge.set(C), Some(C));
        assert_eq!(gauge.set(C), None);
        assert_eq!(gauge.shown(), C);
    }

    #[test]
    fn a_step_says_only_changes() {
        let mut gauge = Gauge::memory();
        let start = Instant::now();

        assert_eq!(gauge.step(N, start), Some(N));
        assert_eq!(gauge.step(N, start + SAMPLE), None);
    }
}

mod naming {
    use super::*;

    #[rstest]
    #[case::idle(0.0, false)]
    #[case::most_of_a_core(99.9, false)]
    #[case::one_core(100.0, true)]
    #[case::three_cores(300.0, true)]
    fn a_pane_is_named_from_one_core(#[case] cpu: f64, #[case] named: bool) {
        assert_eq!(names_cpu(cpu), named);
    }

    #[rstest]
    #[case::a_shell(20 << 20, 16 * GB, false)]
    #[case::just_under_a_tenth(16 * GB / 10 - 1, 16 * GB, false)]
    #[case::a_tenth(16 * GB / 10 + 1, 16 * GB, true)]
    #[case::most_of_it(12 * GB, 16 * GB, true)]
    #[case::no_total(GB, 0, false)]
    fn a_pane_is_named_from_a_tenth_of_the_memory(#[case] memory: u64, #[case] total: u64, #[case] named: bool) {
        assert_eq!(names_memory(memory, total), named);
    }
}

mod episode {
    use super::*;

    fn tells(levels: &[Level]) -> usize {
        let mut episode = Episode::default();
        let told = |level: &&Level| {
            let tells = episode.tell(**level);
            if tells {
                episode.deliver();
            }
            tells
        };
        levels.iter().filter(told).count()
    }

    #[rstest]
    #[case::once_per_episode(&[Level::Normal, Level::Critical, Level::Critical], 1)]
    #[case::down_to_high_and_back_is_the_same_episode(&[Level::Critical, Level::High, Level::Critical], 1)]
    #[case::back_to_normal_starts_another(&[Level::Critical, Level::Normal, Level::Critical], 2)]
    #[case::unknown_starts_another(&[Level::Critical, Level::Unknown, Level::Critical], 2)]
    #[case::high_tells_nothing(&[Level::High, Level::High], 0)]
    fn tell(#[case] levels: &[Level], #[case] count: usize) {
        assert_eq!(tells(levels), count);
    }

    #[test]
    fn a_notice_superseded_before_it_was_delivered_is_told_again() {
        let mut episode = Episode::default();
        assert!(episode.tell(Level::Critical));

        assert!(episode.supersede());
        assert!(!episode.tell(Level::High));
        assert!(episode.tell(Level::Critical));
    }

    #[test]
    fn a_delivered_notice_is_not_superseded_nor_told_again() {
        let mut episode = Episode::default();
        assert!(episode.tell(Level::Critical));
        episode.deliver();

        assert!(!episode.supersede());
        assert!(!episode.tell(Level::High));
        assert!(!episode.tell(Level::Critical));
    }
}

mod words {
    use super::*;

    #[rstest]
    #[case::unknown_to_normal(Level::Unknown, Level::Normal, false)]
    #[case::normal_to_unknown(Level::Normal, Level::Unknown, false)]
    #[case::normal_to_high(Level::Normal, Level::High, true)]
    #[case::high_to_normal(Level::High, Level::Normal, true)]
    #[case::critical_to_unknown(Level::Critical, Level::Unknown, true)]
    #[case::no_change(Level::High, Level::High, false)]
    fn told_changes(#[case] from: Level, #[case] to: Level, #[case] news: bool) {
        assert_eq!(told(from, to), news);
    }

    #[rstest]
    #[case::high(Resource::Memory, Level::Normal, Level::High, "memory is high on this computer")]
    #[case::critical(Resource::Memory, Level::High, Level::Critical, "memory is critical on this computer")]
    #[case::down(Resource::Memory, Level::Critical, Level::High, "memory is down to high on this computer")]
    #[case::normal(Resource::Cpu, Level::High, Level::Normal, "cpu is back to normal on this computer")]
    #[case::unknown(Resource::Cpu, Level::High, Level::Unknown, "cpu can no longer be read on this computer")]
    fn sentences(#[case] resource: Resource, #[case] from: Level, #[case] to: Level, #[case] text: &str) {
        assert_eq!(sentence(resource, from, to), text);
    }

    #[test]
    fn labels_are_lower_case() {
        assert_eq!(label(Resource::Cpu, Level::Critical), "cpu critical");
    }

    #[rstest]
    #[case::nothing_raised(Level::Normal, Level::Unknown, None)]
    #[case::memory_on_a_tie(Level::High, Level::High, Some((Resource::Memory, Level::High)))]
    #[case::the_worse(Level::High, Level::Critical, Some((Resource::Cpu, Level::Critical)))]
    #[case::memory_alone(Level::Critical, Level::Normal, Some((Resource::Memory, Level::Critical)))]
    fn worst_shows(#[case] memory: Level, #[case] cpu: Level, #[case] shown: Option<(Resource, Level)>) {
        assert_eq!(worst(PressureInfo { memory, cpu }), shown);
    }

    #[rstest]
    #[case::both(Level::High, Level::Critical, Some("memory high · cpu critical"))]
    #[case::one(Level::Normal, Level::High, Some("cpu high"))]
    #[case::none(Level::Normal, Level::Unknown, None)]
    fn notes(#[case] memory: Level, #[case] cpu: Level, #[case] note: Option<&str>) {
        assert_eq!(PressureInfo { memory, cpu }.note().as_deref(), note);
    }
}

mod wire {
    use super::*;

    #[test]
    fn levels_are_written_in_lower_case() {
        let info = PressureInfo { memory: Level::Normal, cpu: Level::High };

        assert_eq!(serde_json::to_string(&info).expect("json"), r#"{"memory":"normal","cpu":"high"}"#);
    }

    #[test]
    fn missing_keys_read_as_unknown() {
        let info: PressureInfo = serde_json::from_str("{}").expect("json");

        assert_eq!(info, PressureInfo { memory: Level::Unknown, cpu: Level::Unknown });
    }

    #[test]
    fn a_level_it_does_not_know_reads_as_unknown() {
        let info: PressureInfo = serde_json::from_str(r#"{"memory":"severe","cpu":"critical"}"#).expect("json");

        assert_eq!(info, PressureInfo { memory: Level::Unknown, cpu: Level::Critical });
    }
}
