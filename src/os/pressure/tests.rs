use std::fmt::Write;
use std::time::{Duration, Instant};

use rstest::rstest;

use super::*;
use crate::test_util::wait_until;

const MEMORY_PSI: &str = "some avg10=12.50 avg60=3.20 avg300=0.80 total=123456\n\
                          full avg10=4.10 avg60=1.00 avg300=0.20 total=45678\n";
const CPU_PSI: &str = "some avg10=57.04 avg60=20.11 avg300=5.00 total=987654\n\
                       full avg10=0.00 avg60=0.00 avg300=0.00 total=0\n";
const OLD_CPU_PSI: &str = "some avg10=4.70 avg60=1.10 avg300=0.30 total=1000\n";
const STAT: &str = "cpu  10132153 290696 3084719 46828483 16683 0 25195 0 175628 0\n\
                    cpu0 1393280 32966 572056 13343292 6130 0 17875 0 23933 0\n\
                    intr 199292\n\
                    procs_running 9\n\
                    procs_blocked 14\n";

fn sixteen_cores() -> String {
    let cores = (0..16).fold(String::new(), |mut cores, core| {
        writeln!(cores, "cpu{core} 100 0 50 10 0 0 0 0").expect("a String takes any text");
        cores
    });
    format!("cpu  1600 0 800 160 0 0 0 0\n{cores}intr 1\n")
}

const VMSTAT: &str = "pgfault 99887766\npgmajfault 4321\npgmajfault_s 1\n";

mod psi_files {
    use super::*;

    #[rstest]
    #[case::memory_with_a_full_line(MEMORY_PSI, Some((12.5, Some(4.1))))]
    #[case::cpu_whose_full_line_is_all_zeros(CPU_PSI, Some((57.04, Some(0.0))))]
    #[case::a_kernel_without_a_full_line(OLD_CPU_PSI, Some((4.7, None)))]
    #[case::garbage("nothing to read here", None)]
    #[case::a_field_that_only_starts_alike("some avg100=50.00 avg60=1.00\n", None)]
    #[case::a_kind_that_only_starts_alike("something avg10=50.00\n", None)]
    #[case::a_negative_value("some avg10=-1.00\n", None)]
    fn read_some_and_full_avg10(#[case] text: &str, #[case] read: Option<(f64, Option<f64>)>) {
        assert_eq!(psi(text), read);
    }
}

mod proc_files {
    use super::*;

    #[test]
    fn cpu_ticks_add_idle_and_iowait_against_every_tick() {
        let total = 10_132_153 + 290_696 + 3_084_719 + 46_828_483 + 16_683 + 25_195;

        assert_eq!(cpu_ticks(STAT), Some((46_828_483 + 16_683, total)));
    }

    #[test]
    fn cpu_ticks_need_the_line_of_every_core() {
        assert_eq!(cpu_ticks("cpu0 1 2 3 4 5 6 7 8\n"), None);
    }

    #[rstest]
    #[case::one_line_per_core(STAT, Some(1.0))]
    #[case::sixteen_cores(&sixteen_cores(), Some(16.0))]
    #[case::only_the_sum("cpu  1 2 3 4\n", None)]
    #[case::a_name_that_only_starts_alike("cpufreq 1\n", None)]
    fn online_cpus_count_the_lines_of_each_core(#[case] stat: &str, #[case] count: Option<f64>) {
        assert_eq!(online_cpus(stat), count);
    }

    #[rstest]
    #[case::running_tasks_but_the_reader(STAT, Some(8.0))]
    #[case::only_the_reader("procs_running 1\nprocs_blocked 30\n", Some(0.0))]
    #[case::none_at_all("procs_running 0\n", Some(0.0))]
    #[case::missing("procs_blocked 30\n", None)]
    #[case::garbage("procs_running many\n", None)]
    fn runnable_counts_running_tasks_but_not_blocked_ones(#[case] stat: &str, #[case] read: Option<f64>) {
        assert_eq!(runnable(stat), read);
    }

    #[rstest]
    #[case::major_faults("pgmajfault", Some(4321))]
    #[case::a_name_that_only_starts_alike("pgfa", None)]
    #[case::missing("pswpin", None)]
    fn vmstat_reads_one_field(#[case] name: &str, #[case] read: Option<u64>) {
        assert_eq!(vmstat_field(VMSTAT, name), read);
    }

    #[test]
    fn a_rate_is_bytes_per_second() {
        assert_eq!(rate(100, 300, 4096, Duration::from_secs(2)), Some(409_600.0));
        assert_eq!(rate(100, 300, 4096, Duration::ZERO), None);
    }
}

mod cpu_queue {
    use super::*;

    fn linux(before: (u64, u64), after: (u64, u64), runnable: f64, cores: f64) -> Option<CpuSignal> {
        queue(busy_of_ticks(before, after), waiting_of_load(runnable, cores))
    }

    #[test]
    fn all_cores_busy_with_one_task_each_wait_for_nothing() {
        let read = linux((1000, 5000), (1000, 5400), 4.0, 4.0);

        assert_eq!(read, Some(CpuSignal::Queue { busy: 1.0, waiting: 0.0 }));
    }

    #[test]
    fn tasks_blocked_on_io_on_busy_cores_wait_for_nothing() {
        let stat = "cpu  1600 0 800 160 0 0 0 0\ncpu0 1 0 0 0\ncpu1 1 0 0 0\ncpu2 1 0 0 0\ncpu3 1 0 0 0\n\
                    procs_running 5\nprocs_blocked 9\n";
        let cores = online_cpus(stat).expect("cores");
        let read = linux((1000, 5000), (1000, 5400), runnable(stat).expect("runnable"), cores);

        assert_eq!(read, Some(CpuSignal::Queue { busy: 1.0, waiting: 0.0 }));
    }

