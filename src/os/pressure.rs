use std::time::Instant;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Signals {
    pub(crate) memory: Option<MemorySignal>,
    pub(crate) cpu: Option<CpuSignal>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MemorySignal {
    #[cfg_attr(not(any(target_os = "linux", test)), expect(dead_code, reason = "only Linux has PSI"))]
    Stall { some10: f64, full10: f64 },
    #[cfg_attr(not(any(target_os = "macos", test)), expect(dead_code, reason = "only macOS gives a kernel level"))]
    Kernel { level: KernelLevel, swapins: f64, decompressions: f64 },
    #[cfg_attr(all(target_os = "macos", not(test)), expect(dead_code, reason = "macOS gives a kernel level instead"))]
    Room(Room),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Room {
    pub(crate) total: u64,
    pub(crate) available: u64,
    pub(crate) commit: Option<(u64, u64)>,
    pub(crate) low: bool,
    pub(crate) paging: Option<f64>,
}

#[cfg_attr(not(any(target_os = "macos", test)), expect(dead_code, reason = "only macOS gives a kernel level"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum KernelLevel {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CpuSignal {
    #[cfg_attr(not(any(target_os = "linux", test)), expect(dead_code, reason = "only Linux has PSI"))]
    Stall {
        some10: f64,
    },
    Queue {
        busy: f64,
        waiting: f64,
    },
}

pub(crate) struct Probe(imp::Probe);

impl Probe {
    pub(crate) fn new() -> Self {
        Self(imp::Probe::default())
    }

    pub(crate) fn read(&mut self, now: Instant) -> Signals {
        Signals { memory: self.0.memory(now), cpu: self.0.cpu() }
    }
}

impl Default for Probe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "linux"))]
fn cores() -> f64 {
    std::thread::available_parallelism().map_or(1.0, |cores| f64::from(u32::try_from(cores.get()).unwrap_or(u32::MAX)))
}

#[expect(clippy::cast_precision_loss, reason = "counters far below 2^52 per interval")]
fn busy_from(idle: u64, total: u64) -> Option<f64> {
    (total > 0).then(|| (1.0 - idle.min(total) as f64 / total as f64).clamp(0.0, 1.0))
}

