pub(in crate::cli) const HEAVY_HELP: &str =
    "Runs COMMAND once this computer has room for it, one start at a time, so that several agents
running their tests or builds do not start them all at once. Put it in front of the command, after
`--`: everything after the `--` is the command's own. Its output, input, signals and exit status
are the command's, as without the prefix; cornercase only decides when it starts.

A command starts at once when nothing else runs through `cornercase heavy`. Otherwise it waits in
line, first come first served, until the last command started has stopped growing (at most a
minute; a command whose own runs were measured is not waited for), memory and CPU are not under
pressure, and the free memory covers what it needs: --memory, else what its last runs used, else
what a similar command of the same project used (the same words, then more), else the Settings
default (Machines › Heavy commands, 3GB). A command that needs more than the computer has still
runs, alone. A short command whose own runs are known may go ahead of the line when it fits and
the first in line would not start later because of it. While it waits it prints why on stderr, at
once and again every 30 s:

  cornercase: waiting for room: 2nd in line, needs 3 GB, 1.2 GB free (running: shop › fix-login › zsh, sh -c ./test)

It runs at a lower CPU priority (nice 10 on Linux and macOS, below normal on Windows) unless
Settings turns that off. A command run inside another one's turn (CORNERCASE_HEAVY names it) does
not wait for itself. Ending `cornercase heavy`, or killing it, frees its place.

With no server running, or a server too old to give turns, the command runs at once and
cornercase says it was not given a turn. Without a command, `cornercase heavy` lists the commands
that run or wait (--json for their fields), and `cornercase heavy start TURN` starts a waiting one
now, as the Processes dialog's start now button does. cornercase keeps only figures and digests
of the words, never the words; `cornercase heavy forget -- COMMAND` forgets what was measured for
COMMAND run from this folder of its project, and `cornercase heavy forget` forgets everything.

Examples:
  cornercase heavy -- ./run-tests
  cornercase heavy --memory 8GB -- ./build --release
  cornercase heavy
  cornercase heavy start 3
  cornercase heavy forget -- ./run-tests";