    #[test]
    fn a_load_of_twelve_on_four_idle_cores_is_counted_but_not_busy() {
        let read = linux((1000, 5000), (1320, 5400), 12.0, 4.0);

        let Some(CpuSignal::Queue { busy, waiting }) = read else { panic!("a queue: {read:?}") };
        assert!((busy - 0.2).abs() < 1e-9, "{busy}");
        assert!((waiting - 2.0).abs() < 1e-9, "{waiting}");
    }

    #[test]
    fn a_container_held_to_two_cores_counts_the_whole_machine_waiting_for_nothing() {
        let stat = sixteen_cores();
        let read = linux((1000, 5000), (1000, 5400), 16.0, online_cpus(&stat).expect("cores"));

        assert_eq!(read, Some(CpuSignal::Queue { busy: 1.0, waiting: 0.0 }));
    }

    #[test]
    fn no_time_passed_gives_nothing() {
        assert_eq!(linux((1000, 5000), (1000, 5000), 4.0, 4.0), None);
    }

    #[test]
    fn a_counter_that_went_back_gives_nothing() {
        assert_eq!(linux((1000, 5000), (900, 4000), 4.0, 4.0), None);
    }
}

mod macos {
    use super::*;

    #[rstest]
    #[case::normal(1, Some(KernelLevel::Normal))]
    #[case::warning(2, Some(KernelLevel::Warning))]
    #[case::critical(4, Some(KernelLevel::Critical))]
    #[case::a_value_it_does_not_know(7, None)]
    fn the_kernel_level_maps_its_values(#[case] level: i32, #[case] read: Option<KernelLevel>) {
        assert_eq!(kernel_level(level), read);
    }

    #[test]
    fn swapins_become_a_rate_of_sixteen_kib_pages() {
        assert_eq!(rate(10, 74, 16_384, Duration::from_secs(1)), Some(1_048_576.0));
    }

    #[test]
    fn busy_counts_every_state_but_idle() {
        let busy = busy_of([100, 50, 800, 50], [160, 90, 900, 50]).expect("busy");

        assert!((busy - 0.5).abs() < 1e-9, "{busy}");
    }

    #[test]
    fn busy_survives_a_wrapped_tick_counter() {
        let busy = busy_of([u32::MAX - 9, 0, 100, 0], [10, 0, 120, 0]).expect("busy");

        assert!((busy - 0.5).abs() < 1e-9, "{busy}");
    }
}

mod windows {
    use super::*;

    const GB: u64 = 1 << 30;

    const PAGE: u64 = 4096;

    #[test]
    fn room_reads_the_system_s_commit_charge_against_its_limit() {
        let commit = commit_of(18 * GB / PAGE, 24 * GB / PAGE, PAGE);
        let room = room_of(16 * GB, 4 * GB, commit, false);

        let expected =
            Room { total: 16 * GB, available: 4 * GB, commit: Some((18 * GB, 24 * GB)), low: false, paging: None };
        assert_eq!(room, Some(expected));
    }

    #[rstest]
    #[case::no_limit(10, 0, PAGE, None)]
    #[case::no_page_size(10, 20, 0, None)]
    #[case::a_charge_past_its_limit(30, 20, PAGE, Some((20 * PAGE, 20 * PAGE)))]
    #[case::too_many_bytes_to_count(1, u64::MAX, PAGE, None)]
    fn the_commit_charge_needs_a_limit(
        #[case] used: u64,
        #[case] limit: u64,
        #[case] page: u64,
        #[case] commit: Option<(u64, u64)>,
    ) {
        assert_eq!(commit_of(used, limit, page), commit);
    }

    #[test]
    fn room_without_a_total_is_unread() {
        assert_eq!(room_of(0, 0, None, true), None);
    }

    #[test]
    fn room_without_the_system_s_commit_has_no_commit() {
        let room = room_of(8 * GB, GB, None, true).expect("room");

        assert_eq!((room.commit, room.low), (None, true));
    }

    #[test]
    fn a_handle_that_failed_to_open_is_tried_again() {
        let mut slot: Option<u32> = None;

        assert_eq!(opened(&mut slot, || None), None);
        assert_eq!(opened(&mut slot, || Some(7)), Some(&7));
    }

    #[test]
    fn a_handle_that_opened_is_kept() {
        let mut slot = Some(7);

        assert_eq!(opened(&mut slot, || panic!("opened again")), Some(&7));
    }

    #[test]
    fn busy_counts_kernel_time_that_includes_idle() {
        let busy = busy_of_times((1000, 2000, 500), (1600, 3000, 1000)).expect("busy");

        assert!((busy - 0.6).abs() < 1e-9, "{busy}");
    }

    #[test]
    fn a_queue_of_nine_on_four_cores_is_more_than_two_each() {
        assert!((waiting_of_queue(9.0, 4.0) - 2.25).abs() < 1e-9);
    }
}

#[test]
fn this_computer_gives_a_memory_signal() {
    let mut probe = Probe::new();
    let first = probe.read(Instant::now());
    assert!(first.memory.is_some(), "{first:?}");

    let mut last = first;
    let mut spin = 0_u64;
    let reads_cpu = !cfg!(windows);
    wait_until("a second reading", || {
        spin = (0..100_000_u64).fold(spin, u64::wrapping_add);
        last = probe.read(Instant::now());
        last.memory.is_some() && (!reads_cpu || last.cpu.is_some())
    });
    if last.cpu.is_none() {
        eprintln!("no CPU signal on this computer: {last:?}");
    }
}
