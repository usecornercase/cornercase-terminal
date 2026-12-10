# Heavy commands

Code: `heavy.rs`, `heavy/measure.rs`, `app/heavy.rs`, `app/control/heavy.rs`, `control/heavy.rs`, `cli/heavy.rs`, `cli/args/heavy.rs`, `cli/help/heavy.rs`, `os/process.rs`, `os/process/windows.rs`, `processes/dialog/turns.rs`, #995

`cornercase heavy -- COMMAND` runs a test, a build or anything else that needs a lot of memory or CPU once this computer has room for it, one start at a time. Several agents that start their tests together overload a laptop: everything slows, the window too, and tests fail on their timeouts. The server only hands out turns; the command runs in the caller's own process, with its own output, input, signals and exit status, as without the prefix.

- **cornercase never needs to know a project's technology** (epic #1001). Nothing in the code names a tool, a language or a test runner: no list of commands, no match on a command's words. A command is only the user's text, shown back to them. Recognising heavy commands without the prefix, or setting a tool's number of workers, was left out for that reason.
- **The server gives turns; it never runs, stops or limits a command.** Suspending a command that started (SIGSTOP, job objects, cgroups) was rejected by the issue: a suspended test fails on its timeouts. A command that started keeps running whatever happens next.
- **A turn lives exactly as long as the connection** that asked for it. `cornercase heavy` holds its link until its command has ended; a killed `cornercase heavy`, a closed terminal or a crash frees the turn with no message (`App::forget` → `forget_heavy`). No file keeps a turn, so a server restart forgets every turn.

## When a turn is given

`Turns::decide` (`heavy.rs`, pure, with a clock the caller gives) looks at the head of the line only, then the next, and stops at the first that must wait. First come first served, strictly: a small command behind a big one that does not fit waits too, so a big one is never passed for ever.

