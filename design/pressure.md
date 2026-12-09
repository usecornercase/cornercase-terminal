# Pressure

Code: `os/pressure.rs`, `host/pressure.rs`, `pressure.rs`, `app/pressure.rs`, `ui/chrome.rs`, `ui/activity.rs`, #994

Whether this computer struggles for memory or CPU, and because of what. It only says so: acting on it (turns, priorities, picking machines, the queue, pausing) is #995 to #1000. Not how much memory is free, which is [Free memory](free-memory.md).

- **Work that waits, not use.** A level says that work is delayed: tasks stalled on memory, or runnable tasks that find no CPU. Use is not pressure: four busy loops on four cores is a computer doing its job, and a full file cache is memory put to work. Showing percentages all the time was rejected for the same reason: a number at 100 % does not say whether anything waits.
- **Two levels, `memory` and `cpu`**, each `normal`, `high`, `critical` or `unknown` (`pressure::Level`). `unknown` is a reading that failed or a system that does not give the signal, never a guess. Memory is strict and CPU is flexible (epic #1001): memory rises sooner, and when both are raised the window shows the worse one, memory on a tie.

## Signals per system

Every reading is a file under `/proc`, a `sysctl`, a Mach call or a Win32/PDH call on the server's loop, every 5 s: two small files or a few system calls, no thread and no process. `vm_stat`, `typeperf` and `wmic` were rejected: a process where a call does, and under memory pressure a process may not start at all. The raw readers (`os/pressure.rs`) keep the counters between reads (`Probe`), and every computation from raw numbers is a pure function under `cfg(any(<system>, test))`, so the three systems' arithmetic is tested on every CI runner with recorded values.

- **Linux**: PSI, `/proc/pressure/memory` (`some` and `full` `avg10`) and `/proc/pressure/cpu` (`some avg10`; the system-wide `full` line is always 0 since 5.13 and is ignored). PSI's `some` is the share of time at least one task stalls, `full` the share when every non-idle task does (kernel `Documentation/accounting/psi.rst`). PSI is system-wide, also inside a container. Without PSI (kernels before 4.20, or `psi=0`) memory reads as **room** (`MemAvailable` and the rate of major faults from `/proc/vmstat`) and CPU as **queue** (below).
- **macOS**: `kern.memorystatus_vm_pressure_level` (1 normal, 2 warning, 4 critical, the levels of `DISPATCH_MEMORYPRESSURE_*`) with the rates of swap-ins and decompressions from `host_statistics64`; CPU as **queue** from `host_statistics(HOST_CPU_LOAD_INFO)` and `getloadavg`. The tick counters are 32-bit and wrap.
- **Windows**: memory as **room** from `GlobalMemoryStatusEx` (available physical memory, and the commit charge against its limit, `ullTotalPageFile − ullAvailPageFile` of `ullTotalPageFile`) and the system's own `LowMemoryResourceNotification`; CPU as **queue** from `GetSystemTimes` (kernel time includes idle) and PDH's `\System\Processor Queue Length`, which counts ready threads that wait, not the running ones. The handles are opened on the first reading and closed with the probe. Without PDH, CPU is `unknown`: busy time alone cannot tell busy from struggling.
- **Queue** (macOS, Windows, Linux without PSI): `busy` is the share of CPU time not idle since the last reading, `waiting` the runnable tasks beyond one per core, per core (`max(load1 − cores, 0) / cores`; on Windows the queue length / cores). On Linux the cores are the `cpuN` lines of the same `/proc/stat` the ticks come from, never `available_parallelism`: load and ticks count the whole machine, and a container held to 2 of 16 cores (a quota or a cpuset) would read 16 busy tasks as 7 waiting per core, a false `critical`. RHEL 8 and 9 turn PSI off by default (`psi=1` turns it on), so this is a real path. macOS and Windows count every logical CPU on both sides, so they keep `available_parallelism`. Load counts tasks waiting on I/O (Linux D state) and short bursts, so **load is ignored unless the CPUs were busy**: a load of 12 on 4 idle cores is normal (the trap of `pingdotgg/t3code#45344`). The first reading has no interval, so CPU is `unknown` until the second.

## Thresholds

All in `src/pressure.rs`, as named constants.

| Signal | high when | critical when |
|---|---|---|
| Linux PSI memory | `some` ≥ 10 % | `full` ≥ 10 % |
| macOS memory | kernel level ≥ warning **and** (swap-ins ≥ 1 MiB/s **or** decompressions ≥ 64 MiB/s) | kernel level critical, **or** warning **and** swap-ins ≥ 16 MiB/s |
| Room (Windows, Linux without PSI) | available < 10 %, **or** commit ≥ 90 %, **or** (available < 25 % **and** paging ≥ 8 MiB/s) | low-memory notification, **or** commit ≥ 95 %, **or** available < 5 % |
| Linux PSI CPU | `some` ≥ 50 % | `some` ≥ 90 % |
| Queue CPU | busy ≥ 90 % **and** waiting ≥ 1 per core | busy ≥ 95 % **and** waiting ≥ 2 per core |

- **PSI memory**: Android's lmkd treats a partial stall of 70 ms per second (7 %) as pressure (`ro.lmk.psi_partial_stall_ms`) and kills at a complete stall of 700 ms per second; systemd-oomd kills at 60 % for 30 s (`DefaultMemoryPressureLimit`, `DefaultMemoryPressureDurationSec`). `high` at 10 % `some` comes later than lmkd's first step, and `critical` at 10 % `full` (the whole computer idle on memory a tenth of the time) well before either killer acts.
- **PSI CPU**: the kernel computes `some` as `min(waiting tasks / min(non-idle tasks, CPUs), 1)` (`kernel/sched/psi.c`), so 50 % is about half a waiting task per core and 90 % a full extra task per core nearly all the time. Measured on 2026-12-09 on a 4-core Linux computer (kernel 7.0): at rest CPU `some avg10` ≈ 0.5 and memory 0.00; 4 busy loops give 4.7 (normal); 8 loops reach 57 after 12 s, heading to 100.
- **macOS**: the warning level comes early, often while all is well (the issue's trap), so on its own it never raises a level; only paging back in on top of it does. The kernel's critical level is what jetsam acts on. The byte rates are this change's choice and were **not tried live**.
- **Queue**: Microsoft's guidance for the processor queue is that more than 2 waiting threads per processor, sustained, means congestion, hence `critical` at 2 per core and `high` at 1.
- **Room**: the usual performance-counter guidance is "Available MBytes" under 10 % for a warning and 5 % for critical. A commit charge at its limit makes allocations fail ("low on virtual memory"). The low-memory notification is the system's own signal and comes late, so it means critical. Available memory includes the standby cache on Windows, as `MemAvailable` does on Linux, so a full cache is not pressure. Available memory under a fixed amount alone was rejected: 2 GB is plenty on one computer and nothing on another.
- **No value hysteresis**: the kernel's `avg10` and the 60 s fall already smooth the levels; two thresholds per level would double the table and its tests.

## How long a level lasts

`pressure::Gauge`, pure, the time given as a parameter. A level shows late rather than flickering.

- Samples every 5 s (`SAMPLE`), but the loop wakes on a 500 ms tick and slows under load, so samples are 5 to 5.5 s apart, or more. The history therefore keeps the newest sample at or before the longest span (60 s), whatever its age, rather than every sample younger than a fixed age: a fixed 65 s let samples 5.43 s apart skip the 60 to 65 s window, so `cpu high` never rose and a shown level never fell. **Memory rises after 20 s** of samples at or above the level, **CPU after 60 s**: memory is strict, a CPU can be busy for a minute without harm. **Both fall after 60 s** without a sample at the shown level, and fall only to the highest level of that minute, so `critical` that eases to `high` reads `high` a minute later.
- A sample more than 15 s after the previous one (`GAP`: the computer slept, or the loop stalled) clears what came before, so nothing carries over a suspend. A failed reading shows `unknown` at once and the next one starts from `normal`.
- **The episode** (`pressure::Episode`): a level that turns `critical` tells once; `critical → high → critical` is the same episode, and only `normal` or `unknown` ends it.

## The window

- **The button** sits on the ` More ▴ ` row, left of ` Help `: ` memory high `, ` cpu critical `, yellow for high and red for critical, only while a level is high or critical. `cpu` is lower case, as Processes' sort tab writes it.
- **It wins the row's room** (`ui::pressure_button`, `ui::queue_button`): the full label first, else a short one (` mem critical `, ` mem high `; `cpu` is already short), and ` queue N ` goes left of it only when both fit, else hides. At the default 32-column sidebar the row has room for ` More ▴ ` and one button of up to 14 cells: ` memory critical ` (17) and ` memory high ` beside ` queue N ` never fitted. The first rule, pressure hides before ` queue N ` so the row never changes, hid the most serious state at the default width and every level while entries waited for room, which is when memory is short. The queue stays one click away: More's menu says `queue · N waiting`, and the icon bar keeps its count on the gear. A label that names the resource in a short word was chosen over a coloured mark alone, so the level is never told by colour only. A click opens Processes sorted by that resource (`Sort::Memory` or `Sort::Cpu`), where the heaviest pane is first and ` stop ` already is. In the icon bar it is an item of its own above ` Machine ` (or ` Help `), the codicon `warning` (U+EA6C), in the same colours.
- **The critical notice**: when a level turns critical (once per episode), the server samples the panes' processes once (`processes::sample`, 0.5 s, no process started), names the heaviest pane by the short resource and says it in a toast (red `!`, 6 s) and a desktop notification: `memory is critical on this computer: web-shop › fix-login › claude uses 5.2 GB`. Without panes, or when the sample fails, it stops after `this computer`. **`pressure_notice`** (Settings, on by default) turns off the toast and the notification only.

## For programs

- **`machines`** answers `here.pressure` (`{"memory": "...", "cpu": "..."}`, always written, so this computer always says `unknown` rather than nothing). A linked machine's entry carries `pressure` from its last memory reading: it rides on the same `machines` answer that is asked for its memory (see [Free memory](free-memory.md)), kept in `MemoryInfo`'s skipped `pressure`, so the cache, its timeouts and `memory_answered` are untouched. An older machine that leaves the key out reads as `unknown`; a machine never asked, or whose memory cannot be read, has no `pressure`. `machines` does not ask its machines itself: a machine answering `machines` would ask its own machines, and two machines linked both ways would ask each other in a loop. The CLI's text and Settings › Machines add ` · memory high` when a level is raised.
- **`events --notices`**: a `message` of kind `pressure` with `resource` and `level` on every change, except between `unknown` and `normal` (start-up is no news). The change to critical waits for the heaviest pane's sample (about 0.5 s) so that its one event carries the pane in `panes`, and with it the workspace's ids. The event always goes out, whatever `pressure_notice` says: a program chooses what to show.
- Feature `pressure`. Putting the levels in the `Watch` snapshot or `status` was rejected for the reason memory was: they change, and every change would send a snapshot to every window.
- **`CORNERCASE_PRESSURE=memory=high,cpu=normal`** (`host/pressure.rs`) replaces the reading and shows its levels at once, without the rise, for the e2e tests and the captures; a missing or unknown key reads `unknown`. App tests set `Machines::pressure.read` (a `fn`), so no test reads the real host's pressure and a loaded CI runner cannot draw a button. Not in the website's docs.

## Checked and left out

- **Checked**: the Linux reader live (PSI, kernel 7.0, 4 cores, 2026-12-09) and through its tests; the macOS and Windows readers only through recorded values in CI, **not tried live**; memory exhaustion was not tried (no swap on the computer used).
- **Left out**: acting on the levels (#995 to #1000); disk space and `/proc/pressure/io`; sending the notice to Telegram or Discord; this computer's levels on Settings › Machines' first row; asking machines for their levels on a timer.
