# Heavy commands

Code: `heavy.rs`, `heavy/measure.rs`, `heavy/learned.rs`, `heavy/pass.rs`, `app/heavy.rs`, `app/heavy/learning.rs`, `app/control/heavy.rs`, `control/heavy.rs`, `cli/heavy.rs`, `cli/args/heavy.rs`, `cli/help/heavy.rs`, `os/process.rs`, `os/process/windows.rs`, `processes/dialog/turns.rs`, #995, #996

`cornercase heavy -- COMMAND` runs a test, a build or anything else that needs a lot of memory or CPU once this computer has room for it, one start at a time. Several agents that start their tests together overload a laptop: everything slows, the window too, and tests fail on their timeouts. The server only hands out turns; the command runs in the caller's own process, with its own output, input, signals and exit status, as without the prefix.

- **cornercase never needs to know a project's technology** (epic #1001). Nothing in the code names a tool, a language or a test runner: no list of commands, no match on a command's words. A command is only the user's text, shown back to them. Recognising heavy commands without the prefix, or setting a tool's number of workers, was left out for that reason.
- **The server gives turns; it never runs, stops or limits a command.** Suspending a command that started (SIGSTOP, job objects, cgroups) was rejected by the issue: a suspended test fails on its timeouts. A command that started keeps running whatever happens next.
- **A turn lives exactly as long as the connection** that asked for it. `cornercase heavy` holds its link until its command has ended; a killed `cornercase heavy`, a closed terminal or a crash frees the turn with no message (`App::forget` → `forget_heavy`). No file keeps a turn, so a server restart forgets every turn.

## When a turn is given

`Turns::decide` (`heavy.rs`, pure, with a clock the caller gives) looks at the head of the line, then the next, and stops at the first that must wait and that nobody may pass (see Going ahead). First come first served otherwise: a command behind a big one that does not fit waits too, unless its own runs show it can go ahead without delaying the big one.