fn queue(busy: Option<f64>, waiting: f64) -> Option<CpuSignal> {
    let busy = busy?;
    waiting.is_finite().then_some(CpuSignal::Queue { busy, waiting: waiting.max(0.0) })
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn waiting_of_load(load: f64, cores: f64) -> f64 {
    if cores > 0.0 { (load - cores).max(0.0) / cores } else { 0.0 }
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
#[expect(clippy::cast_precision_loss, reason = "a rate needs no exact bytes")]
fn rate(before: u64, after: u64, unit: u64, elapsed: std::time::Duration) -> Option<f64> {
    let seconds = elapsed.as_secs_f64();
    (seconds > 0.0).then(|| after.saturating_sub(before) as f64 * unit as f64 / seconds)
}

#[cfg(any(target_os = "linux", test))]
fn psi(text: &str) -> Option<(f64, Option<f64>)> {
    let avg10 = |kind: &str| -> Option<f64> {
        let line = text.lines().find_map(|line| line.strip_prefix(kind)?.strip_prefix(' '))?;
        let value: f64 = line.split_whitespace().find_map(|word| word.strip_prefix("avg10="))?.parse().ok()?;
        (value.is_finite() && value >= 0.0).then_some(value)
    };
    Some((avg10("some")?, avg10("full")))
}

#[cfg(any(target_os = "linux", test))]
fn cpu_ticks(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find_map(|line| line.strip_prefix("cpu "))?;
    let ticks: Vec<u64> = line.split_whitespace().take(8).map(str::parse).collect::<Result<_, _>>().ok()?;
    let idle = ticks.get(3)?.saturating_add(ticks.get(4).copied().unwrap_or(0));
    Some((idle, ticks.iter().fold(0_u64, |sum, tick| sum.saturating_add(*tick))))
}

#[cfg(any(target_os = "linux", test))]
fn online_cpus(stat: &str) -> Option<f64> {
    let count = stat
        .lines()
        .filter(|line| {
            line.strip_prefix("cpu").and_then(|rest| rest.chars().next()).is_some_and(|c| c.is_ascii_digit())
        })
        .count();
    (count > 0).then(|| f64::from(u32::try_from(count).unwrap_or(u32::MAX)))
}

#[cfg(any(target_os = "linux", test))]
fn busy_of_ticks(before: (u64, u64), after: (u64, u64)) -> Option<f64> {
    busy_from(after.0.saturating_sub(before.0), after.1.checked_sub(before.1)?)
}

#[cfg(any(target_os = "linux", test))]
fn runnable(stat: &str) -> Option<f64> {
    let running: u32 = stat.lines().find_map(|line| line.strip_prefix("procs_running ")?.trim().parse().ok())?;
    Some(f64::from(running.saturating_sub(1)))
}

#[cfg(any(target_os = "linux", test))]
fn vmstat_field(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(' ')?.trim().parse().ok())
}

#[cfg(any(target_os = "macos", test))]
fn kernel_level(level: i32) -> Option<KernelLevel> {
    match level {
        1 => Some(KernelLevel::Normal),
        2 => Some(KernelLevel::Warning),
        4 => Some(KernelLevel::Critical),
        _ => None,
    }
}

#[cfg(any(target_os = "macos", test))]
const IDLE_STATE: usize = 2;

#[cfg(any(target_os = "macos", test))]
fn busy_of(before: [u32; 4], after: [u32; 4]) -> Option<f64> {
    let spent: Vec<u64> = before.iter().zip(after).map(|(was, is)| u64::from(is.wrapping_sub(*was))).collect();
    busy_from(spent[IDLE_STATE], spent.iter().sum())
}

#[cfg(any(windows, test))]
fn room_of(total: u64, available: u64, commit: Option<(u64, u64)>, low: bool) -> Option<Room> {
    (total > 0).then_some(Room { total, available: available.min(total), commit, low, paging: None })
}

#[cfg(any(windows, test))]
fn commit_of(used_pages: u64, limit_pages: u64, page: u64) -> Option<(u64, u64)> {
    let limit = limit_pages.checked_mul(page).filter(|limit| *limit > 0)?;
    Some((used_pages.saturating_mul(page).min(limit), limit))
}

#[cfg(any(windows, test))]
fn opened<T>(slot: &mut Option<T>, open: impl FnOnce() -> Option<T>) -> Option<&T> {
    if slot.is_none() {
        *slot = open();
    }
    slot.as_ref()
}

#[cfg(any(windows, test))]
fn busy_of_times(before: (u64, u64, u64), after: (u64, u64, u64)) -> Option<f64> {
    let idle = after.0.checked_sub(before.0)?;
    let kernel = after.1.checked_sub(before.1)?;
    let user = after.2.checked_sub(before.2)?;
    busy_from(idle, kernel.saturating_add(user))
}

#[cfg(any(windows, test))]
fn waiting_of_queue(queue: f64, cores: f64) -> f64 {
    if cores > 0.0 { queue.max(0.0) / cores } else { 0.0 }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::time::Instant;

    use super::{
        CpuSignal, MemorySignal, Room, busy_of_ticks, cpu_ticks, online_cpus, psi, queue, rate, runnable, vmstat_field,
        waiting_of_load,
    };
    use crate::os::memory::meminfo;

    fn file(path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    #[derive(Default)]
    pub(super) struct Probe {
        ticks: Option<(u64, u64)>,
        faults: Option<(u64, Instant)>,
    }

    impl Probe {
        pub(super) fn memory(&mut self, now: Instant) -> Option<MemorySignal> {
            if let Some((some10, full10)) = file("/proc/pressure/memory").as_deref().and_then(psi) {
                return Some(MemorySignal::Stall { some10, full10: full10.unwrap_or(0.0) });
            }
            let memory = meminfo(&file("/proc/meminfo")?)?;
            let paging = self.paging(now);
            Some(MemorySignal::Room(Room {
                total: memory.total,
                available: memory.available,
                commit: None,
                low: false,
                paging,
            }))
        }

        fn paging(&mut self, now: Instant) -> Option<f64> {
            let faults = vmstat_field(&file("/proc/vmstat")?, "pgmajfault")?;
            let (before, at) = self.faults.replace((faults, now))?;
            let page = u64::try_from(rustix::param::page_size()).unwrap_or(4096);
            rate(before, faults, page, now.saturating_duration_since(at))
        }

        pub(super) fn cpu(&mut self) -> Option<CpuSignal> {
            if let Some((some10, _)) = file("/proc/pressure/cpu").as_deref().and_then(psi) {
                return Some(CpuSignal::Stall { some10 });
            }
            let stat = file("/proc/stat")?;
            let ticks = cpu_ticks(&stat)?;
            let before = self.ticks.replace(ticks)?;
            queue(busy_of_ticks(before, ticks), waiting_of_load(runnable(&stat)?, online_cpus(&stat)?))
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, c_int, c_void};
    use std::mem::size_of;
    use std::ptr;
    use std::time::Instant;

    use super::{CpuSignal, MemorySignal, busy_of, cores, kernel_level, queue, rate, waiting_of_load};
    use crate::os::memory::{host, statistics};

    #[derive(Default)]
    pub(super) struct Probe {
        paging: Option<(u64, u64, Instant)>,
        ticks: Option<[u32; 4]>,
    }

    fn pressure_level() -> Option<i32> {
        let name: &CStr = c"kern.memorystatus_vm_pressure_level";
        let mut level: c_int = 0;
        let mut size = size_of::<c_int>();
        let read = unsafe {
            libc::sysctlbyname(name.as_ptr(), (&raw mut level).cast::<c_void>(), &raw mut size, ptr::null_mut(), 0)
        };
        (read == 0).then_some(level)
    }

    fn page_size() -> u64 {
        u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(0)
    }

    fn cpu_ticks() -> Option<[u32; 4]> {
        let mut info: libc::host_cpu_load_info = unsafe { std::mem::zeroed() };
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        let read = unsafe {
            libc::host_statistics(
                host(),
                libc::HOST_CPU_LOAD_INFO,
                (&raw mut info).cast::<libc::integer_t>(),
                &raw mut count,
            )
        };
        (read == libc::KERN_SUCCESS).then_some(info.cpu_ticks)
    }

    fn load1() -> Option<f64> {
        let mut loads = [0.0_f64; 1];
        let read = unsafe { libc::getloadavg(loads.as_mut_ptr(), 1) };
        (read == 1 && loads[0].is_finite()).then_some(loads[0])
    }

    impl Probe {
        pub(super) fn memory(&mut self, now: Instant) -> Option<MemorySignal> {
            let level = kernel_level(pressure_level()?)?;
            let (swapins, decompressions) = self.rates(now);
            Some(MemorySignal::Kernel { level, swapins, decompressions })
        }

        fn rates(&mut self, now: Instant) -> (f64, f64) {
            let Ok(info) = statistics() else { return (0.0, 0.0) };
            let Some((swapins, decompressions, at)) = self.paging.replace((info.swapins, info.decompressions, now))
            else {
                return (0.0, 0.0);
            };
            let (page, elapsed) = (page_size(), now.saturating_duration_since(at));
            let swapins = rate(swapins, info.swapins, page, elapsed).unwrap_or(0.0);
            (swapins, rate(decompressions, info.decompressions, page, elapsed).unwrap_or(0.0))
        }

        pub(super) fn cpu(&mut self) -> Option<CpuSignal> {
            let ticks = cpu_ticks()?;
            let before = self.ticks.replace(ticks)?;
            queue(busy_of(before, ticks), waiting_of_load(load1()?, cores()))
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use std::ptr;
    use std::time::Instant;

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows_sys::Win32::System::Memory::{
        CreateMemoryResourceNotification, LowMemoryResourceNotification, QueryMemoryResourceNotification,
    };
    use windows_sys::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery,
        PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW,
    };
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    use super::{CpuSignal, MemorySignal, busy_of_times, commit_of, cores, opened, queue, room_of, waiting_of_queue};

    const QUEUE_COUNTER: &str = r"\System\Processor Queue Length";

    struct Low(HANDLE);

    unsafe impl Send for Low {}
    unsafe impl Sync for Low {}

    impl Low {
        fn open() -> Option<Self> {
            let low = unsafe { CreateMemoryResourceNotification(LowMemoryResourceNotification) };
            (!low.is_null()).then_some(Self(low))
        }

        fn signalled(&self) -> bool {
            let mut state = 0;
            let read = unsafe { QueryMemoryResourceNotification(self.0, &raw mut state) };
            read != 0 && state != 0
        }
    }

    impl Drop for Low {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    struct Queue {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
    }

    unsafe impl Send for Queue {}
    unsafe impl Sync for Queue {}

    impl Queue {
        fn open() -> Option<Self> {
            let mut query: PDH_HQUERY = ptr::null_mut();
            if unsafe { PdhOpenQueryW(ptr::null(), 0, &raw mut query) } != 0 {
                return None;
            }
            let path: Vec<u16> = QUEUE_COUNTER.encode_utf16().chain(Some(0)).collect();
            let mut counter: PDH_HCOUNTER = ptr::null_mut();
            if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &raw mut counter) } != 0 {
                unsafe { PdhCloseQuery(query) };
                return None;
            }
            Some(Self { query, counter })
        }

        fn length(&self) -> Option<f64> {
            if unsafe { PdhCollectQueryData(self.query) } != 0 {
                return None;
            }
            let mut value: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
            let read =
                unsafe { PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, ptr::null_mut(), &raw mut value) };
            let length = unsafe { value.Anonymous.doubleValue };
            (read == 0 && length.is_finite()).then_some(length)
        }
    }

    impl Drop for Queue {
        fn drop(&mut self) {
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    fn ticks(time: FILETIME) -> u64 {
        (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
    }

    fn system_times() -> Option<(u64, u64, u64)> {
        let (mut idle, mut kernel, mut user): (FILETIME, FILETIME, FILETIME) = unsafe { std::mem::zeroed() };
        let read = unsafe { GetSystemTimes(&raw mut idle, &raw mut kernel, &raw mut user) };
        (read != 0).then(|| (ticks(idle), ticks(kernel), ticks(user)))
    }

    fn commit() -> Option<(u64, u64)> {
        let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        let size = u32::try_from(size_of::<PERFORMANCE_INFORMATION>()).unwrap_or(u32::MAX);
        if unsafe { GetPerformanceInfo(&raw mut info, size) } == 0 {
            return None;
        }
        let pages = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
        commit_of(pages(info.CommitTotal), pages(info.CommitLimit), pages(info.PageSize))
    }

    fn memory(low: bool) -> Option<MemorySignal> {
        let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        status.dwLength = u32::try_from(size_of::<MEMORYSTATUSEX>()).unwrap_or(u32::MAX);
        if unsafe { GlobalMemoryStatusEx(&raw mut status) } == 0 {
            return None;
        }
        room_of(status.ullTotalPhys, status.ullAvailPhys, commit(), low).map(MemorySignal::Room)
    }

    #[derive(Default)]
    pub(super) struct Probe {
        low: Option<Low>,
        queue: Option<Queue>,
        times: Option<(u64, u64, u64)>,
    }

    impl Probe {
        pub(super) fn memory(&mut self, _now: Instant) -> Option<MemorySignal> {
            memory(opened(&mut self.low, Low::open).is_some_and(Low::signalled))
        }

        pub(super) fn cpu(&mut self) -> Option<CpuSignal> {
            let waiting = opened(&mut self.queue, Queue::open).and_then(Queue::length);
            let times = system_times()?;
            let before = self.times.replace(times)?;
            queue(busy_of_times(before, times), waiting_of_queue(waiting?, cores()))
        }
    }
}

#[cfg(test)]
mod tests;