1. **Nothing runs**: the head starts, whatever the reading says. A command that needs more than the computer has still runs, alone; refusing it would only block the line.
2. **Pressure** (#994): when memory or CPU is `high` or `critical`, it waits. The levels are the shown ones (`here_pressure`), with #994's own delays, so a wait for pressure lasts at least the minute a level takes to fall.
3. **The free memory is unknown** (a reading that failed): it starts. Without a number there is nothing to wait for, and waiting for ever is worse than starting.
4. **The newest running turn has not settled**: it waits. A command's memory grows for a while after it starts (a test runner forks its workers, a compiler loads its crates), so what a command uses in its first seconds says little.
5. **Room**: `free = available − Σ (max(needs, peak) − used)` over the running turns: the available memory less the part of each running turn's need it has not used yet (what it already uses is gone from `available`). It starts when its `needs` fits in `free`.

The available memory is read now (`machines.memory.read`, the same reading as [Free memory](free-memory.md)), not the reservations of the flows and the queue: a reservation counts what an agent may come to use, and an agent that runs a heavy command is already using it. Counting both would count the same memory twice.

## The numbers, and why

They live together at the top of `heavy.rs`, except the default memory, which is `heavy::DEFAULT_MEMORY` read by `config.rs`.

| Number | Value | Why |
|---|---|---|
| Default memory | `3GB` | The figure of the issue's own example. It sits under `default_memory` (4 GB, a whole run with its agents), whose reservation already covers the run's tests. It only matters before a command is measured: once it runs, what it uses counts. Memory is strict (epic), so a default too low is the costly mistake. |
| Limit for a start that never settles | 60 s | The longest rise of #994 (memory shows after 20 s, CPU after 60 s), so when the limit passes, a first command that overloads the computer already holds the next one through the pressure rule. Longer leaves an idle computer waiting: four commands arriving together wait at most 3 minutes for nothing. |
| Settled | no rise of 5 % (at least 64 MiB) for 10 s | "Stopped growing for a moment": five samples at 2 s. The floor lets a small command settle despite noise. A rise is `used > mark + max(mark · 5 %, 64 MiB)`; a measure that fails (`None`, the process is gone or cannot be read) counts as settled, since nothing more will be learnt from it. |
| Samples | 2 s, 10 s once settled and nobody waits | 2 s is the Processes dialog's own pace. Nothing is measured while no turn runs, which is what the epic's "CPU at rest" figure asks. The measure runs as a job (`spawn_job`), never on the loop. On the loop, the reading of free memory and pressure and the decision run at most once per sample while a turn waits, and at once on a take, a start, a leave or a measure: a wait happens exactly while other panes print a lot, the loop's busiest time. |
| Reminder | 30 s | The queue's pace for the same kind of wait. |
| Priority on Linux and macOS | `setpriority(PRIO_PROCESS)` to 10 | The default of `nice(1)`. 19 was rejected: under full load the command would hardly run and its tests would fail on their timeouts, the reason the issue rejects suspending. `PRIO_DARWIN_BG` was rejected: it throttles disk and network too. |
| Priority on Windows | `BELOW_NORMAL_PRIORITY_CLASS` | Inherited by what the command starts. `IDLE_PRIORITY_CLASS` was rejected for the reason 19 was, and `PROCESS_MODE_BACKGROUND_BEGIN` for the reason `PRIO_DARWIN_BG` was. |

## What is measured

The server learns the command's process from the caller's own pid, sent in `take`, and measures the tree under `cornercase heavy` (`heavy/measure.rs`: `process::listing`, the footprint of the root and its descendants). No second message is needed once the child exists, and the few megabytes of the wrapper do not matter. A tree over 256 processes (`process::tree`'s cap) is measured short; its `needs` is the floor. A command whose memory jumps at its very end (a link step, say) is seen only when it jumps: the issue's own limit.

## The command

- **Every failure before a `running` line runs the command at once and says why**, on stderr with `cornercase: `: no server, a server without the `heavy` feature (an older one), a refusal, a server that stops while it waits. `heavy` is a prefix to keep in scripts and CI, so it must never stop work. A server restart therefore lets every waiting command start together: rare, and never worse than without the prefix. Reconnecting to keep a place was left out.
- **The priority is lowered only with a turn**: the setting is the server's, and CI, which has no server, wants its full speed. On Unix a `pre_exec` lowers the child only when its priority is above 10 (a nested call, or a shell already at 15, is left alone), and an error never stops the command.
- **Signals**: `SIGTERM` and `SIGHUP` sent to `cornercase heavy` are passed on to the command; `SIGINT` and `SIGQUIT` are only swallowed, since the terminal already sends them to the whole foreground group, the command included, and passing them on would deliver them twice. A command killed by a signal makes `cornercase heavy` die of the same signal (`emulate_default_handler`), so a shell or a CI runner sees the same end as without the prefix. On Windows, `run_in_place`'s console handler leaves Ctrl+C and Ctrl+Break to the child. Limits: a program that sends `SIGINT` to the pid of `cornercase heavy` alone does not reach the command; `SIGKILL` and `SIGSTOP` cannot be passed on, so a killed `cornercase heavy` frees its turn while its command may run on.
- **Exit status**: the command's own. A process exits with one byte on Unix, and a Windows code (32 bits, NTSTATUS included) is cut to its low byte the same way, but a nonzero code whose low byte is 0 (256, `0xC0000000`) becomes 1: a failing run must never read as success to the shell, CI or an agent. A program that cannot start prints `cannot run PROGRAM: …` and exits 127 when it is not found, 126 otherwise, as a shell does. The program is looked up like `process::program::command`, so on Windows `npm` finds `npm.cmd` over `PATH` and `PATHEXT`.
- **Nested calls**: the command gets `CORNERCASE_HEAVY=<turn>`. A `cornercase heavy` inside it sends that turn as `inside`, and the server answers `nested` without registering anything **only when that turn still runs**: a variable left in a long-lived process's environment cannot skip the line. An unknown `inside` is a new turn.
- The `--` is required, so a command's own flags are never read as cornercase's. Running takes no `--remote` and ignores `CORNERCASE_REMOTE` (`Kind::Apart`): a turn is this computer's. For the same reason it is refused on a `requests` line and through the phone's `/cli`, which would run a program for someone else. Turns across machines are left out.
- `cornercase heavy` alone lists the turns and `heavy start TURN` starts a waiting one now, so the Processes dialog's action is reachable outside the window (AGENTS.md).

## The window

The Processes dialog lists the turns first, running ones by start then the waiting ones in line order, only while a turn exists, so the dialog is unchanged otherwise. A waiting row says why in yellow (the queue's waiting colour) and what it needs, dim; ` start now ` starts it whatever the room, like `Enter` on it. A running row says how long it has run and what its tree uses. There is no footer button: a turn that waits is the normal case, not a problem to show.

Settings › Machines holds `heavy_memory` (`a command needs`) and `heavy_low_priority` (`at low priority`) in their own section, `Heavy commands`, beside this computer's other memory setting. Neither is shared with a colleague (`settings/share.rs`): both describe this computer.

## Bots

A bot cannot run a program through cornercase (`bots::NO_HEAVY`), closed on three layers like the other closed commands ([Bots › Boundary](bots/boundary.md)): the CLI's guard (`cli/guard.rs`), the agents' denied rules (`bots::denied_commands`, `Bash(cornercase heavy:*)` and the other agents' forms) and the server's `CLOSED` table. The whole `heavy` command is closed, the list included: the issue only asks that a bot run no program, but closing the whole command is simpler, fails closed, and the denied rules match the prefix anyway. A person whose own agent may run every `cornercase` command (`Bash(cornercase:*)`) lets it run any program through `cornercase heavy --`: the docs warn about it.

## For programs

The `heavy` request (feature `heavy`, stream `heavy` v1) takes `action`:

- `take` with `{command, pid, memory?, folder?, inside?}` streams turn lines: the first answers at once, `{"turn", "state": "waiting", "waiting": "…"}` or `{"turn", "state": "running", "lower"?: true}`, then a line every 30 s while it waits and one when it starts. A connection holds one turn (`conflict` for a second).
- `list` answers `{"turns": [...]}`, each with `turn`, `state`, `command`, `needs`, `memory` (what its tree uses, once measured), `since`, `started`, `waiting`, `position`, `place`, `folder` and the pane's ids.
- `start` with `{turn}` starts a waiting one now (`not-found`, `conflict` when it runs).

The `events` stream carries a `heavy` event (`waiting`, `running`, `ended`) with the command, its needs and the short reason, and the pane's ids when it runs in a pane. The log names the action, the number of words, the pid and the memory, never the command's words, which may hold a secret.

## Checked and left out

- Checked with the end-to-end tests on macOS 26 (Apple silicon): the exit status, the output, `CORNERCASE_HEAVY`, a missing program, the no-server line, a second command that waits, says why and starts by hand, `SIGTERM` passed on (`cornercase heavy` ends by it and its command is gone), `SIGKILL` of a waiting or a running one freeing its place, a bot refused before anything runs, and the nice value with the setting on and off. The Windows priority class is checked by a unit test that runs only there. Linux and Windows run the same tests in CI; Windows was not tried by hand.
- Left out: learning what a command needs or how long it takes (#996), telling a flow's agents to use it (#997), idle agents (#998), the CPU in machine picks (#1000), turns across machines, the turns in `status` or `watch`, a footer button.