1. **Nothing runs**: the head starts, whatever the reading says. A command that needs more than the computer has still runs, alone; refusing it would only block the line.
2. **Pressure** (#994): when memory or CPU is `high` or `critical`, it waits. The levels are the shown ones (`here_pressure`), with #994's own delays, so a wait for pressure lasts at least the minute a level takes to fall. A **short** head (its own runs took at most 10 s) is not held by CPU at `high`: a few seconds more of a busy CPU cost little, and a short command that waits a minute for the level to fall costs a lot. Memory at any raised level and CPU at `critical` hold everyone.
3. **The free memory is unknown** (a reading that failed): it starts. Without a number there is nothing to wait for, and waiting for ever is worse than starting.
4. **The newest running turn that is not measured has not settled**: it waits. A command's memory grows for a while after it starts (a test runner forks its workers, a compiler loads its crates), so what a command uses in its first seconds says little. A turn whose need is its own measured peak (`measured`) is not waited for: its need already counts what it will grow to. A `similar` turn's or a `given` one's is, since neither was measured for that command.
5. **Room**: `free = available − Σ (max(needs, peak) − used)` over the running turns: the available memory less the part of each running turn's need it has not used yet (what it already uses is gone from `available`). It starts when its `needs` fits in `free`.

## Going ahead

A waiting command may start before the first in line (`heavy/pass.rs`), as Slurm's backfill does, when all of these hold:

- **Its own runs are known**: its time comes from its own measured runs, never a similar command's, so a guess of how long it takes is the command's own.
- **The first in line waits for room**, or for CPU at `high` and the command is short. Never under memory pressure, CPU at `critical` or while the newest start that is not measured settles, whatever the first in line waits for (a busy CPU puts its reason first, but the growth of that start is still unknown): those are waits for the computer, not for room.
- **It fits now** in the free memory.
- **It does not delay the first in line**: the server works out when the first in line can start from the running turns' expected ends (`started + takes`, only for those with their own figures and not yet overdue), each end freeing `max(needs, peak)`. The command goes ahead if it ends before then, or if the memory free then covers both. When a running turn's end is unknown, only a short command goes ahead.
- **The first in line has not been delayed for a minute already**: a command can run longer than its runs said. The first in line counts the time it was held by the commands that went ahead of it (when they still run and the memory they hold, or a busy CPU, is what it waits for); past 60 s nobody else passes it, and it starts once they end. The limit stops new passers, not the ones already running: one that runs far longer than its runs said still holds it until it ends, so the docs never promise a minute at most. Right guesses never count. The time is counted from one decision to the next whenever the first in line was held at the first of them, so a passer that ends between two decisions still counts up to its end.

A command that went ahead is never waited for to settle (rule 4 skips it): its need is its own, measured or given with its own runs known, and a `--memory` one settling after the turn it passed ends would hold the first in line for up to a minute, outside the limit above.

Only the first in line is protected, as Slurm's backfill does by default: the ones behind it may start a little later. A reservation for every waiting turn was not done: it needs a plan of the whole line's future, for a gain the first in line already has. A turn started by hand is nobody's passer.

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
| Quick samples | 500 ms for the first 4 s of a start | A command of a few seconds would otherwise be sampled once or never, and nothing would be learnt from it. Pulled in at each start. |
| Runs enough | 3 | "A few runs": one can be the odd first build, two cannot tell which is odd. Under 3, a command borrows a similar one's figures or takes the default. |
| Runs kept | 8 | The runs looked at. The estimate is the highest of them, so an odd run leaves after eight more. |
| Margin | 20 %, memory and time | Over the highest run kept. A peak between two samples is missed; the margin covers it. |
| Floor | 256 MiB | The least a measured command counts: a command of a second or two is sampled once or twice and reads low. |
| Commands kept | 512, and 90 days | Per file; the least recently run goes first, and a command not run for 90 days is dropped when the file is next written. |
| Digest | 8 bytes (16 hex characters) a word | Enough to tell 512 commands apart, short enough to keep the file small. |
| Short | 10 s | "A few seconds": what may go ahead under a busy CPU or of a run whose end is unknown, and the head CPU at `high` does not hold. |
| The first in line's limit | 60 s | How long commands that go ahead may delay it before no more go ahead: about as long as a start may settle. |
| Priority on Linux and macOS | `setpriority(PRIO_PROCESS)` to 10 | The default of `nice(1)`. 19 was rejected: under full load the command would hardly run and its tests would fail on their timeouts, the reason the issue rejects suspending. `PRIO_DARWIN_BG` was rejected: it throttles disk and network too. |
| Priority on Windows | `BELOW_NORMAL_PRIORITY_CLASS` | Inherited by what the command starts. `IDLE_PRIORITY_CLASS` was rejected for the reason 19 was, and `PROCESS_MODE_BACKGROUND_BEGIN` for the reason `PRIO_DARWIN_BG` was. |

## What is measured

The server learns the command's process from the caller's own pid, sent in `take`, and measures the tree under `cornercase heavy` (`heavy/measure.rs`: `process::listing`, the footprint of the root and its descendants). No second message is needed once the child exists, and the few megabytes of the wrapper do not matter. A tree over 256 processes (`process::tree`'s cap) is measured short; its `needs` is the floor. A command whose memory jumps at its very end (a link step, say) is seen only when it jumps: the issue's own limit.

## What is learned

When a turn ends the server keeps the run's **peak** (the highest measure of its tree) and its **duration** in `heavy.json`, beside `session.json` (`x.heavy.json` beside a private instance's `x.json`, so it never overwrites that session) (`heavy/learned.rs`, written off the loop with `persist::write`, 0600). Each save is a numbered snapshot written under one lock, and a snapshot older than the last one written is dropped, so the server's shutdown can write the latest one itself (a run recorded or a forget made while a save ran would otherwise be lost) without a late, older save overwriting it. A save that fails leaves its change unsaved, so the next save or the shutdown writes it again (no retry at once, which a full disk would turn into a loop). The turns that wait are given their figures again as soon as a run is recorded, before the next start is decided, as after a forget: a run that used far more must not let the next one of that command start on the old figure (a `--memory` turn keeps its memory). After 3 runs a command's need is the highest peak of its last 8 runs plus 20 % (at least 256 MiB) and its duration the longest plus 20 %; `--memory` still wins for memory, and the duration is said anyway.

- **A run counts only when it ended well.** `cornercase heavy` sends `end` with `ok` on its held connection once the command exits, and waits for the answer (3 s at most, so a server that hangs cannot keep the command's exit status from its caller; past that the run is cut), so the run is recorded before it exits and the next command already sees it. The server cannot see an exit status otherwise: a turn ends when its connection closes. A close without `end` is a **cut** run (Ctrl+C, a killed `cornercase heavy`, an older client).
- **A failed or cut run never adds a run**: it may only raise the newest run kept to its own peak and time, so it can raise the estimate (the command proved it can use that much) and never lower it nor count towards the 3. A suite failing for days is therefore not learnt from failures alone: a compile error after 3 s looks the same to the server as a failing suite. Counting every run and trusting the highest of 8 was rejected: eight fast failures in a row would lower the estimate.
- A run never read (no sample, a command of under about half a second) or with no words records nothing, and such a command keeps the default.

## Recognising a command

A command is its project and its words, never its tool (epic #1001): the same table serves `./run-tests` and any other.

- **Paths are hashed as their bytes** (`as_encoded_bytes`), never as text, so two folders whose names differ only in bytes that are not UTF-8 stay two projects.
- **The project** is the repository's common git dir (`git::shared`, read from `.git` and `commondir`, no git process) when the folder is in one, so every worktree of a repository, made by cornercase or not, shares what was learned. Outside a repository it is the known project or workspace that holds the folder (its project's path), else the folder itself. The folder is the one `take` sends (the caller's current folder), else its pane's workspace.
- **The folder inside the worktree** joins the key: in a monorepo the same words in two packages are two commands.
- **The key is a chain of digests**: `seed = SHA-256("cornercase heavy 1\0" ‖ project ‖ "\0" ‖ folder)`, each word's link `SHA-256(previous link ‖ word)`, and the file keeps the first 8 bytes of each. A word's digest depends on the project, the folder and every word before it, so the same word elsewhere has another digest. Someone with the file can check a guess of a short word only when they know the project's path, the folder and every word before it; they can never read a word back. No word, path or fragment is written: the file holds digests and numbers only, and the log names the numbers only.
- **A similar command lends its figures**: a command with fewer than 3 runs takes those of the known command of its project whose words share the longest beginning with its own (one word at least), the higher memory on a tie. So `./test login` starts from `./test`'s figures. They count for memory at once, as the issue asks, though they can be too low (`./run lint` lending to `./run build`); a similar turn still settles before the next starts and never goes ahead of the line.

## Forgetting

A ` forget ` row button on a turn whose figures were learned (`measured` or `similar command`) forgets the command they came from; `cornercase heavy forget -- COMMAND` forgets that command of this folder's project, and `cornercase heavy forget` everything. The file cannot list commands by name (it holds digests), so there is no list to pick from. The turns that wait are given their figures again at once (a similar command's, the default, or still their `--memory`), so their rows say `(default)` and the line counts that from then on. A running turn keeps its figures and records its own run when it ends; its row keeps its text but loses ` forget ` once nothing is left to forget. Each turn keeps the command its figures came from, so ` forget ` on a row forgets that one even when the store has changed since (a running turn whose own runs were forgotten offers no ` forget ` and never forgets a similar command in their place). When the figures came from a similar command, the toast says `forgot what was measured for a command similar to {command}`: the file holds digests, so the other command cannot be named.

## The command

- **Every failure before a `running` line runs the command at once and says why**, on stderr with `cornercase: `: no server, a server without the `heavy` feature (an older one), a refusal, a server that stops while it waits. `heavy` is a prefix to keep in scripts and CI, so it must never stop work. A server restart therefore lets every waiting command start together: rare, and never worse than without the prefix. Reconnecting to keep a place was left out.
- **The priority is lowered only with a turn**: the setting is the server's, and CI, which has no server, wants its full speed. On Unix a `pre_exec` lowers the child only when its priority is above 10 (a nested call, or a shell already at 15, is left alone), and an error never stops the command.
- **Signals**: `SIGTERM` and `SIGHUP` sent to `cornercase heavy` are passed on to the command; `SIGINT` and `SIGQUIT` are only swallowed, since the terminal already sends them to the whole foreground group, the command included, and passing them on would deliver them twice. A command killed by a signal makes `cornercase heavy` die of the same signal (`emulate_default_handler`), so a shell or a CI runner sees the same end as without the prefix. On Windows, `run_in_place`'s console handler leaves Ctrl+C and Ctrl+Break to the child. Limits: a program that sends `SIGINT` to the pid of `cornercase heavy` alone does not reach the command; `SIGKILL` and `SIGSTOP` cannot be passed on, so a killed `cornercase heavy` frees its turn while its command may run on.
- **Exit status**: the command's own. A process exits with one byte on Unix, and a Windows code (32 bits, NTSTATUS included) is cut to its low byte the same way, but a nonzero code whose low byte is 0 (256, `0xC0000000`) becomes 1: a failing run must never read as success to the shell, CI or an agent. A program that cannot start prints `cannot run PROGRAM: …` and exits 127 when it is not found, 126 otherwise, as a shell does. The program is looked up like `process::program::command`, so on Windows `npm` finds `npm.cmd` over `PATH` and `PATHEXT`.
- **Nested calls**: the command gets `CORNERCASE_HEAVY=<turn>`. A `cornercase heavy` inside it sends that turn as `inside`, and the server answers `nested` without registering anything **only when that turn still runs**: a variable left in a long-lived process's environment cannot skip the line. An unknown `inside` is a new turn.
- The `--` is required, so a command's own flags are never read as cornercase's. Running takes no `--remote` and ignores `CORNERCASE_REMOTE` (`Kind::Apart`): a turn is this computer's. For the same reason it is refused on a `requests` line and through the phone's `/cli`, which would run a program for someone else. Turns across machines are left out.
- `cornercase heavy` alone lists the turns and `heavy start TURN` starts a waiting one now, so the Processes dialog's action is reachable outside the window (AGENTS.md).

## The window

The Processes dialog lists the turns first, running ones by start then the waiting ones in line order, only while a turn exists, so the dialog is unchanged otherwise. A waiting row says why in yellow (the queue's waiting colour), where it runs, and what it needs, dim, with where the figure comes from: `1st in line, 1.2 GB free · web-shop › fix/login › zsh · needs 2.4 GB (measured), about 40s`, `(similar command)`, `(default)` or `(given)`, and how long it takes when that is known, rounded up to a whole second (a command of half a second reads `about 1s`, never `0s`). The place comes before the need so that a narrow dialog, or the compact layout, cuts the need first and two `sh -c …` turns can still be told apart: the need's number is also in the memory column; ` start now ` starts it whatever the room, like `Enter` on it. A running row says how long it has run, the same need and what its tree uses. A row whose figures were learned has ` forget ` (see Forgetting); no key does it, so `Enter` stays ` start now `. There is no footer button: a turn that waits is the normal case, not a problem to show.

Settings › Machines holds `heavy_memory` (`a command needs`), `heavy_low_priority` (`at low priority`) and `heavy_flows` (`flows take turns`, see [Flows › Heavy commands take turns](flows/turns.md)) in their own section, `Heavy commands`, beside this computer's other memory setting. None is shared with a colleague (`settings/share.rs`): they describe this computer.

## Bots

A bot cannot run a program through cornercase (`bots::NO_HEAVY`), closed on three layers like the other closed commands ([Bots › Boundary](bots/boundary.md)): the CLI's guard (`cli/guard.rs`), the agents' denied rules (`bots::denied_commands`, `Bash(cornercase heavy:*)` and the other agents' forms) and the server's `CLOSED` table. The whole `heavy` command is closed, the list included: the issue only asks that a bot run no program, but closing the whole command is simpler, fails closed, and the denied rules match the prefix anyway. A person whose own agent may run every `cornercase` command (`Bash(cornercase:*)`) lets it run any program through `cornercase heavy --`: the docs warn about it.

## For programs

The `heavy` request (feature `heavy`, stream `heavy` v1) takes `action`:

- `take` with `{command, pid, memory?, folder?, inside?}` streams turn lines: the first answers at once, `{"turn", "state": "waiting", "waiting": "…"}` or `{"turn", "state": "running", "lower"?: true}`, then a line every 30 s while it waits and one when it starts. A connection holds one turn (`conflict` for a second).
- `list` answers `{"turns": [...]}`, each with `turn`, `state`, `command`, `needs`, `source` (`measured`, `similar`, `default` or `given`), `takes` (whole seconds, rounded up, when known), `memory` (what its tree uses, once measured), `since`, `started`, `waiting`, `position`, `place`, `folder` and the pane's ids.
- `start` with `{turn}` starts a waiting one now (`not-found`, `conflict` when it runs).
- `end` with `{ok}` (feature `heavy-learned`): the turn of this connection ended, well or not; answers `{"ended": turn}`, `not-found` when the connection holds none. The turn leaves the line as on a close, and the later close finds nothing.
- `forget` with `{command?, folder?}` (feature `heavy-learned`): forgets that command of that folder's project, or everything; answers `{"forgotten": n}`.

An older server refuses `end` and `forget` as `malformed`, so `cornercase heavy` checks `heavy-learned` before each: without it a run sends no `end`, and `heavy forget` is refused by name.

The `events` stream carries a `heavy` event (`waiting`, `running`, `ended`) with the command, its needs and the short reason, and the pane's ids when it runs in a pane. The log names the action, the number of words, the pid and the memory, never the command's words, which may hold a secret.

## Checked and left out

- Checked with the end-to-end tests on macOS 26 (Apple silicon): the exit status, the output, `CORNERCASE_HEAVY`, a missing program, the no-server line, a second command that waits, says why and starts by hand, `SIGTERM` passed on (`cornercase heavy` ends by it and its command is gone), `SIGKILL` of a waiting or a running one freeing its place, a bot refused before anything runs, and the nice value with the setting on and off. The Windows priority class is checked by a unit test that runs only there. Linux and Windows run the same tests in CI; Windows was not tried by hand.
- Learning and going ahead (#996) are checked by the unit tests of `heavy/learned.rs` and `heavy/pass.rs` (on a moved clock), the app's request tests and an end-to-end test that learns a command and forgets it.
- Left out: telling a tool how many workers to start, rewriting a command, a per-project setting; a flow's `memory` from what its runs used; commands of under about half a second (no sample reads them); a peak shorter than a sample; idle agents (#998), the CPU in machine picks (#1000), turns across machines, the turns in `status` or `watch`, a footer button.
