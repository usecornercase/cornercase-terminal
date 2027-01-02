# Changelog

Every pull request that changes the app adds a section here for its new version. The section becomes the notes of the GitHub Release and shows up in the app's update dialog, so write it for users.

## 0.14.42

- **Every bot has a face.** A [botijo](https://zamarrowski.github.io/botijo/), by Sergio Zamarro, shows in the Bots page's lobby, in the header of the bot's chat and, when there is room, on its card. It shows what the bot is doing: thinking, working, waiting for a secret, glad about an answer you have not read, or upset by a failure. It moves when that changes or when you point at it, and otherwise stays still.
- **Choose the face**: one of eleven, in the **Look** row of the bot's form or with `cornercase bot new` and `bot edit --look ghost`. Every window shows the same one. `--look default` goes back to the one its id gives.
- Faces need a terminal with 24-bit colour. Elsewhere the Bots page looks as it did.
- For programs: `look` in `bot list --json`, `status --app` and the `bot` events says the look in use (feature `bot-look`).

## 0.14.41

- Some tests that sometimes failed on a busy machine (starting a flow on another machine, two windows sharing a tunnel, ending a flow's run and closing an agent's tab) now wait for what they check. Nothing changes in the app.

## 0.14.40

- **Accented text copied from a new pane on macOS keeps its accents.** When the server starts without a locale, programs such as `pbcopy` now read `devolución` as UTF-8. Linux panes also use UTF-8 when available. cornercase respects any locale you set.

## 0.14.39

- **Codex tabs return to their own conversations after a restart, also when several share a folder.** A tab opened with `codex resume <id>`, as cornercase does when it restores one, can keep its chat even when other tabs share its folder, and on macOS Codex can also tell cornercase which chat a tab shows. Two new chats in the same folder that cornercase cannot tell apart open as shells instead of risking the wrong conversation. Where Codex does not report its chat, as on Linux and Windows, an old chat picked inside Codex (with `/resume` or its picker) is no longer identified in a tab started with `codex resume <id>`, as restored tabs are, or once cornercase has seen Codex in another folder on that account, so that tab restarts as a shell. In a tab started with `codex resume <id>`, such a chat, or a `/new` one beside a second Codex in the same folder, does not replace the first at once: for up to about a minute, until Codex's app-server closes the first chat, a restart can still bring it back.
- When cornercase sees a Codex conversation change or disappear while an account move waits or copies files, it skips that pane instead of restarting it in the previous chat. If Codex has yet to show the switch, the previous chat can still move. Check the pane's `conversation` in `cornercase status --json` first.
- A Codex prompt written after `--` that reads like an option no longer comes back as the agent's mode after a restart, a reopened agent or an account change.

## 0.14.38

- **cornercase is light over ssh, on a slow connection too.** The server now sends your terminal no more than it has had time to show, so keys no longer wait behind screens that are still on their way. On a line of 50 KB/s and 150 ms, a key typed while a build printed its log took 3 seconds to show, or never did; now it shows as soon as in a quiet window. When the line cannot keep up, you see the latest screen instead of every one in between.
- **Screens take far fewer bytes.** Only the cells that changed are sent, in the shortest form your terminal takes, and a pane, a list or a side panel that scrolls moves the rows already there. Turning the wheel through a pane's history sends 10 KB where it sent 239 KB in a terminal that can scroll some of its columns alone, as Ghostty does, and about half of what it was in the others, tmux among them. A window where nothing happens sends nothing.
- **`cornercase remote` compresses what it receives**, whatever your ssh config says, and so do machines' tabs and the commands with `--remote`. Both computers need this version. If you open `cornercase` inside your own `ssh` session, `ssh -C` does the same where the server supports it.
- **Moving the mouse over a `cornercase remote` window no longer holds up what you do next.** Every cell the pointer crossed and every step of the wheel was a packet of its own to the other computer, and on that same line a key typed right after took up to twice as long to show. Now they go together, 50 times a second at most; keys and clicks go at once.
- **A machine's tab in your window, and `cornercase --remote … surface`, keep up in the same way**: on a slow connection there are fewer updates, each with the screen as it is by then.
- **Coming back to the window no longer clears it first**: it is redrawn in place, without a flash.
- **A terminal more than a second away gets its own colours**: cornercase waits for its answer up to 2 seconds at start, not 1, and one that comes later still makes the window keep pace.
- **`Esc` no longer types stray characters when something arrives together with it.** On a slow connection a key and the mouse's next move often come in one piece, and the program in the pane got `[<35;50;12M` typed after its `Esc`.
- **Emoji no longer leave stray letters behind** where the terminal gives them another width than cornercase does, as tmux does with `⚠️` and `❤️`.
- **For programs that read the socket themselves**: the first line of `surface` has `"paced": true`. A program that answers it is sent no more than it can take, over ssh too; one that does not works as before.

## 0.14.37

- **A Claude Code agent no longer loses its conversation for an instant.** Claude Code rewrites its session file in place, and when cornercase read it half written it took the agent for one with no conversation until the next read, half a second later. Changing its account in that moment started a new conversation instead of resuming it, closing it left nothing to reopen, and its model and context line could blink.
- **An agent started after a worktree's setup no longer misses its prompt.** When the shell was slow to start, cornercase could type the prompt before an agent other than Claude Code had drawn its first screen, and the prompt was lost or answered its trust question. On a computer loaded enough to stall cornercase itself, any agent could get its prompt before cornercase had looked at it, and a lost one was reported as sent.

## 0.14.36

- **A flow of your own queued with `--when-free` (or ` when there is room `) no longer fails as "there is no flow named".** The queue looks the flow up again each time it checks for room, and when your flows folder could not be read at that moment (for instance when the server had run out of open files), it saw only the built-in flows and gave up on the run. Now the entry keeps waiting, says `cannot look for the flow … cannot be read (…)` as why it waits, and starts with its flow once the folder reads again.
- **`flow run` (on an issue too, and with `--machine auto`) and `flow export` say when your flows could not be read**, rather than that the flow does not exist: `cannot look for the flow …: <folder> cannot be read (<reason>)`. While your own folder cannot be read they say so for a built-in flow too, since a flow of yours of the same name would replace it.

## 0.14.35

- **The conversation of an opencode 2 agent can be read again.** opencode 2 keeps its sessions in other tables and behind a background service, so cornercase found no conversation: `cornercase read --messages` and `--last-message` failed, the phone app showed an empty chat, and `cornercase send --enter` said `not confirmed` for a prompt opencode had taken. All of them work now, also with `opencode --standalone`, and opencode 1 works as before.
- An opencode 2 tab shows its model's id on its second line, without a percentage: opencode 2 no longer keeps its list of models where cornercase can read it.

## 0.14.34

- **The Flow panel's ` stop… ` asks whether to pause or end a run.** **pause** closes the workspace's agents as **close agents** does, keeping the run whole so the workspace's **`▶`** resumes it and every role whose saved conversation can resume; missing or non-resumable roles start a new conversation. **end run** closes the team for good as **close agent** does, so it cannot be reopened. The dialog names both outcomes, the turns it cuts, the roles that start over and what else stops (marking what only one choice stops), and asks again if new agents joined meanwhile.
- **`cornercase close --agent` says when a flow run ends**: its check text and a warning on stderr (and in `--json`) point at `agents close --workspace` and `--keep`, and the CLI help and the old-server refusal say so too.

## 0.14.33

- **Many tabs no longer lock commands out of the server.** Every shell holds a few files open, and on macOS the server kept the limit of 256 open files it was started with, so at about 80 panes it turned away every new connection: `cornercase status` and other commands failed with "the cornercase server stopped before answering", while the open window kept working, and a restart brought back only some tabs. The server now raises its own limit when it starts (to 10240 on macOS), however it is started.
- **`server.log` says the limit in use** (`open files limit=… was=…`), and says, at most once a minute, when the server runs out of open files and turns connections away.

## 0.14.32

- Two tests of starting an agent with a mode and a model, and one of opening a file from the changes panel, no longer fail now and then by reading the fake agent's or editor's output before it is fully written. Nothing changes in the app.

## 0.14.31

- **Let idle agents sleep to free their memory.** **sleep** in a tab's ` ⋯ ` or an agent's row menu ends the agent's process and everything it started (its MCP servers, language servers, background commands), and keeps the pane with its last screen, dimmed, under ` claude is asleep ` and a ` wake ` button. Its row shows `☾` in the colour of the status it had, and the toast says how much memory it freed.
- **Nothing is lost by sleeping.** An agent that is working, waiting for you, showing a dialog or on screen stays awake, and so does one that started a program listening on a port, shares its shell with another program, has a task scheduled with Claude Code's `/loop`, holds a draft, has a message on its way, or cannot resume its conversation (opencode never sleeps). When cornercase cannot read its ports and processes, it stays awake too. The toast says why.
- **It wakes when you need it**: click ` wake `, choose **wake**, type in its pane (that key is dropped, so type again once it is back), or send it a message with `cornercase send`, which goes once the agent is back. It resumes in the same pane, in its own conversation; a flow's role with its role.
- **Or let them sleep on their own**: Settings › Agents › **sleep idle agents** (`sleep_idle_minutes`, off by default) puts an agent to sleep after that many minutes with its turn over, off screen and untouched. Time the computer spends asleep does not count, and the orchestrator of a running flow never sleeps on its own.
- **A sleeping agent stays asleep across a restart** of the server, without starting its shell.
- **For programs**: `cornercase agents sleep` and `cornercase agents wake` (`--workspace`, `--worktree`, `--tab`, `--pane`), the requests `agents-sleep` and `agents-wake`, a pane's `asleep` in `status --json` and `status --panes`, and the feature `agent-sleep` in `cornercase contract`. Bots cannot ask them; their `send` wakes the agent they write to.

## 0.14.30

- **Flows tell their agents to take turns for tests and builds.** Every role of every run, and its orchestrator, is told to put `cornercase heavy --` in front of builds, full test suites and project-wide checks, and how to wait for a turn without giving up on it, so several flows on one computer no longer run them all at once. Built-in flows, your own and flows saved by older versions get it with nothing to change.
- **The Flow panel says `waiting for room`** in yellow where a role's agent goes while its command waits for its turn, and `cornercase flow runs` says `working, waiting for room`.
- **Settings › Machines › Heavy commands › flows take turns** (`heavy_flows`) turns it off; it is on by default.
- **For programs**: a role of `flow runs` has `turn`, with its id and `waiting` or `running`, while its pane holds a turn, and the feature `flow-turn`.

## 0.14.29

- **`auto` prefers a calm computer.** `--machine auto` and the `run on` row's **auto** now read how each computer is doing: among the ones with room for the start, a machine whose memory struggles comes last, then one whose CPU does, then the most free memory wins. A calm machine with 6 GB free is chosen over one with 11 GB and `cpu high`.
- **A computer whose memory or CPU is critical is never picked**, this one included. When that leaves no room, the refusal names it: `no machine has 6 GB free (best: mac, 4.1 GB) · vps cpu critical`.
- **The choice says how the machine is doing**: `auto → vps (11 GB free, cpu normal)`, or `memory high, cpu high` while it struggles. A machine on a cornercase that doesn't report these levels yet is compared by its free memory alone, as before.
- **Entries that wait for room don't start on a critical computer.** Their row says why (`waits 3m · needs 4 GB · this computer cpu critical`), and they start once the level has fallen. **start now** and `cornercase queue run` still start one at once, whatever the pressure.
- **`flow run --machine NAME` still starts on a critical machine** when the flow fits, with a warning: `vps's cpu is critical; the flow starts there anyway`.
- **Settings › Machines shows this computer's levels too** while it struggles: `0.14.29 · 6 GB free of 16 GB · cpu high`.
- **For programs**: a waiting entry's `waiting.pressure` in `queue list` and `status --app` lists the computers left out for their pressure, and the feature `auto-pressure` in `cornercase contract`.

## 0.14.28

- **`cornercase heavy` learns what each command uses.** When a command ends well, cornercase keeps the most memory it used and how long it took. After 3 runs, its turn counts what it measured (plus 20 %) instead of the 3 GB default, says about how long it takes, and no longer makes the next command wait for its memory to settle. One unusual run leaves the estimate after 8 more; a failed run or one you stopped with Ctrl+C never lowers it.
- **Every worktree of a project shares what was learned**, and a command not run 3 times yet starts from the known command of its project that shares the most words at its start: `./run-tests login` starts from `./run-tests`.
- **Short commands go ahead of the line** when their own runs show they fit and the command first in line would not start later because of them. If they run longer than their runs said, nobody else goes ahead after a minute of such a delay.
- **Processes says where each need comes from**: `needs 2.4 GB (measured), about 40s`, `(similar command)`, `(default)` or `(given)` for `--memory`, and ` forget ` on a learned one forgets it. `cornercase heavy` says the same, and `cornercase heavy forget [-- COMMAND]` forgets one command or all.
- **Nothing but figures is kept**: `heavy.json` beside your session holds digests of the words and numbers only, never the words themselves.
- **For programs**: the `heavy` request's `end` and `forget` actions, `source` and `takes` in its list, and the feature `heavy-learned`.

## 0.14.27

- **Tests and builds take turns with `cornercase heavy`.** Put it in front of a heavy command, `cornercase heavy -- ./run-tests`, and it starts once this computer has room for it, one start at a time, so several agents running their tests together no longer overload it. The command runs in your terminal as before: its output, input, Ctrl+C and exit status are its own.
- A command starts at once when nothing else runs through `cornercase heavy`. Otherwise it waits in line until the last one started has stopped growing (at most a minute), memory and CPU are not under pressure, and the free memory covers what it needs: `--memory 8GB`, or **a command needs** in Settings › Machines › Heavy commands (3 GB). While it waits it says why on stderr, at once and every 30 seconds: `cornercase: waiting for room: 2nd in line, needs 3 GB, 1.2 GB free (running: web-shop › fix-login › zsh, sh -c ./test)`.
- **It runs at a lower CPU priority**, so the window, your agents and your shells stay quick: `nice` 10 on Linux and macOS, below normal on Windows. Settings › Machines › Heavy commands › **at low priority** turns that off.
- **It never stops your work**: with no cornercase server running, or one too old to give turns, it runs the command at once and says so, so you can keep it in scripts and CI. A `cornercase heavy` inside another one runs within its turn.
- **Processes lists the turns first**: what runs, for how long and what it uses, and what waits and why, with **start now** (or `Enter`) to start a waiting one whatever the room. `cornercase heavy` lists them in a terminal and `cornercase heavy start 3` starts one.
- A bot cannot run a program through cornercase: `cornercase heavy` is refused to bots.
- **For programs**: the `heavy` request (`take`, `list`, `start`), its stream of turn lines, a `heavy` event on `events`, `CORNERCASE_HEAVY` in the command's environment, and the feature `heavy` in `cornercase contract`.

## 0.14.26

- **cornercase says when your computer struggles for memory or CPU.** Not how much is used, but whether work is waiting for it: while it lasts, a button joins the `More ▴` row, `memory high` in yellow or `cpu critical` in red, and a click opens Processes sorted by what is short, the heaviest pane first. When the row is short, `memory` shortens to `mem`: at the default sidebar width, critical memory reads `mem critical`. The button takes the place of `queue 3` when both don't fit (the count stays in the `More ▴` menu). In the icon bar it is a warning sign above the machine and Help.
- A short spike draws nothing: memory shows after 20 seconds, the CPU after a minute, and both go a minute after the pressure ends. Busy cores alone are not pressure; only work that waits is.
- **When a level turns critical, cornercase names the pane behind it**, once per episode, in a toast and a desktop notification: `memory is critical on this computer: web-shop › fix-login › claude uses 5.2 GB` (when no pane is a real part of the load, at least one core or a tenth of the memory, it stops after `this computer`). Settings › **pressure notice** turns that notice off; the button stays.
- It reads what each system offers: pressure stall information on Linux, the kernel's memory pressure and paging on macOS, and available memory, the system's commit limit and the processor queue on Windows. On Linux without pressure stall information, only tasks that wait for a CPU count, never tasks waiting on a disk.
- **Your machines say theirs too**: a linked machine's row in Settings › Machines and in `cornercase machines` adds ` · memory high` while it struggles, from the same reading as its free memory, for two minutes after that reading.
- **For programs**: `here.pressure` and each machine's `pressure` in `machines` (`normal`, `high`, `critical` or `unknown` for `memory` and `cpu`), a `pressure` notice on `events --notices` with `resource` and `level` and, when it turns critical, the heaviest pane if there is one, and the feature `pressure` in `cornercase contract`.

## 0.14.25

- **Starting a flow says when this computer has no room for it.** cornercase already checked the memory of your other machines before a flow started there; now it checks this computer too. When there is less room than the flow needs, the Start a flow dialog says so in red (`needs 6 GB, 2.1 GB free here (8 GB reserved by 2 runs)`) and offers two buttons in place of **start**: **when there is room** puts the run in the queue, with its prompt, branch, workspace name and accounts, and it starts here once there is room; **start anyway** starts it now. What a flow needs is its `memory`, or **a start needs** in Settings › Machines (4 GB unless you change it).
- **`cornercase flow run` warns when there is no room here.** The run still starts and the exit status is still 0, with a warning on standard error: `this computer has 1 GB free and the flow needs 4 GB; it starts anyway: --when-free waits for room, --ignore-memory skips this check`. A later release may refuse it instead, with status 8, so a script that must start its run should pass `--ignore-memory`, which no longer needs `--machine`.
- **`cornercase flow run --when-free`** starts the run if it fits and nothing else waits for room, and otherwise queues it for this computer and prints `queued ID`. `cornercase queue add --when free --machine 'this computer'` waits for this computer only.
- **The queue's form says where a waiting entry starts.** An entry that waits for one computer now shows `starts on this computer when it has room, in turn`, or your machine's name, instead of `starts on the machine with room, in turn`.
- Plain agents, empty workspaces, routines and entries with a time start as before, and so does everything when this computer's memory cannot be read.
- **For programs**: `when_free` in `flow-run` (answered `{"queued", "reason"}` when the run was queued), `warning` in its answer, `workspace_name` and `this computer` in the queue's `add` and `edit`, and the feature `flow-when-free` in `cornercase contract`.

## 0.14.24

- **A Claude Code role in a flow keeps its persona after a compaction.** Claude Code now starts with the persona as part of its system prompt (`--append-system-prompt-file`, on the run's copy), so it stays when its context is compacted, and also when the role resumes after a restart, a reopen or an account change. Its prompt no longer asks it to read the file and read it again after a compaction.
- The other agents (Codex, Gemini CLI, opencode, Grok Build, Cursor CLI, GitHub Copilot CLI and Vibe CLI) have no flag that adds a file to their system prompt, so they keep reading the persona from the run's folder as before.
- A Claude Code role whose arguments (its own, or the ones you set for every Claude Code launch) already pass `--append-system-prompt-file` keeps that file and reads the persona from the run's folder instead, since Claude Code takes only one such file.

## 0.14.23

- **For programs**: a structured request (one with `contract` or `boot`) that writes out an optional field as `false` or `null`, such as `flow-run`'s `close_when_merged` or `free_builds`, a plugin action's `item` or a `flow-import`'s `synced_from`, is no longer refused with `unknown-field`: a field the request knows is never refused as unknown, whatever its value. A key the request does not know is still refused, with its path.

## 0.14.22

- **Personas go with your flows to your machines.** `flow sync` (and **sync** / **sync all** in Settings → Flows) now sends the personas a flow follows along with it, so the flow no longer lands on the machine unable to run. A persona the machine lacks is imported there first; one it already has with the same text is left alone; and one it has under the same id with a different text is **never replaced**: the result names it, and the flow follows the machine's copy until you replace it there with `persona import --replace`.
- `flow run --machine` does the same for the flow it starts there: the personas that flow follows and the machine lacks are sent first, and the command says what it sent or kept.
- A machine on a cornercase without personas still gets your flows, as before, and the result says the personas were not sent.
- `cornercase flow sync` prints what became of the personas under each machine, and exits with status 1 when a persona could not be sent, since a flow that follows it would be refused there.
- **Search the persona catalogue.** On the Personas page's import, type to filter the list by name, description, id or division; Esc clears the filter. Checking a division while filtered checks only the personas shown.
- **Division icons and colours.** The catalogue shows each division in the colour its `divisions.json` gives, and, when the window draws Nerd Font icons, with its icon (agency-agents' divisions all have one).
- **For programs**: the `flow-sync` answer and a relayed `flow-run` answer carry `personas` (`sent`, `same`, `differ`, `failed`, `error`) when a flow follows some, and `persona import --catalogue --json` gives each division its `color`.

## 0.14.21

- **A Claude Code session with a name no longer reads as showing a dialog.** Claude Code writes a session's name into the top line of its input box (`──────────── Mando ─`), and cornercase did not recognise that box: for as long as the session kept its name, `cornercase status` said `dialog open` (`dialog: true` in the JSON) with nothing but the input box on screen, and `cornercase send` refused the pane unless `--force`. The box is now recognised with a name in its top line, so `status`, `send`, a text held while you type, `paste-file --undo` and the feedback survey's check work in a named session as in any other.

## 0.14.20

- **An account in use is no longer removed.** Settings › Accounts, `cornercase account remove` and the `account-remove` request now refuse an account that an open pane, a workspace's closed agents, a queued agent, a bot, a profile, the recap or the default uses, and name them (``the claude account `work` is in use, so nothing was removed: panes 3 (shop › main) and 7 (shop › fix-login) use it; it is the default``), with the command that frees each one for that agent. In Settings › Accounts the message is shorter and red, and the cursor stays on the account. Before, agents running on the account kept writing while its folder was deleted: the removal failed halfway and left the account without its memory, settings, plugins and history, still listed and marked `(in use)`. A profile or the default that names an account is no longer cleared silently by its removal: change it first. A queued start meant for another machine does not hold this computer's account of the same name.
- Removing an account sets its folder aside first and then deletes it; if the deletion fails, the folder goes back where it was and the error says so (the files deleted before the failure are gone, and if even putting it back fails, the folder stays under its `~removing-` name and the error says where).
- **For programs**: `account-remove` answers `conflict` for an account in use, with the message above.

## 0.14.19

- **The files search says what it searches.** The lone icon at the right of the files panel's search bar is now a switch, ` text ` ` names `, with the search in use lit, also while you type. Click **names** to find a file by its name, and **text** to search inside the files again.

## 0.14.18

- **A merged flow run closes even when an agent is still at work.** A run started with `--close-when-merged` used to close its agents only once none of them had worked for 3 minutes. So an orchestrator still waiting on the checks of a pull request that had already merged kept its team open, and with `--free-builds` its build folders too, for as long as it waited. Now, 10 minutes after cornercase sees the merge (a pull request it saw open first), the team closes anyway, as `agents close --force` does, and typing in one of its agents starts those 10 minutes over. The toast and the `flow-merged` message say how many turns were cut (`5 agents closed, 1 turn cut`), and reopening the agents tells the orchestrator which. A shell you opened in the team's tabs, someone typing in one of its agents, or an agent of your own that is at work or cannot resume still keeps it open.
- `cornercase flow runs` says `pull request merged: closing its agents` once a run's pull request merged, and `agents close` without `--force` says when the run's pull request is merged.
- **For programs**: `merged` on each run of `flow runs --json` and `--follow`, and the feature `flow-run-merged` in `cornercase contract`.

## 0.14.17

- **Every agent says where it runs.** With machines in Settings › Machines, the agents section now tags this computer's agents too (`▭ mac`), the way a machine's agents show `☁ vps`, so a row never leaves you guessing where it runs. Name this computer on its row of Settings › Machines (`Enter`, letters, digits, `.`, `_` and `-`); without a name it uses its host name. With no machine shown, nothing changes.
- **For programs**: `computer_name` in `cornercase config`, `here.name` in `cornercase machines --json`, and the feature `computer-name` in `cornercase contract`.

## 0.14.16

- **Machines fill up to their memory, not past it.** `flow run --machine auto`, `start --machine auto`, the queue's `--when free` and the start dialogs' `auto` now count the memory that every unfinished flow run on a machine reserved, whether it started a minute ago or an hour ago, and whether you, a script or another window started it. A 16 GB machine running three 5 GB flows has room for 1 GB more, even while its runs are still small. What a plain agent reserves still counts for 5 minutes. A machine that has not been updated to this version does not report its runs, so only what this computer started there in the last 5 minutes counts for it, and runs started by anyone else are missed.
- **`flow run --machine NAME` checks the machine's room.** When the flow's `memory` (else `default_memory`) does not fit, nothing starts and the command exits 8: `asus has 3 GB free and the flow needs 5 GB (5 GB of its 8 GB reserved by unfinished runs); --ignore-memory starts it anyway`. Add `--ignore-memory` to start it anyway. A machine that does not report its memory is not checked, and a warning says so.
- **For programs**: `ignore_memory` in `flow-run`, `reserved` and `growing` in each computer's `memory` of `machines`, and the feature `machine-room` in `cornercase contract`.

## 0.14.15

- **Change the account of a running flow.** When the account a flow's team runs on reaches its plan limit, or the run started on the wrong one, the Flow panel's heading now has a button per agent of the team with accounts (` claude: work ▾ `): pick another account and every agent of the team that runs that agent, the orchestrator too when it does, restarts on it in its own pane, with the same pane ids, and goes on in its own conversation; one that cannot (Gemini CLI, whose conversation cornercase cannot pass on, or a role that never had a turn) starts over with its role's brief, and the team's other agents stay as they are. It waits until the team is idle (` restarting claude on personal… `, with ` now ` and ` cancel `); meanwhile the orchestrator is not woken and its sends to the team are refused, so no new turn starts in between (it is told if the change is then cancelled or fails, so it can send again) (keys that answer an agent's question still go, until the conversations start moving). ` now ` restarts at once, after saying whose turn it would cut and who starts over. If a conversation cannot move, nothing restarts; an agent that cannot restart keeps its account, and the message names it. The orchestrator is told its team moved.
- **From the command line**: `cornercase flow account --worktree fix-login --account claude=personal` (`--now` to restart at once), and `cornercase flow runs` shows each role's account and a change that waits.
- **For programs**: the `flow-account` request, each role's `account` and the run's `account_change` in `flow runs`, and the feature `flow-account` in `cornercase contract`.
- The account row under a flow member's pane now says to change its account in the Flow panel, and so does `account restart` for the panes it skips.

## 0.14.14

- **Start an agent with its team folded.** `cornercase start claude --folded` starts the agent collapsed in the agents section, as if you had collapsed its row: the agents it starts stay hidden under it (`▸ +n`), handy on a small screen or for a team you don't want to watch. Its `!`, `●` and `✓` still show on its row, so a hidden agent can still call you. Click `▸`, run `cornercase expand --pane ID` or jump to one of its agents to open it; a later agent in that pane starts expanded, as with any fold. With `--machine`, that machine needs this version too: an older one refuses the start, or starts the agent expanded if it has only just connected.
- **A flow's team, folded from the start.** `cornercase flow run 'Full issue' --issue '#482' --folded` does the same for the orchestrator: its team hangs hidden under its row.
- **For programs**: `folded` in `start`, `start-with` and `flow-run`, and the feature `start-folded` in `cornercase contract`; `status` says `collapsed` for that pane from its first answer.

## 0.14.13

- **Close one agent and bring it back.** `cornercase close --agent --keep --pane 12` closes the agent as before and keeps its tabs with the workspace's closed agents, so `cornercase agents reopen` or the workspace's `▶` brings it back in its conversation, and a flow's team with its run. Without `--keep` it is closed for good, as before, and so is an agent closed with its `×`.
- **Close only what you confirmed.** `close --agent --check --json` says what would close; give its tabs back with `--tabs 9,11` and its panes with `--stops 12,14`, and the close is refused, with nothing closed, if the agent started something else in between. `--tabs` catches a new tab and `--stops` a new pane, even one inside a tab you confirmed, so give both.
- **For programs**: `keep`, `tabs` and `stops` in `close-agent`, `closed_agents` in its answer, and the features `close-agent-keep` and `close-agent-bound` in `cornercase contract`.

## 0.14.12

- **Add your own words to an issue's prompt.** `cornercase start claude --issue '#482' --prompt 'only the API'` starts the agent with the issue's prompt as before, then a blank line and your text; `--prompt-file` works too, and the branch, the worktree and the workspace's name are still the issue's. `--issue` alone and `--prompt` alone do what they did.
- **For programs**: `prompt` together with `issue` in `start` and `start-with`, and the feature `start-issue-prompt` in `cornercase contract`; a server with `issues` but not this feature refuses the two as `malformed`, and one without `issues` ignores `issue` (or answers `unknown-field` to a request with `contract` or `boot`).

## 0.14.11

- **Find an issue beyond the newest hundred.** `cornercase issue list --query login` asks each tracker's own search (GitHub, GitLab, Shortcut, Linear, Jira and Plane); Asana is filtered among the tasks it lists, and the answer says which it was.
- **Ask for the next page.** A tracker that has more says so on standard error and gives a `next` with `--json`; `issue list --source github --after <next>` with the same filters prints the page after it.
- **Every project in one call.** `issue list --all-projects` lists each account tracker once and GitHub or GitLab once per open project, and each of their issues says its `project`.
- **For programs**: `query`, `after` and `all_projects` in `issue-list`; `next`, `search` and `project` in its `sources`, `project` in its issues and as the list's last column; the features `issue-search` and `issue-list-all-projects` in `cornercase contract`.

## 0.14.10

- **Take a pasted file back.** `cornercase paste-file --undo --pane 12 <path>` removes a file you pasted with `paste-file` from the agent's input and deletes its copy, as long as it is still what the pane has waiting to be sent: the last file pasted there, with nothing typed since. In Claude Code it removes the `[Image #1]`; in another program it erases the path when it is the only pasted file there. If someone typed, the text was already sent or another file came after it, nothing is touched and it says why.
- **For programs**: `undo` in the `paste-file` request, its answer `pane`, `path`, `removed` and `why`, and the feature `paste-undo` in `cornercase contract`.

## 0.14.9

- **Attach a file and send its text in one go.** A program that pastes a file into an agent with `cornercase paste-file` can now send the text that goes with it right away: `paste-file --json` gives a `paste` number, and `cornercase send --after-paste <number>` no longer waits a minute for that paste as if a person were typing. It still waits when someone typed in the pane before or after the paste, and it is still refused when the agent waits for an answer or shows a dialog, so there is no need for `--force`.
- **For programs**: `paste` in `paste-file`'s answer, `after_paste` in `send` (repeat `--after-paste` for several files), and the feature `paste-then-send` in `cornercase contract`.

## 0.14.8

- **See since when an agent has its status.** `cornercase status --json` gives each pane with an agent's status a `since`, the time it took it (`"since": "2026-11-28T10:46:03.123Z"`), which only moves when the status changes. A phone app, a board or a script can show "waiting for 12 min" as soon as it connects, without having followed `cornercase events` from the start. `status --follow`, `watch` and `view` lines carry it, and `status --panes` has it as its last column (`-` where there is no status). After cornercase restarts, the times start from when it saw each agent again.
- **For programs**: `since` in each pane of `status`, `watch` and `view`, the `since` column of `status --panes`, and the feature `status-since` in `cornercase contract`.

## 0.14.7

- **The phone app's connection is encrypted on your Wi-Fi.** cornercase now makes a certificate of its own for this computer, and the pairing code carries its fingerprint (`wss://…&fp=…`). An app that reads it checks the fingerprint on every connection, so nobody on the same network can read the secret, your commands or what they print, or sit in the middle. Nothing to set up, and paired phones keep working after a restart or an update.
- **Apps paired before keep working**, in clear as until now, until they pair again with a version of the app that reads the new code. A version of the app that only reads `ws://` codes cannot pair until it is updated.
- **Start over** with `cornercase config pair app --new-certificate`: it makes a new certificate, forgets every paired app and prints the new code.
- **For programs**: `fingerprint` in `config pair app --routes --json`, `new_certificate` in the `config-pair` request, and the feature `cli-tls` in `cornercase contract`.

## 0.14.6

- **Know when an agent's last message changes.** `cornercase events` prints `pane 7  claude  last message changed` when the agent in a pane writes a new message or adds to its newest one, about once every half second at most while it writes, so a phone app, a chat or a script that shows an agent's answer reads it once with `cornercase read --last-message` instead of asking again and again. `--pane` keeps only those panes' lines, and nothing is printed while the agent writes nothing new.
- **For programs**: the `last-message` event (`agent` and the pane's ids, no text) and the feature `last-message-events` in `cornercase contract`.

## 0.14.5

- **Read an agent's conversation.** `cornercase read --messages --pane 7` prints what you and the agent in the pane wrote in its current conversation, oldest first, from its own record instead of its screen: each message under its id, its role (`user` or `assistant`) and when it was written. Tool calls, their results and thinking are left out, and each text comes whole. It shows the newest 20; `--last 5` the newest five, `--before 41` the ones just before message 41, to page back, and `--after 42` everything written after message 42. `--json` gives it as data for a phone app, a chat or a script.
- **For programs**: the request `read-messages` and the feature `read-messages` in `cornercase contract`.

## 0.14.4

- **A machine's tabs in the tabs above the pane.** With **settings → UI → tabs** set to *top*, the bar above the pane shows the tabs of the machine's workspace you are on, instead of this computer's: click one to show it, **`+`** opens a tab there, and each tab has its **`⋯`** (or a right-click) to rename or close it and its **`×`**, as the machine's rows in the sidebar. A tab with an agent asks before closing, a closing tab reads `closing…`, and while the machine is down the bar is dimmed and says why nothing was sent. The line under the tabs shows the model and context of the pane you are in there.

## 0.14.3

- **Watch a tab from another screen without resizing it.** `cornercase view --no-claim` opens a view that shows a tab, and streams it at its own size with `surface --view`, but never resizes its terminals: they keep the size of the window, or of the view that took the tab last, so a phone looking at a tab no longer shrinks the terminal at the computer. The tab still counts as seen, so an agent there loses its `✓` and does not notify. `view-set --claim` makes such a view size its tab after all, and `view-set --no-claim` gives the tab back.
- **Take only the `✓` off.** `cornercase mark --seen` takes off the done mark of an agent that finished, as looking at its tab does, and leaves a blue `●` (pending review) as it is.
- **For programs**: `no_claim` in the `view` and `view-set` requests, `claims` in a view's lines, `seen` in `mark`, and the features `view-no-claim` and `mark-seen` in `cornercase contract`.

## 0.14.2

- **Read what a waiting agent asks, as data.** `cornercase read --pending --pane 7` prints what Claude Code waits for you to answer, from its own record instead of its screen: each question with its numbered options, or the tool and the command of a permission. `--json` gives it as data for a phone app, a board or a script, with each option's label and description apart and whether several can be chosen, and `null` when nothing is pending. Repeat `--pane` or `--tab` to read several agents at once. Other agents answer that their records do not say it.
- **For programs**: the request `pending-question` and the feature `pending-question` in `cornercase contract`.

## 0.14.1

- **Collapse a whole sidebar section.** Click a section's title (**Projects**, **Workspaces** or **Agents**; in compact mode the workspaces menu is titled with the project's name) to fold the section under it (`▸`), and click it again to open it. It works in every sidebar layout and in compact mode. Where sections share a column, the others take its room; side by side, a folded **Workspaces** keeps its column. A folded title shows whether something it hides needs you and, where it fits, how many rows it hides. It is kept across restarts and is the same in every window. An open title shows `▾`, so in the narrowest projects column **Projects** is now cut to fit beside **Bots**.
- **For programs**: `cornercase collapse` and `expand` take `--section projects|workspaces|agents` (the `section` field of the requests), `status`, `watch` and `view` list the collapsed ones in `collapsed_sections`, and `cornercase contract` has the feature `section-folds`.

## 0.14.0

- **Let cornercase pick the machine with room.** `cornercase start`, `start` with a model or mode, and `flow run` take `--machine auto`: cornercase reads how much memory is free on this computer and on each linked machine that has the project, and starts where there is the most room, this computer on a tie. It says where and why (`auto → torre (11.3 GB free)`). When no machine has the memory a start needs it starts nothing and exits with status 8: `no machine has 6 GB free (best: mac, 4.1 GB)`. What it just sent to a machine counts as taken there for 5 minutes, so a burst of starts spreads out instead of landing on one machine.
- **`auto` in the run on row** of Issues, start a flow and New workspace: choosing it picks this computer or the machine with the most free memory, as if you had clicked it, and says why after the row (`auto → torre (11.3 GB free, needs 6 GB)`). In start a flow it counts the selected flow's `memory`, as `flow run --machine auto` does, and picks again when you select another flow.
- **Queue work until a machine has room.** `cornercase queue add --when free` (or **when there is room** in the schedule form) puts an entry in line instead of at a time: as soon as this computer or a linked machine with the project has the memory it needs, it starts there, then the next one. Entries take turns in the order you added them, and `queue first ID` (or ` first ` in the Queue list) puts one at the head. `--machine NAME` waits for one machine only. A one-off entry can now run a flow with `--flow`.
  - While entries wait, the footer shows **`queue 3`** (also in a `cornercase remote` window); it opens the Queue list, where the waiting entries come first, in turn, each saying for how long and why it waits (`waits 12m · needs 6 GB · best: torre 4.1 GB`).
  - An entry started on another machine shows its agent's state there, says `paused` while that machine is down (it is followed again when it comes back), opens its tab there on a click, and its pull request is found by its branch.
  - New notices, also on Telegram and Discord while you are away: an entry waits for room (with its turn and what it needs), and its pull request opened; the started notice names the machine.
- **Free memory everywhere.** Settings › Machines shows how much memory this computer and each linked machine have free (`linked · 0.14.0 · 9.2 GB free of 32 GB`), and `cornercase machines --json` lists it. It counts available memory (the file cache included), read on Linux, macOS and Windows.
- **How much a start needs**: a flow file can say `memory = "3GB"`; otherwise Settings › Machines › **a start needs** (`default_memory`, 4GB) counts.
- A machine can no longer be named `auto`.
- **For programs**: `auto` as the `machine` of `start`, `start-with` and `flow-run`, with the `auto` text in their answer and the error code `no-room`; `memory` in the `machines` answer; `when`, `machine` and the `first` action in `queue`, and `wait`, `machine`, `first`, `waiting` and `there` in its entries; the `queue-waiting` and `queue-pull-request` notices; and the features `memory`, `machine-auto` and `queue-when-free` in `cornercase contract`.

## 0.13.118

- **Pick the personas to import from the command line.** `persona import SOURCE --catalogue` lists every persona of a repository, a folder or a file by division, each with why it cannot be imported when it cannot (not a persona, an id or a name that appears twice, or a name one of yours already has), and saves nothing; unlike `--check`, one such persona no longer fails the whole list. `--only ID`, repeated, imports just those ids.
- The Personas page's catalogue says the same thing as the command line for each persona, and also marks two personas of the source that share an id or a name.
- **For programs**: `persona import --catalogue --json` prints the source, its divisions with their labels and icons, and each persona with its file, division and `problem`; the request `persona-import` takes `catalogue`, which answers one `problem` per persona (with its `file`) and saves nothing; and the feature `persona-catalogue` in `cornercase contract`.

## 0.13.117

- **Personas for a flow's roles.** A persona is how an agent works, written in Markdown with a front matter that gives its `name`, such as the ones in [agency-agents](https://github.com/msitarzewski/agency-agents). Import some or write your own, then give one to any role of a flow, on any agent: the same Code Reviewer can run on Claude Code or Codex.
  - **In the window**: Settings → Flows has a **personas** button. Its page lists your personas with where they came from and which flows follow each one. **import** takes a GitHub repository, an address or a folder and shows its personas grouped by division, to check the ones you want (or a whole division) and import them at once. **new** writes one of your own from a name, a description, an emoji and its instructions; **edit** changes one and keeps its id; **remove** asks first and names the flows that follow it.
  - In a flow's editor, each role's tab and the orchestrator's have a **persona** row to pick one of yours. The diagram shows each role's persona after its agent where there is room, in the Flows and start dialogs and in the Flow panel.
  - **From the command line**: `persona import` takes a `.md` file, a folder, `-`, an `https://` address, or a GitHub repository as `OWNER/REPO`, `OWNER/REPO/FOLDER` or `OWNER/REPO/PATH/FILE.md`, with no GitHub token; a folder or a repository imports every persona in it, in one download, limited to the folders its `divisions.json` lists. `persona new`, `persona edit`, `persona show`, `persona list` and `persona remove` manage them, and `flow list` names each role's persona.
  - Personas are prompt text that agents follow without asking, so an import from the web asks first in the window and at the terminal (`--yes` without one), and `--check` lists what would be imported and saves nothing.
  - They live in `personas/` next to `config.json`. An imported one keeps a `source:` saying where it came from, so importing it again with `--replace` refreshes it; one you write or edit is yours and has none.
  - When a run starts, each persona its roles name is copied into the run's folder (`personas/ID.md`), and the role's prompt tells the agent to read and follow it before its first work. The run keeps its copy, so changing a persona later never changes a running team.
  - A flow that names a persona you don't have cannot run, and cannot be saved: the editor shows it in red, the start dialog and `flow list` say which.
- **For programs**: the requests `persona-list`, `persona-import` (with `check`), `persona-save`, `persona-show` and `persona-remove`; `persona` on the roles of `flow list --json`, `flow save` and `flow runs`, with `persona_name` and `persona_emoji` in `flow list`; and the feature `flow-personas` in `cornercase contract`. A bot cannot change personas, as it cannot change flows.

## 0.13.116

- **Select and copy a bot's answers.** Press, drag and release over a bot's chat to select its text, as in a pane; it is copied when you let go. Dragging above or below the lines scrolls them, and a click drops the selection.
- **Scroll a chat from the keyboard.** `PageUp` and `PageDown` scroll a bot's chat a page at a time while you type in its field.
- **Edit a bot's memory.** **memory…** in a bot's menu opens its `memory.md`, what it keeps from one conversation to the next, to read and change. Saving tells the bot at its next message that you changed it. If the bot changed it while you were editing, cornercase says so and keeps the bot's text until you save again.
- **Bots in the keys menu.** With a prefix key, `b` now opens a Bots group: `b` the Bots page, `n` a new bot (it was `b` alone), `]` and `[` the next and previous bot's chat, and `m` the memory of the bot on screen.
- **For scripts:** `cornercase focus --bot prs` shows a bot's chat in the window, `cornercase bot memory prs` prints its memory and `cornercase bot edit prs --memory TEXT` replaces it.
- **Secret names can have capitals**, such as `GITHUB_TOKEN`; before, only lower-case letters were accepted. A name is the same secret however its letters are cased, so `GITHUB_TOKEN` and `github_token` are one, and a bot finds it either way.

## 0.13.115

- **A bot learns when you change its settings.** After you change a bot's access, its name or whether it follows the agents it starts, its next message tells its conversation what holds now. Before, the chat went on with what it was told when the conversation began: a bot given full access still said it could only use cornercase and write in its folder. A bot whose conversation began on an earlier version is told its settings once, at its next message.

## 0.13.114

- **Open, close and rename a machine's tabs from your sidebar.** A machine's workspace now has a `+ Tab` row, and its tabs a `×` and a ` ⋯ ` menu with **rename tab** and **close tab**, as yours. The `×` asks first when the machine reports a recognized agent status for the tab, idle and done included, and in the compact layout; a shell tab closes at once.
- **The prefix key's menu works on a machine's tab**: **new tab**, **split right**, **split down**, **close pane**, **rename tab**, the arrows between panes, **rename workspace** and **close workspace** act there, and the machine's workspace stays picked.
- While the machine closes a tab, its row reads `closing…`. A refusal shows the machine's own words (`could not split the pane on vps: pane 3 is too small to split right`), and a machine that is down or restarted says that nothing was sent or changed.

## 0.13.113

- **A roomier bot chat.** The conversation keeps to a centred column in a wide window, your messages are bubbles with room around the text, the bot's name is in bold above its answers, and **routines**, **new conversation**, **retry**, **show** and **stop** look like buttons and light up under the pointer.
- **The message field** is a band of its own at the bottom, with a row of room above it, and **send** fills in once there is something to send.
- **The examples** in a new bot's empty chat are buttons, one per row with room between them.
- **A clearer New bot form.** What the bot is for comes right after its name, every field lines up at the same width with a row between them when the window is tall enough, the label of the field you are in turns cyan, and the note under Access says what the access you chose lets the bot do, in red only for full access. A refusal shows next to **create**, and when you edit a bot its agent says it cannot change.

## 0.13.112

- **Bots have a page of their own.** **Bots ›**, at the right of the Projects title, opens it in every layout, also before you make your first bot. While a bot answers it shows the spinner, and while answers wait for you how many, for every bot together.
- **On the page** your bots take the place of the projects list and the Agents section, with **+ New** under them, the chat takes the place of the panes and the bot's card the place of the workspaces. It opens on the bot you read last, or the first one, and **‹ Projects** takes you back. The Bots section between the lists and the Agents section is gone, and its fold with it.
- **With no chat chosen** the page says what a bot is, has **+ New bot** and three ideas, PRs, News and Releases, that open the form with the name and what it is for filled in, so a first bot is two clicks away. With bots, it asks you to pick one. Removing the bot you are reading leaves you on the page.
- **In compact mode** Bots › is always in the projects menu and opens the list of your bots, or that page while you have none.
- Nothing changes for scripts: `cornercase bot list --json`, the `bot` events and `shown_bot` in `cornercase status --json` already carry what the page shows.

## 0.13.111

- **Every port in one list.** The Ports dialog has a row at the top that switches between **this workspace** and **every port** (a click, or `Tab`). **every port** lists every program of yours that listens on a port, each with its project and workspace, or `no workspace` for a database, a server started in another terminal outside your worktrees or a port Docker publishes. **copy** works on every row, **open** where your window can open the address (in a window from `cornercase remote`, once the port is tunnelled), **go** on a row whose program a tab started, and **stop** on the programs of a workspace, a program working in its worktree included even when no tab started it: tick them to stop several, since there is no **stop all** there.
- **More ▴ › ports** (also behind the icon bar's gear) opens the dialog on the workspace on screen, a linked machine's when the window shows one, or on every port when no project is open.
- **Tunnel any of them.** In a window from `cornercase remote`, **tunnel** is offered under every port for each program that listens on every address, `127.0.0.1` or `::1`, whatever its workspace, so a server's database or a program outside your workspaces reaches your laptop in one click. A linked machine's every port lists all the ports of that machine, and each of its programs that listens on every address, `127.0.0.1` or `::1` can be tunnelled to this computer, as before.
- Scripts already get the same list with `cornercase ports --all --json`, each port with its `project`, `workspace` and `pane`.

## 0.13.110

- **Send your flows to your machines.** Settings › Flows has **sync**, which sends the selected flow of yours to every machine shown in Settings › Machines, and **sync all**, which sends all of them, so starting a flow on a machine runs the version you just saved. Both show while a machine is linked, and then say what each machine got or why it did not (`vps: sent Duo`). A machine still on an older cornercase gets nothing until you update it there. Nothing is sent on its own and nothing is deleted there; your default flow, your order and the built-in flows you deleted stay on each computer.
- **The last saved wins.** Saving a flow now writes the time in its file (`changed`), by each computer's clock, and a flow saved later on the machine is left alone there, even when it is saved while the sync runs. The machine shows a note naming the computer a flow came from. Nothing asks, since both ends are yours: a synced flow is saved there even when it sets `env` or `args`.
- **Secrets stay yours.** A flow's `env` values and arguments go with it, so on Linux and macOS each flow file of yours is now written readable only by you when it is saved, here and on the machine; on Windows it is in your user profile.
- **From a terminal.** `cornercase flow sync [FLOW] [--machine NAME] [--json]` sends every flow of yours, or one, prints what each machine got and exits with 1 when one could not be reached or a flow did not go; `flow list --json` gives each flow of yours `changed`, and `cornercase contract` lists `flow-sync`.

## 0.13.109

- **A linked machine's workspace has a Ports dialog.** ` ⋯ ` or a right-click on its row, then **ports**, lists the ports its programs listen on there, with the machine's tab that started each one. **go** shows that tab, and **stop** asks first and has the machine stop the program.
- **Tunnel a machine's port to this computer** from that dialog: **tunnel** forwards it with your own `ssh`, on the same port when it's free here, and **open** then opens it in your browser. Cornercase's server holds the tunnel, so it stays while the window is closed, and the machine lists it too, so closing it there ends it here.
- Scripts do the same with `cornercase tunnel open 5173 --machine vps` and `tunnel close 5173 --machine vps`; `cornercase tunnels` and `status --json` list these tunnels under `machine_tunnels`.
- `ports --json` gives each program's `started`, and the `stop-port` request takes it back: a program that was replaced on that pid since it was listed is then left alone.

## 0.13.108

- **The queue has a window of its own.** Open it from **More ▴ › queue**, or with `e` in the keys menu, with or without a project open. The Issues window no longer has a `Queue` tab, and ` schedule ` still works on an issue: cancelling goes back to the issue, and saving opens the queue with the new entry selected.
- **A routine's runs are listed under it**, indented and newest first. Click its `▾`, or press `←`, to fold them into one row that says how many there are, and `→` to unfold them. What starts next comes first, then paused routines, then what already ran, newest first.
- The selection stays on its entry when a routine fires or a row is added above it.
- **The schedule form's prompt takes line breaks**: `Enter` starts a new line there (and still saves from the other fields), a paste keeps its lines, the field is taller in a tall window, the wheel scrolls it, and `↑ n more` / `↓ n more` say how much is out of sight.

## 0.13.107

- **Bots now talk on Telegram and Discord.** With a phone paired, a bot's answers reach it titled `🤖 <name>` (and `↻ <routine>` for a routine's), with their formatting; a failure starts with `✗`. What you wrote, its steps and its notices stay in cornercase.
- **You choose when, per bot**: `while away` (the default), `always` or `off`, in the bot form's new **Chat apps** row or with `cornercase bot new` and `bot edit --chat-apps`. The row asks you to pair a phone in **Settings › Remote** when none is.
- **Write to a bot from the phone**: reply to one of its messages, send `/bot NAME TEXT`, or `/bots` and its **✎** button. A 👍 says the bot took it, and its answer comes back as a reply to your message, even when the bot is set to `off`.
- **`/bots`** lists every bot with what it is doing, its unread answers and its next routine.
- When an agent a bot started needs you and the bot is set to `always`, its question and buttons reach the phone at the desk too, once.
- **Discord's forum mode gives each bot its own post**, `🤖 <name>`, where its answers and its routines' go and where what you write goes to it. Removing the bot closes it, and the post is kept across restarts.
- A bot's failed routine now reaches the phone once, as the bot's own message, instead of twice while away.
- `cornercase bot edit` and the bot form now say so when a bot's settings cannot be saved, instead of showing a change that a restart would undo.

## 0.13.106

- **Hide a machine without removing it.** Each machine in Settings › Machines has a toggle, `show here ✓` or `show here ·`: one click hides it, so its link ends and nothing of it shows in your sidebar, the agents section or your notifications, and another click shows it again. Its entry stays on the list, and nothing stops on the machine: its server, shells and agents keep running there.
- In the machine button, a machine opens a submenu: **show its work here** hides or shows it, and **open the window there** moves the window to it. **only this computer** hides every machine and **show all** shows them all.
- `cornercase machines hide NAME|all` and `cornercase machines show NAME|all` do the same from a terminal or a script.
- A hidden machine reads `hidden` (it read `not shown`).

## 0.13.105

- **A link in a bot's answer now opens in your browser, after you confirm it.** A click on an `http://` or `https://` address shows **Open link**: who wrote it, the address (found whole in the answer you clicked even when the chat cut it across rows, and shown on up to three rows, ending in `…` past them) and where it goes, such as `goes to example.com`, with **copy**, **open** and **cancel**. **open** (or `Enter`) opens it in the browser of the window you clicked in. A bot's answer is text an agent wrote, so a click alone never opens it.
- **It opens only on the computer that runs cornercase.** In a remote window (`cornercase remote`), the browser or over ssh, the click still copies the address, so a server on another machine can never make your laptop open a page.
- **Some addresses are always copied, never opened**: one that is not plain ASCII, that carries a user name before the host (`https://good.com@evil.example/` goes to `evil.example`), that spells an IP address in a form a browser reads as another one (`http://0x7f000001/` is `127.0.0.1`), that holds a character a web address cannot have, or that is over 2,048 characters. The toast says why.

## 0.13.104

- **One list of machines.** A machine is added once, in Settings › Machines or with `cornercase remote`, and the machine button offers it to open the window there. **show its work here** decides whether its workspaces and agents show next to yours; a machine that is not shown reads `not shown` in Settings. The button shows as soon as you have a machine, its menu adds one (**add machine…**) or opens Settings › Machines (**manage machines…**), and a machine is removed in Settings, so **forget…** is gone. Its label is `this computer ▴`, or `on vps ▴` once you moved.
- The machines a window reached are moved into Settings › Machines once, not shown, and the old `machines.json` is removed. The form gains **command**, for a cornercase that is not on the `PATH` there, and `cornercase machines add` gains `--command` and `--hidden`.
- The local computer is called "this computer" everywhere.
- A bot cannot add or remove a machine with `cornercase remote --remember` or `--forget` either: they are refused as `cornercase machines add`, `edit` and `remove` are.

## 0.13.103

- **GitHub Copilot CLI and opencode can write the Recap.** Pick them in **Settings → Agents → Recap**, or with `cornercase recap --agent copilot` or `--agent opencode`; `auto` takes one when it is your default agent. Both run read-only and read the dossier only (Claude Code and Codex can also read transcripts and run `cornercase search`), and each recap leaves a session in the agent's own history, since neither can run without keeping one.
- **An opencode bot no longer answers with opencode's own summary.** When opencode compacted a long conversation before answering, the bot's answer was the compaction summary and the real answer was cut off; the bot now waits for opencode to finish and answers with what it said last.
- **A Gemini CLI bot on macOS can no longer reach its protected files through a look-alike letter.** macOS' disk treats `ſ` as `s` and `K` (the Kelvin sign) as `k`, so `bot.jſon` was `bot.json`; the bot's write rules now refuse those spellings too.

## 0.13.102

- **A bot with `cornercase` access now writes only prompts to agents.** It writes to an agent with `cornercase send --pane ID --enter`, but it can no longer press keys (`keys`, `input`), answer an agent that asks you something or shows a dialog, a panel or its shell mode (even with `--force`), or send a text that starts with `/` or `!`, an agent's own command or its shell, or one that holds a control character other than a line break or a tab. If the agent starts asking, or shows a dialog, between the bot's prompt and its Enter, the Enter is not pressed. Your own commands are unchanged.
- **It no longer starts agents that never ask.** `cornercase start` in a mode such as `skip permissions (dangerous)` (or Claude Code's `--permission-mode bypassPermissions`), named with `--mode` or set in Settings, is refused with a hint to pass `--mode default`, and so is `flow run`, whose agents never ask.
- **It closes only what it started.** It can close the tabs and panes it started, but not your tabs, panes, workspaces, projects or groups, and it can no longer stop processes or ports, discard changes, remove worktrees or their builds, or close and forget agents. It cannot reopen closed agents that would come back in a mode that never asks, or a flow's roles.
- **It no longer changes what cornercase runs**: flows (it can still preview an import and check a flow), plugins, accounts and profiles, machines, tunnels, pairing a device and the Discord server. It cannot act on another machine (`--machine`, `--remote`, `CORNERCASE_REMOTE`), open a bot's folder as a project, or open a `.code-workspace` file.
- **A pasted text can no longer end its own paste.** Text that held an escape sequence which, once cleaned, turned into the paste's end could reach the program after it as typed keys; cornercase now cleans it until none is left, for your pastes too.
- **The bot is told.** Its brief says what it can and cannot do, and each refusal says why, with exit 1 from the server or 2 from the command line. Bots with `full` access are unchanged on the server; the command line refuses them the same `plugin`, `machines`, `tunnel` and `--remote` commands, and their brief says so.
- **What is still not a boundary**: a question an agent asks that cornercase does not see (opencode never says it waits), which a bot's prompt can answer; a prompt sent in the instant an agent exits, which can land on its shell's line (its Enter is not pressed); and on macOS, a command a bot sends to the background whose shell exits. The [bots guide](https://usecornercase.dev/docs/guides/bots/) lists the rest.

## 0.13.101

- **A bot asks you for a password or a token it lacks, and you type it in a dialog, never in the chat.** A bot that needs a secret you have not saved runs `cornercase bot secret ask campus-user campus-password --about 'to read your grades'`, tells you what it asked for and ends its answer. Its chat shows `asks for a secret: campus-user, campus-password` with **give…**, its row says `asks for a secret` (`asks` when the sidebar is narrow) and its card has an `asks` row. If you are looking at its chat, the dialog opens by itself (not while you type a message); elsewhere a toast with **go** and a desktop notification tell you, and Telegram and Discord say so while you are away.
- **The dialog says who asks and why.** It shows the bot's agent and access (`full access` in red), the bot's own reason under `It says:`, one field per name that shows dots, and **never**, **not now** and **save**. **save** keeps every value or none, encrypted as any secret; `Enter` moves to an empty field before it saves. Once saved, the chat says `secret saved: …` and the bot is written to at once, so it carries on (an ask from a routine's run waits for your next message); **never** writes `secret not given: …`, and the bot is told at your next message. Saving one of the names with **secrets…** or `bot secret set` counts too.
- **For programs**: `cornercase bot secret give BOT ASK` reads the values as one JSON object from standard input and `cornercase bot secret decline BOT ASK` turns an ask down; neither works from a bot. `bot list --json` and `status --app` list each bot's waiting `asks`, with the names each still `missing`, chat lines carry `ask`, and `cornercase contract` lists `bot-asks`. A bot asks only for itself, from its own turn, for 1 to 4 names at a time, with at most 4 asks waiting; a restart forgets the asks. The value is never in the chat, an event, the log or `status --app`.

## 0.13.100

- **A bot keeps the passwords and tokens it needs, encrypted, and reads them itself.** A bot that works behind a login no longer needs its password in `bot.md`, `memory.md` or the chat. Save a secret with **secrets…** in the bot's menu (or **manage…** in its edit form), or from the command line with `printf '%s' "$PASSWORD" | cornercase bot secret set prs campus-password` (the value comes from standard input, never from an argument; `list`, `remove` and `--all` do the rest). The bot's brief teaches it `cornercase bot secret list` and `cornercase bot secret get NAME`, which prints a value only to that bot's own turn: your shell, a program and another bot are refused. Each bot keeps up to 20, as `name` (`a-z`, `0-9`, `-`, `_`) and a value of up to 8,192 bytes. They are in an encrypted file in the bot's folder, with the key in `bots.key` next to `session.json`; a file that cannot be read is said and never emptied, and only `bot secret remove prs --all` starts again.
- **cornercase never writes a secret's value to the chat.** In a bot's steps, answers and errors (and its lines about agents it started), every value of 6 bytes or more is replaced by `[secret NAME]` before the line is saved, shown, sent to `cornercase events` or a chat app, or kept as a routine's result. It is a convenience: a value the bot encodes or splits passes.
- **The limits are said plainly.** The bot reads the value, so it goes to the agent's provider and stays in plain text in the agent's own session file on this computer; a page the bot reads can tell it to send the value elsewhere; and the encryption protects copies of the folder, not another program of yours that reads the key beside it. `cornercase contract` lists `bot-secrets`, and `bot list --json` and `status --app` show how many secrets each bot has, and `secrets_unreadable: true` when its file cannot be read. A name that is not a secret's name, or that equals its value, is never written to the log or echoed in a refusal. A secret you replace or remove while a turn is answering stays redacted in that answer, and a connection kept past its turn is refused. A file that stops opening, or a key that appears, after cornercase started is never saved over; **remove all** refuses a stale list; a paste with a tab is refused rather than changed; and a Claude bot whose folder path has a comma does not start, since its permission rules cannot hold it.
- **The bot's edit form grew a row**, **Secrets**, and the bot's card says `2 secrets`.

## 0.13.99

- **Each routine on a bot's card has a menu.** Its ` ⋯ `, which shows while you hover the routine, or a right click on it offers **run now**, **pause** or **resume**, **edit…** and **remove** (with ` undo `), the buttons of the bot's routines dialog without opening it. A click elsewhere on the routine still opens the dialog with it selected.

## 0.13.98

- **A window of your own can say which bot's chat it shows.** `cornercase view-set --view ID --bot prs` (or `cornercase view --bot prs`) tells cornercase that a program drawing it shows that chat in place of a tab. While it does and its window is not hidden, the bot's answers no longer count as unread or make cornercase's toast and desktop notification, as when cornercase's own window shows the chat, and the tab behind the chat notifies again. `--bot ''` or closing the view ends it. `cornercase contract` lists `view-bot`.

## 0.13.97

- **Flows start on their own again with Claude Code 2.1.326.** It asks whether to trust each folder given with `--add-dir`, and every role of a flow gets the run's folder that way. So each agent stopped at that question until you answered it in its tab, and then did not take its prompt. A flow's agents answer it now, also after a restart, whatever `trust_prompt_pattern` says. Other launches leave it to you while **trust prompts** is off, as with the folder question.
- **Answering a trust question no longer picks "No, exit" under a `❯` prompt.** With a shell prompt starting with `❯` (starship, pure), cornercase could take that prompt for the question's menu and press `Enter` on Claude Code's highlighted **No, exit**; it now moves to **Yes** first.
- `trust_prompt_pattern`'s default also matches *yes, add it*. While Claude Code's input box is on screen the pattern is not looked at, so a resumed conversation showing those words is not taken for a question.

## 0.13.96

- **Programs can read what a bot is for.** `cornercase bot about prs` prints the bot's `bot.md`, and with `--json` gives `{"bot", "about"}`, so a window of your own (or one reached through `--remote`) can show that text in its edit form before you change it. `cornercase contract` lists `bot-about-read`.

## 0.13.95

- **A bot's toast and desktop notification show plain text.** They showed the first line of its answer with the Markdown in it (`**`, backticks, `- `); now they show the words, as the chat does.

## 0.13.94

- **A bot reads your projects' git.** A Claude Code bot with `cornercase` access can run `git -C <folder> log`, `show`, `diff` and `status` in the projects and worktrees you have open (many, but far fewer on Windows; past the limit, the first by folder path), and it is told how: the folder is `path` in `cornercase status --json`, and a shell loop is refused, so it runs one command at a time. Before, every `git -C` was refused and a bot never read a commit.
- **A bot's git can no longer write or run anything.** `--output` let its read-only git write a file anywhere, and a repository it could make in its own folder let it run any program. `--output` is refused now (and a bot can no longer make a name starting with `-` at the top of its folder, which a shell glob could have turned into it), and git runs only in your projects, never in the bot's folder. Its `git status` and `git diff` also no longer rewrite a project's index while an agent there commits.
- Gemini CLI and GitHub Copilot CLI bots with `cornercase` access no longer run git, which never reached your projects for them: Copilot's rules cannot keep it from writing, and Gemini's are not checked yet.

## 0.13.93

- **A bot runs your own `gh`, `git` and other programs.** A bot's turn put the whole folder of cornercase's program first on its `PATH`, so with Homebrew every program in `/opt/homebrew/bin` came before yours: a `gh` in `~/bin` was skipped for Homebrew's, which may not be logged in. Only `cornercase` itself comes first now, from a link in `bin/` next to `session.json`, and everything else is found in your `PATH`'s order.

## 0.13.92

- **A bot's routines are in the bot.** ` routines ` in its chat's header, **routines…** in its menu and a click on a routine on its card list its routines and reminders: the repeat, the next run (or `paused`) and how the last run ended. ` run now `, ` pause ` or ` resume `, ` edit… ` and ` remove ` (with ` undo `) act on one, and a click on it shows the chat at its last run. ` + routine ` schedules one for the bot yourself, as an every-day-at-09:00 routine you can change.
- **The Queue tab lists projects' entries only.** A dim line at its end says how many bot routines there are, the schedule form's **Where** no longer lists bots, and ` clear started ` leaves the bots' runs alone. Editing a bot's routine shows its bot in **Where**, fixed.
- For programs nothing changes: `cornercase queue list` still lists every entry, `--bot` picks one bot's, and `queue clear-started` still clears every one.

## 0.13.91

- **A bot tells you when an agent it started finishes.** The chat gets `▶ started claude in …` when the bot starts an agent. When the agent's turn ends, `✓ claude finished in …` comes with its last message, and the bot then answers in the conversation that started it, its chat's or its routine's: what matters, or the next step. A question from the agent shows `! claude needs you in …` and starts nothing.
- Only the first finish after each prompt from the bot counts, so talking to that agent yourself stays quiet. A bot follows up to 20 agents. `cornercase bot edit prs --follow off`, or the form's **Follow** box, turns it off.
- In the window, `by prs` shows on the agent's tab and in the agents section, the bot's card lists the agents it started, and a click on ` show ` or on a row of the card shows them.
- For programs: `status` has `bot` on tabs and panes. `bot list --json` has `follow` and `following`. The chat's new lines come as `bot` events. `cornercase contract` lists `bot-follow`.

## 0.13.90

- **A bot can no longer attach to cornercase as a window.** Through `cornercase proxy`, a `cornercase`-access bot could speak to the server as a window does, and its keys and clicks reached your panes and dialogs as your own, past what the server refuses a bot. The server now closes a bot's connection on the first message only a window sends, with `a bot cannot attach as a window`, and inside a bot the command line refuses `cornercase` with no command, `cornercase remote` to a machine and `cornercase proxy` with the same message.
- A server that a bot's command starts no longer inherits the bot's `CORNERCASE_BOT`, so its shells and the phone's window do not count as the bot's.

## 0.13.89

- **A bot made with what it is for sets itself up at once.** When **For** in the new bot form, or `--about` of `cornercase bot new`, says what the bot is for, making it starts its first turn: the bot schedules what that asks for, writes what its runs will need in `memory.md`, and tells you in its chat what it will do, what it scheduled and when that runs next. The chat opens with `── setting up ──`; what you send meanwhile is held for the next turn, which continues the same conversation. A bot made without it starts nothing and spends no tokens, as before.
- ` retry ` under a setup that failed runs the setup again, and so does `cornercase bot setup prs`.
- For programs: `bot new` answers `state: thinking` while the setup runs, a setup turn's first line is the notice `setting up`, the `bot` request has a `setup` action, and `cornercase contract` lists `bot-setup`.

## 0.13.88

- **A prompt no longer stays unsent in Claude Code's input box.** cornercase now waits until Claude Code has written its session file, drawn its input box and turned bracketed paste on (at most 30 s) before it pastes the prompt. After the `Enter` it checks that Claude Code took the prompt, and presses `Enter` again every 3 s while it sits idle, at most 5 times. This covers queued agents and routines, `cornercase start --prompt`, the Issues dialog's start with **send the prompt** on, and a flow's briefs, for its roles and its orchestrator.
- When a prompt is still not taken, cornercase says so instead of showing a run that worked:
  - the queue entry reads `started · pane N · prompt not taken` in yellow, and `queue show` explains it;
  - a toast and a notification say `routine <name> started, but its agent did not take the prompt`;
  - `cornercase start` prints a warning, and fails with `--wait`;
  - an agent started from a dialog or a flow shows a toast naming its tab.
- For programs: `unsent: true` in `start` answers and queue entries, the `queue-unsent` notice, and the `prompt-unsent` feature. `server.log` has a `launch: pasted` line that says what the pane showed when the prompt went in.

## 0.13.87

- **A bot can no longer stop, restart or update cornercase by any of its commands or requests.** The command line already refused `kill-server`, `restart` and `update` inside a bot. Now the server also refuses them from a `cornercase`-access bot, along with `restart-when-idle` and `update-install`, with the same message, `a bot cannot stop its own server`.
- **A bot can no longer have cornercase write a file where it says.** Inside a bot, `cornercase config export --to FILE` is refused (leave out `--to` and it prints them), and a `cornercase`-access bot's `cornercase clone` is refused: a clone could put files where another program runs them.
- Inside a bot, each line of `cornercase requests --follow -` is now checked as the bot's command line is.

## 0.13.86

- **Gemini CLI, opencode, Cursor CLI and GitHub Copilot CLI can be bots.** `cornercase bot agents` and the new bot form list them, and each keeps its conversation from one message to the next.
  - Gemini CLI and GitHub Copilot CLI take both accesses. With `cornercase` access they read and write only the bot's own folder, and see your work through `cornercase`; on Windows they are `full` only for now. A Gemini CLI bot's rules are a file, `.gemini/cornercase-policy.toml` in its folder, that cornercase writes again before every turn.
  - opencode and Cursor CLI can be bots with `full` access only: their permission rules cannot keep a bot's writes in its folder.
  - Grok Build and Vibe CLI cannot be bots yet.
  - Recap still uses Claude Code or Codex.
  - The form's note under **Access** says `reads and writes only in its folder` for those two, and the open Access list has room for the reason an agent lacks `cornercase` access. GitHub Copilot CLI takes an effort only with a model you name (not `auto`), so `bot new`, `bot edit` and the form refuse it otherwise.
  - For programs, `bot agents` has an optional `reads` (`folder`) per agent (feature `bot-reads`).
- A bot whose agent stops with an error on its standard error (GitHub Copilot CLI, Cursor CLI) now shows the agent's own words in its chat, instead of only `exited without answering`.
- On Windows, an agent installed with npm starts its bot turns and the Recap without going through `cmd.exe`, so a message with line breaks reaches it.

## 0.13.85

- **A bot can schedule its own work.** Tell it "review my pull requests every weekday at 9" and it adds a routine (`cornercase queue add --every 'weekday 09:00'`, or `--at 'tomorrow 9:00'` for once). Each run is a new conversation that reads the bot's `bot.md` and `memory.md`, and it answers in the chat as one block: `↻ Review PRs · 09:00`, its steps folded, then its answer. The answer counts as unread and notifies with a ` go ` that shows the chat at that run. A run that fails says why and offers ` run again `. The next time you write, the bot is told what its routines answered since your last message. Routines run only while the server runs, as every routine does.
- **In the window**: the Queue tab lists a bot's entries as `bot prs`, and an `answered` row opens the chat at that run. The schedule form's **Where** lists your bots (their agent, model and account are their own, so those rows give way to `set by the bot`). A bot's row shows `next 09:00` while it is idle, its card lists its routines, the empty chat offers a scheduling example, and removing a bot removes its routines too.
- **For programs**:
  - `cornercase queue add --bot ID` and `queue list --bot ID`; inside a bot, `queue add` with no place schedules for that bot.
  - `bot list --json` has `routines` and `next`, and `bot remove` answers the removed entries and an undo number.
  - A run's chat lines carry `routine`, its entry ends `answered`, and `cornercase contract` lists `bot-routines`.
  - A bot can only schedule and change its own queue entries.
  - `queue.json` is version 3 while it holds a bot's entry: an older cornercase reads it as empty and leaves it alone until you change its queue.

## 0.13.84

- **cornercase tells you when a flow role's agent exits.** When an agent of a flow's team exits by itself (a crash, a stray `kill`, `/exit`), the window shows a toast naming the role with ` reopen `, which starts it again in its pane, and a desktop notification while you are not looking at its tab. A member is told only while **notices for subagents** is on, as when it fails. It is told once: a restart does not tell it again, and it is told again only if the role comes back and exits again.
- **`send` no longer types into the shell of a flow role whose agent exited.** `cornercase send`, `todo send`, **send now** and the orchestrator's own sends to its team refuse it, naming the pane and the role, with `cornercase agents reopen --workspace N`, which brings it back. `--force` does not lift it: the text would run as a shell command.
- **For programs**: `cornercase events --notices` gets a `flow-exited` message for each exit whose tab is not seen, with the role's pane, `run` and `role`; `cornercase contract` lists `message-flow-exited`; the refusal's code is `conflict`.

## 0.13.83

- **A command with `--boot` reaches the server in one round trip instead of two.** A program that polls `ports`, `files list` or `changes file` with `--boot`, as a window that draws another machine does through `--remote`, no longer waits for a `contract` request before each read. The same goes for every command whose request a server from before `--boot` (0.12.108 and older) does not have: such a server refuses it by name, so nothing is done there, and the command still says that the server would ignore `--boot` (status 1). Commands such as `close`, `rename`, `send`, `read` or `events`, which such a server would carry out, still ask it first, unless a check the command makes anyway, such as `--view`'s, already showed that it knows `--boot`.
- A command with `--boot` now does its own checks before it reaches the server, as it does without the flag: `paste-file --boot` refuses an empty file before it connects, and a usage error comes before a server that is not running.

## 0.13.82

- **A bot can only type into your agents.** For a bot with `cornercase` access, the default, the server now refuses its `cornercase send`, `keys`, `input`, `paste-file`, `held --send-now` and `todo send` into a pane that runs no agent (a shell, an editor, an agent that exited back to its shell), and `new-tab` or `split` with a command. Writing to an agent works as before. The server knows a bot's commands by their process, not by a variable the bot could drop. It also refuses a bot's changing a bot's access, writing to a bot with `full` access and changing cornercase's settings, which would lift that limit.
- **What a bot starts ends with its answer.** When such a bot answers, anything it left running in the background is stopped, as `cornercase bot stop` already did.

## 0.13.81

- **A window that draws Settings shows the phone app's and remote access's notes as they change.** `config.revision` (in `cornercase status --json`, `status --follow` and `view`) now moves each time the note under **phone app** or **remote access** changes: ready at an address, waiting for a Wi-Fi or Tailscale address, a port another program holds, Tailscale answering, a browser connecting or leaving. A program that reads `config` again only when the revision grows no longer keeps showing an old note. `cornercase config set phone_app true` (or `false`) now answers with the note the phone app settled on, and `config set remote true` answers `starting…`, the revision moving again once Tailscale answers.
- **The phone app hears "going away" when you switch it off or the server stops, on Windows too.** cornercase now ends the stream right after its going-away close, so the app always tells a stopped command from a dropped link. When you switch the phone app off, it also waits up to 2 seconds for the app to close its side before it lets go. On Windows, the close could be lost and the app saw the connection break instead. Switching the phone app off takes no longer than before.

## 0.13.80

- **The window shows your bots.** Once a bot exists, a **Bots** section appears in the sidebar (` More ▴ › new bot… ` or `b` in the keys menu makes the first). A click on a bot shows its chat in place of the panes: what you wrote in bubbles, its answers in Markdown with highlighted code, the commands it ran folded under `+N steps`, and a spinner with ` stop ` while it works. Type in the field at the bottom and press `Enter` to send; a paste keeps its line breaks, `Esc` clears the field, and a message sent while the bot answers is held and goes next. A row shows the spinner, or `●` with the number of unread answers, and its ` ⋯ ` (or a right-click) has rename, edit…, new conversation, open folder and remove…, which asks first. The new bot form picks the agent (the ones that cannot be bots are greyed with the reason), the model, effort, account, access (full access is never chosen for you) and what the bot is for. The section folds, and the fold is kept. In a narrow window, ` Bots › ` in the projects menu lists them.
- **A bot's answer has a ` go ` in its toast, and a click on its desktop notification shows the chat.** An answer that arrives while you read that chat is not counted as unread and does not notify.
- **A link in a bot's answer is copied when you click it**, not opened: a server never makes your window open an address.
- **For programs**: `cornercase bot edit --about TEXT` writes what a bot is for (`bot.md`), `cornercase status --json` has `shown_bot` while a window shows a bot's chat, and `cornercase contract` lists the features `bot-about` and `shown-bot`.

## 0.13.79

- **A flow's orchestrator takes its message after a restart.** After a restart, **reopen agents** or `cornercase agents reopen`, the orchestrator resumes its conversation and is told its team's new pane ids. When Claude Code was still finishing its resume, that message could stay in its input box, unsent, and the run stood still until you pressed `Enter` in its tab. cornercase now checks that the agent took it (it records the prompt or starts working), and when it has not, presses `Enter` again every 3 seconds, up to 4 more times. `server.log` has a `launch: enter again` line for each, and `launch: the agent did not take the prompt` when it gives up.

## 0.13.78

- **Pair the cornercase app on your phone.** Settings › Remote has a **Phone app** section: turn on **phone app**, select **pair a phone app** and scan the code with the app. It reaches this computer on your Wi-Fi or over Tailscale, with no ssh and no browser, and the code works once, for ten minutes. Each paired app gets a row there, and `Enter` on it forgets the app and disconnects it at once. The phone app has its own switch, code and list, apart from the browser's.
- **A program can pair it too.** `cornercase config pair app --json` prints the code's address and waits, like `config pair browsers`; `config pair app --routes --json` prints the addresses the app can use now, so an app that paired earlier can add a network that came up since; `config remove app.ID` forgets an app. `cornercase contract` lists the feature `cli-endpoint`.
- **For app developers**: a paired app runs commands at `ws://<address>:47682/cli`, one WebSocket per command: `{"argv": …}` in, `stdout` and `stderr` lines and one `{"exit": n}` out. See *Scripts and agents* in the docs.

## 0.13.77

- **Bots: agents of your own that you talk to.** `cornercase bot new prs --about "review my pull requests"` makes one, and `cornercase bot say prs "which of my PRs are blocked?" --wait` asks it. A bot belongs to no project but can see every one through `cornercase`: it answers in the same chat every time, keeps a memory of its own, and starts agents in your projects when it should. Claude Code and Codex can be bots (a Codex bot has full access only). Making a bot starts nothing and spends no tokens, a bot works only while the server runs, and the window shows bots in a later release. `cornercase bot list`, `history`, `reset`, `stop`, `edit` and `remove` do the rest, and the [Bots page](https://usecornercase.dev/docs/guides/bots/) says what each access allows.
- **Programs can follow bots.** `cornercase events` reports each line of a bot's chat, its turns starting and ending, and bots being created, edited or removed; `cornercase status --app` has the list as `bots`, and `cornercase contract` lists the feature `bots`.
- **Commands refuse to act on "here" inside a bot.** A bot runs in no pane, so `cornercase start`, `send` and the other commands that default to the pane they run in now ask it to name the project, workspace or pane, and `kill-server`, `restart` and `update` are refused there, as is a bot writing to itself.

## 0.13.76

- **A Claude Code agent waiting on a command it started in the background shows as working again.** Recent Claude Code versions report their own state to cornercase, and that report called the turn finished while a build, a test run or a Monitor started with `run_in_background` still ran. So the tab turned `✓` and told you it finished before the work was done, and `cornercase status` said `idle` or `done` with `background_shell: false`. `cornercase wait` and `--until idle` ended at once, `--until turn-over` said `done` instead of `shell`, and a routine with cleanup could remove its workspace under the running command. cornercase now also reads the session file Claude Code keeps, which still says when such a command runs: the tab keeps its working icon, `cornercase status` says `working (background shell)` again (`background_shell: true` in its JSON and in `--panes`), `events` says `shell`, and the agent counts as finished once that command ends and its next turn is over.

## 0.13.75

- **A command run on the other machine names it in the commands it says to run.** `cornercase --remote vps update`, `restart`, `kill-server` and the plugin commands now print `cornercase --remote vps …` in what they say to run, also with an older cornercase there, so the command works as written. `update --check` says `cornercase --remote vps update`. `logs` and `--json` output are printed as they are.
- **A refusal from a machine says which machine in the command it gives.** When `cornercase start --machine vps` is refused with ``such as `cornercase start claude` ``, it now says `cornercase start --machine vps claude`, and `flow run Nope --machine vps` says ``(`cornercase flow list` there)``, meaning run it on vps. `cornercase status` stays as it is, since it lists vps's ids. With `--remote devbox` the command names both: `cornercase --remote devbox start --machine vps claude`.

## 0.13.74

- **The Flow panel shows a role whose agent exited.** A flow role whose agent exited by itself (a crash, a stray `pkill`, `/exit`) no longer looks idle there: its row in **Team** and its box in the diagram read `exited`, with the cyan `▶` the workspace's row shows for it. Click that `▶` to bring it back in its pane, as the workspace's `▶` does (every exited role, the orchestrator last); a click elsewhere on the row still goes to its pane.

## 0.13.73

- **A message from another machine names that machine in the command it says to run.** When `cornercase --remote vps send --pane 7 --enter -- "…"` failed with `not confirmed`, the message ended with `cornercase read --pane 7` shows where it is, and that command, run as written, read pane 7 of this computer's server. Now it says `cornercase --remote vps read --pane 7`, with `--remote-command` when you gave one and also when `CORNERCASE_REMOTE` chose the machine. Every command a message from there names gets it (`cornercase --remote vps status` lists them, `cornercase --remote vps keys --pane 7 0`): in the command's error, in each line of `requests --follow` and `input --follow`, and in the `error` of each entry with `--json`. So do the messages this command writes about that machine (`config set` with an unknown setting, `account remove`, `flow hide`, `flow runs`, `agents close`, `plugin run`). `update`, `restart`, `kill-server`, `logs` and the plugin commands that run on that machine still print that machine's own messages as they are.

## 0.13.72

- **A merged run's message no longer points at the window's ▶.** The `flow-merged` message programs get from `cornercase events --notices` now reads `pull request merged in fix-login: 2 agents closed` (or `…: 5 agents closed, 15.7 GB of builds freed`), without ` · ▶ on the workspace reopens them`, which only the window can offer: a program brings the agents back with `cornercase agents reopen --workspace ID`. The window's toast still says it.
- **A program can tell when freeing a merged run's builds failed.** When `--free-builds` could not free a worktree or a folder, the `flow-merged` message has `failed: true` in `--json` (left out otherwise), where the window's toast shows ✗, so a program no longer has to read the words. `cornercase contract` lists the feature `message-failed`.

## 0.13.71

- **A flow role whose agent exits by itself can be brought back.** When a role's agent exits while its tab and its run are still there (a stray `pkill`, a crash), the workspace's ▶, **reopen agents** and `cornercase agents reopen` start it again in the pane it was in, with the role's model, effort, account and the run's folder, in its own conversation when cornercase saw one (also after a restart), or from its role's prompt. The orchestrator comes back last and is told where its team stands; an orchestrator that kept running is told which roles came back. `cornercase flow runs` shows `exited` for such a role instead of `-`, with the command that brings it back, and a run whose orchestrator's agent exited now counts as stopped: `stopped moving 5 min ago: the orchestrator's agent exited`. Programs read `exited` on each role of `flow runs --json` and in each workspace's `run` of `status --json`; `cornercase contract` lists the feature `flow-exited`.

## 0.13.70

- **One command frees the build folders of every merged worktree.** `cornercase worktrees free-builds --merged` deletes the git-ignored build folders (`node_modules`, `target`…) of every worktree whose branch is merged, as `free-builds` does for one, and keeps each worktree, its branch and its files. A worktree where a program runs, or whose build folder holds a git checkout, keeps its builds and is named with why, and the command then exits 3. `--check` says what would go, `--project ID` takes one project's worktrees, and `--json` gives one `free-builds` answer per worktree, so a routine can run it every hour.
- **`cornercase worktrees list` adds them up** on its last line, with the command that frees them: `62.0 GB of builds in 4 merged worktrees: cornercase worktrees free-builds --merged`. `worktrees list --json` has the same total as `merged_builds`, and `cornercase contract` lists the feature `merged-builds`.
- **The Worktrees dialog** says how much of the builds belong to merged worktrees, and **free merged** opens the free builds confirmation for all of them at once.

## 0.13.69

- **`start`, `new-workspace`, `flow run` and `focus` with `--machine` take that machine's `--boot`.** Give them the `boot` of the machine's entry in `cornercase status --json`, the one you read its ids in: when the machine's server restarted since, your server refuses with status 4 and sends nothing there, instead of starting work in, or showing, whatever took the id (`cornercase new-workspace notes --project 2 --machine vps --boot "$boot"`). A start that reaches a machine that restarted after it last reported is refused there the same way. They refused `--boot` before. `cornercase contract` lists the feature `machine-boot`; over the socket it is the `machine_boot` field of `start`, `start-with`, `new-workspace`, `flow-run` and `focus-machine`.

## 0.13.68

- Nothing changes for users: tests that failed at random on macOS are steadier, and a test that fails part-way no longer leaves running a program that ignores SIGTERM.

## 0.13.67

- **A program that holds a tunnel learns why it ended.** `cornercase --remote vps tunnel hold 5173` (forward or `--reverse`) prints one more line when it ends: `{"ended":"closed"}` or `{"ended":"forgotten"}` after `cornercase tunnel close` or `forget` on vps, exiting 0 as before, and `{"ended":"server-stopped"}` or `{"ended":"server-restarted"}` when vps's server stops or restarts, now exiting 7 instead of 0, so the program can hold the tunnel again once the server is back instead of guessing from timings. Killed, or with its output closed, it still exits 0 with nothing more. `cornercase contract` lists the feature `tunnel-hold-ended`.
- **Your server lists the tunnels of each machine.** Each entry of `machines` in `cornercase status --json`, `status --follow` and `view` has `tunnels`, the tunnels that machine lists (windows' and programs' holds, with their port, local port, state and holder), left out when there are none, so a program sees who else holds a tunnel to that machine without connecting there. `cornercase contract` lists the feature `machine-tunnels`.

## 0.13.66

- **Every command that reads an id can say which run of the server it is from, and so can `flow`, `go` and `clone`.** `read` (also `--last-message`), `wait`, `link`, `events`, `surface`, `view`, `processes`, `ports`, `pull-request`, `changes list`, `file`, `gap`, `shared` and `merge-check`, `files list`, `read` and `search`, `issue sources`, `list`, `read` and `people`, `worktrees list` and `size`, every `flow` command that takes `--project` or `--workspace` (`run`, `save`, `import`, `delete`, `default`, `order`, `close-when-merged`, `list`, `export`, `messages` and `files`), `go` and `clone` take `--boot BOOT`. A server that restarted since you read the id refuses with status 4 and prints nothing of it, instead of reading (or, for `flow`, `go --view` and `clone --view`, acting on) whatever took the id: `cornercase --remote vps read --pane 9 --last-message --boot "$boot"`. A stream (`events`, `surface`, `view`, `changes list`, `--follow`) is refused before its first line; one that is running still ends when the server restarts. `flow run --machine` refuses `--boot`, as `start` does.
- **`changes shared` works as a line of `requests --follow`.** It failed there with `cannot read the workspaces`.

## 0.13.65

- Nothing changes for users: tests that fail part-way no longer leave their stand-in programs running on the computer that ran them, and every sample of the `events` stream's format is now checked.

## 0.13.64

- **A flow run can free its build folders once its pull request merges.** `cornercase flow run … --close-when-merged --free-builds` (or `cornercase flow close-when-merged --free-builds` for a run already going) frees the build folders of the run's worktree and of its roles' own worktrees once its agents closed, as `cornercase worktrees free-builds` does: only the git-ignored folders on the project's list (`node_modules`, `target`…), and a worktree where a program still runs, or whose build folder holds a git checkout, keeps them. The toast and the `flow-merged` message say how much went (`pull request merged in fix-login: 5 agents closed, 15.7 GB of builds freed`) or why not. The worktrees, their branches and the run's folder stay, so reopening the agents rebuilds what they need. `--free-builds` needs `--close-when-merged`, and `--off` turns both off. `flow runs`, `status --json` and `flow run --json` show `free_builds`, and `cornercase contract` lists the feature `flow-free-builds`.

## 0.13.63

- **Most commands that act on an id can say which run of the server it is from.** `keys`, `held`, `input --follow`, `scroll`, `selection`, `split`, `focus`, `ratio`, `resize`, `redraw`, `view-set`, `move`, `group style` and `delete`, `open`, `new-tab`, `new-workspace`, `setup`, `start`, `agents close`, `reopen` and `forget`, `changes viewed`, `stage`, `unstage`, `discard` and `base`, `queue add` and `edit`, `todo send`, `account add` and `login`, `worktrees free-builds`, `config project` and `plugin run` take `--boot BOOT`, as `close`, `send` and the others already did. A server that restarted since you read the id refuses with status 4 and does nothing, instead of acting on whatever took the id (`cornercase --remote vps keys --pane 9 ctrl+c --boot "$boot"`). `input --follow --boot` ends with status 4 on the first line such a server refuses, and sends nothing after it. With `--machine`, whose ids are that machine's, `start`, `new-workspace` and `focus` refuse `--boot`. Commands that only read (`read`, `wait`, `events`…), `flow`, `go` and `clone --view` don't take it yet.

## 0.13.62

- **An agent whose turn ended on an API error shows as failed, not as waiting for you.** A Claude Code turn that ended on an API error (a Cloudflare block, a login that expired, a rate limit) showed as `waiting` for a question nobody had asked: `cornercase send` refused the pane, a flow's orchestrator was never woken and the run sat there for an hour. Now the tab shows the red `!`, the notice says `failed`, `send` takes the next prompt and `wait --until turn-over` ends `failed`. A flow wakes its orchestrator when a role's turn ended that way, saying the work was not done, and wakes an orchestrator whose own turn failed a minute later (then after 2 and 4 minutes, three times at most). A logged-out account is not told apart: it fails the same way and needs you to log in. `cornercase flow runs` says when a run has stopped moving and for how long (`stopped` in `--json`, feature `flow-stopped`).
- **A flow's orchestrator is told when it skips a stage.** When `cornercase send` moves the work on while an earlier stage has not run since the last change, or `cornercase mark` ends the run with stages still owed, it prints `warning: stage 3 (reviewer) has not run since the last change in stage 2: run it first, or say in your summary why not` on stderr (`warning` in the `--json` answer) and still goes through. The brief now says that every later stage runs again however small the change, a fix of docs only or a rebase included.

## 0.13.61

- **A program can open a port of your computer on a machine.** `cornercase --remote vps tunnel hold --reverse 9222` makes port 9222 of this computer reachable on `127.0.0.1` of `vps`, on a free port its `ssh` server picks, or on the one `--there 9223` asks for (it fails at once when that port is taken there). Once it is up it prints `{"port":41234,"local":9222,"url":"http://127.0.0.1:41234","direction":"reverse"}`, and it lasts until it is killed or `cornercase tunnel close --reverse 41234` runs on `vps`. An agent there can reach, say, a browser's DevTools port on your laptop, without an `ssh -R` that cornercase can't list or close. It listens only on the machine's loopback, which every user of a shared machine can reach. `cornercase tunnels` lists it (`41234 ← localhost:9222  up (reverse hold 4)`), `--json`, `status` and the `tunnel` events carry `"direction":"reverse"`, and `cornercase contract` lists the feature `tunnel-reverse`.
- **`tunnel hold` can ask for the local port it had before.** `cornercase --remote vps tunnel hold 5173 --local 54012` listens on 54012 when 5173 is taken on this computer (and on any free port when 54012 is taken too), so a program that holds its tunnels again after the connection drops keeps the address a browser tab has open.

## 0.13.60

- **`cornercase send`, `input` and `paste-file` can say which run of the server their pane id is from.** Ids last one run of the server, and two servers both count from 1. So a program that draws another machine's agents, or a script that read a pane's id there, could hand a prompt, a paste or a picture to whatever agent took that id when that server restarted on the way. With `--boot BOOT`, the `boot` from `status --json` or from a machine's entry there, a server that restarted since refuses. Nothing is sent, typed or pasted, and no file is kept there; the command prints why and exits with status 4 (`cornercase --remote vps paste-file --pane 9 shot.png --boot "$boot"`), as `close`, `rename`, `mark`, `move-pane`, `collapse`, `expand`, `account restart` and `context` already do. It works in every form (`send --tab` and `input --popup` included) and on a line of `requests --follow` for that line only. A server too old to know `boot` is refused before anything is sent. `input --follow` doesn't take it yet.

## 0.13.59

- **A flow run's folder is dated with your day.** Run folders in `runs/` were named after the day in UTC, so a run started just after midnight was filed under the day before (or, west of UTC, an evening run under the next day). New folders take your local day, the one `queue list` and the window show; folders made before keep their names.
- **A flow says which stages never saw the last change.** When a review or a test sends the work back, the Flow panel's heading lists the stages the work has not been through since, in orange (`stage 3 not run since the last change`), until each gets it again, so a fix that was never reviewed or tested shows. `cornercase flow runs` prints them (`ended with stage 3 not run on the last change` once the run ended), and programs read `not_run` in `flow runs --json` (feature `flow-not-run`).

## 0.13.58

- Nothing changes for users: tests that sometimes failed on CI (the flows' tests on macOS, and one about when a process started on Linux) now pass every time.

## 0.13.57

- **A program with no window can take the tunnels scripts ask for.** `cornercase --remote vps tunnel orders` prints a line once the server counts it, then one per order (`{"order":"open","port":3000}`, or `close`, `forget`), so `cornercase tunnel open 3000` on that machine asks it as it asks windows and waits for its answer: holding the port with `tunnel hold 3000` answers it, and `cornercase tunnel failed 3000 REASON` fails it with that reason (a `tunnel hold` whose `ssh` fails does that by itself). `cornercase tunnels --json` counts these programs in `takers`, and `cornercase contract` lists the feature and stream `tunnel-orders`.

## 0.13.56

- Nothing changes for users: two Recap tests that failed when run in the first minutes after midnight now pass at any hour.

## 0.13.55

- **Every role of a flow reads the whole task.** Starting a flow (with `cornercase flow run`, **start a flow**, an issue or a routine, here or on a machine) now saves the task to `task.md` in the run's folder before any agent starts, exactly as you gave it. Every role's prompt names the file, and the orchestrator passes its path instead of retelling the task, so the constraints of a long task reach the coder and the tester whole, not only what the orchestrator kept of them.
- **A fix goes through the reviews and tests again.** When a review or a test sends the work back, the orchestrator is now told to run the stage the work went back to and every stage after it again, in order, on what changed, and to do the final action (such as opening the pull request) only once each of them that has a loop answered clean or reached its limit. Before, a fix could go on unreviewed, or a pull request open with the last fix untested.

## 0.13.54

- **A queued agent's tab is named after the first words of its prompt.** An entry or a routine scheduled with a prompt and no name took the prompt's whole first line as its name, so a prompt of one long paragraph named the run's tab with the paragraph: `cornercase status` printed it on one line and `status --json` gave it whole. The name is now the start of that line, cut after a whole word at 40 characters with `…`, in the tab, the **Issues → Queue** list, `queue list`, `queue show` and the notifications, and the whole prompt stays in the entry (`queue list --json`). A name you gave with `--name` stays as you wrote it, an issue's entry keeps its number and title, and the entries and routines you scheduled before are renamed the same way once the updated server starts.

## 0.13.53

- **Programs can read what `cornercase update` did.** `cornercase update --json` prints one line of JSON instead of sentences: `{"outcome":"updated","from":"0.13.52","version":"0.13.53","path":"/home/me/.local/bin/cornercase"}`, `{"outcome":"up-to-date","version":"0.13.53"}`, or, when cornercase can't replace itself (Homebrew installed it, or you can't write to its folder), `{"outcome":"manual","version":"0.13.52","latest":"0.13.53","command":"brew update && brew upgrade cornercase"}`. `version` is the one on disk afterwards, on the machine it ran on, so another interface can offer the command to copy, or confirm an install on another machine (`cornercase --remote devbox update --json`) before restarting its server. With `--json` it asks nothing and never restarts the server: run `cornercase restart` when you choose. `--check --json` says what it would do, without installing.
- **`cornercase update` exits with status 6 when it can't install the release itself**, after printing the command to run, so a script can tell that from a failure, which still exits with 1.

## 0.13.52

- **A program with a flow editor of its own can offer opencode's models.** `cornercase config models AGENT` (the `agent-models` request) lists every model the flow editor offers for an agent: for opencode, every `provider/model` id of the models.dev list it caches, read when asked, so `cornercase config` still answers at once; for any other agent, the models `config --json` already lists. `--json` prints `{"agent": "opencode", "models": [...]}`. Each agent in `config --json` now says whether it keeps such a list (`catalogue`), and `cornercase contract` lists the feature `agent-models`.

## 0.13.51

- **See what a queued agent did, even once its pane is gone.** Each time a queued agent or a routine's run ends a turn, when its pane closes, and right before a routine's cleanup removes its workspace, cornercase keeps the agent's last message, its branch and its pull request with the checks as they were then. In **Issues → Queue**, click a run whose workspace was removed, an entry whose pane was closed, or a failed or missed run: a dialog shows when it started, its agent, branch, pull request and that last message, and **conversation** shows the conversation, up to its newest 1,000 messages with each cut at 32 KiB, for as long as the agent keeps it. A queued prompt now ends with one more sentence asking the agent to finish with a short summary of what it did and what is left. Scripts get `cornercase queue show ID` (with `--conversation` and `--json`), and `queue list --json` and `status --app` say when each entry's result last changed (`result_at`).

## 0.13.50

- **Tunnels are remembered per machine, and shared by your windows.** A window from `cornercase remote vps` now keeps its tunnels in `tunnels.json`, so the next window to that machine brings them back on the same port of your laptop. The machine button shows how many it holds (`vps ⇄2 ▴`) and its menu lists them: click one for **open in browser**, **close**, **open** or **forget**. Closing a tunnel keeps it as `closed` (`cornercase tunnels` lists it, **open** brings it back) and forgetting removes it (`cornercase tunnel forget PORT`). With two windows on one laptop, one runs the `ssh` and the other shows the tunnel up and takes it over within a second or two when the first one ends.
- **Hold a tunnel from a program with no window.** `cornercase --remote vps tunnel hold 5173` starts its own `ssh`, prints `{"port":5173,"local":5174,"url":"http://localhost:5174"}` once it is up and holds the tunnel until it is killed (exit 0), `tunnel close 5173` is run on the machine (0) or `ssh` fails (1). `cornercase tunnels --json` carries a `kind` (`window` or `hold`), and a hold's `tunnel` events carry `"kind": "hold"`.

## 0.13.49

- **Pasting one very long line no longer holds the window.** Text fields wrap long lines, and every wrapped row measured the whole rest of its line again, so one line of a few hundred KiB (a minified file, say) pasted into the flow import page, a prompt or a script took seconds to appear, even on a fast computer, and the window stopped responding meanwhile and again at each redraw. Each row is now measured once, so even a line at the import page's 256 KiB limit shows at once. Lines wrap exactly where they did.

## 0.13.48

- **Open a remote machine's dev server on your laptop.** In a window from `cornercase remote vps`, a workspace's **ports** dialog now offers **tunnel** on each port: it runs your own `ssh -N -L` to that machine, on the same port of your laptop when it's free (another one when it isn't, and the toast says which), and the row then shows `⇄ :5174` and offers **open** in your browser, **copy** of the laptop's address and **close tunnel**. A tunnel ends with the window, and comes back when the window reconnects. Scripts and agents get `cornercase tunnels`, `cornercase tunnel open PORT` and `cornercase tunnel close PORT` (also through `--remote`), and `status --json` and `events` list the tunnels. A tunnel only reaches the other machine's own `localhost`, and it is your own `ssh`, so your keys and `ProxyJump` apply.

## 0.13.47

- **On Linux and macOS, closing a tab, a workspace or a project no longer holds the window for a moment for each of its shells.** A closed pane's shell used to be given a fixed 50 milliseconds before cornercase first looked whether it had gone; it is now looked at at once, and again after a few milliseconds, with the same grace for a shell that ignores the hang-up before it is killed. Stopping the server with many panes open is quicker as well. Nothing changes on Windows, where a closed pane's shell already ended at once.

## 0.13.46

- **Flows with very long names save.** A flow's file is named after it, so a name past about 80 Chinese, Japanese or Korean characters, or about 240 letters, made a file name too long to save (0.13.45 lowered that limit a little). The file's name is now cut short, never in the middle of a character, so a flow saves whatever its name: it keeps its whole name, and two flows whose long names start alike get a file each.

## 0.13.45

- **Saving the same file from two places at once no longer breaks it.** cornercase writes each of its files (your settings, the session, the machines your windows reached, plugins, saved flows…) to a temporary file and then puts it in place, but every write of a file used the same temporary name. Two writes in the same instant, from two windows or from a window and a `cornercase` command, could mix their bytes and leave a broken file: a broken `machines.json`, for one, read as an empty list, so the next save kept a single machine. Each write now has a temporary file of its own, so the file is always one whole save, the last one.

## 0.13.44

- **Programs can add and forget the machines your window offers.** `cornercase remote --remember me@10.0.0.5 --command '~/bin/cornercase'` puts a machine on the list the machine button at the bottom of the sidebar offers, or gives one already there a new `--command`, and `cornercase remote --forget devbox` takes one off, as its **forget…** does. Like `--known`, they need no server and no `ssh`, and `CORNERCASE_REMOTE` changes nothing for them, so a machine another interface reached shows in your window's menu too, and the button shows once a program has added one. The window still asks before it first connects to a machine added this way, then stops asking; until then `remote --known --json` marks it `"unreached": true`. `ssh` must already know the host's key, since a window never asks for it: run `cornercase remote DESTINATION` once in a terminal, with the same `--command`, since a plain one clears the saved command. `--remember` and `--forget` refuse a `machines.json` that exists but can't be read, and change nothing. A destination that isn't one word, or starts with `-`, exits with status 2, and forgetting a machine that isn't on the list changes nothing and exits with 1. A window that is open sees the change once it connects again or forgets a machine, or when it is opened again, and a window that is on that machine writes its entry back when it reconnects.

## 0.13.43

- **Programs that draw cornercase can offer only what each agent can do.** `cornercase config --json` (and the `config` request) now lists `agents`: every agent the default agent setting can name, with its title, whether cornercase reads its status (`reads_status`: a routine can remove its workspace when it finishes only for those), whether a flow can run it (`flows`), and the models and efforts the flow editor offers for it. A form can grey the routine's cleanup box and offer a flow role's agents, models and efforts as the window does, instead of learning from a refusal. `cornercase contract` lists the feature `config-agents`.

## 0.13.42

- **Manage another machine's plugins from here.** `cornercase --remote devbox plugin link`, `unlink`, `install`, `update`, `remove`, `enable`, `disable`, `list` and `logs` now run on that machine, as its own `cornercase plugin` through `ssh`, with the same arguments, output and exit status, instead of refusing `--remote`; `CORNERCASE_REMOTE` sends them there too. A folder you give `plugin link` or `plugin install` is that machine's: absolute, or `~/…` in quotes for its home folder; a relative one is refused. At a terminal, `install` and `update` show their preview and ask there; a program shows it with `--preview --json` and confirms with `--commit SHA --yes`, so another interface can now turn a machine's plugins on and off, install, update and remove them, and read their logs. `plugin windows` still refuses `--remote`, since window processes run on the machine that shows the window.
- **`plugin link '~/code/my-plugin'` finds the folder in your home folder** even when no shell expanded the `~`, as `open` does.

## 0.13.41

- **Log an account in again from the command line.** Logins expire, and `cornercase account list --check` said `signed out` with no way back but typing the login yourself in a tab of that account. `cornercase account login claude work` opens the tab that `account add --login` opens, `work login`, running `claude auth login` with that account (`codex login` for Codex), and `--system` does it for the agent's own login. It takes `--workspace`, `--focus` and `--json`, refuses an account that does not exist, and refuses Gemini CLI, which has no login command, saying how to sign in instead. Through `--remote` it opens the tab on that machine.
- **Programs that draw cornercase** can do it with the `account-login-tab` request and show the tab in their own view with `--focus --view ID`, which `account add --login --focus` now takes too. `cornercase contract` lists the feature `account-login-tab`.

## 0.13.40

- **Programs that draw cornercase can open a long address that wraps.** Each pane of `cornercase surface` now carries `wrapped`, the rows whose line goes on in the next row because the terminal wrapped it there, so a program that draws the terminals can join them and open a long web address an agent printed (a pull request, a login, a preview) whole instead of cut at the row's end. It is left out when no row wraps, comes whole in a patch when it changes, and `cornercase contract` lists the feature `surface-wrapped`.

## 0.13.39

- **Programs that draw cornercase now hear every notice, not only the agents'.** `cornercase events --notices` also prints the server's notices that have no token, as a `message` event with a `kind`: `cornercase notify`'s text (`notify`, naming the pane it ran in), a queued agent or routine run that started, failed or kept its workspace, or a routine's run that missed its time (`queue-started`, `queue-failed`, `queue-missed`, `queue-kept`), a failed setup nobody was looking at (`setup-failed`) and a flow member waiting for you to accept Claude Code's bypass permissions mode (`flow-consent`). With `--json` each has the toast's text, `panes` and, when it is about one, the `project` and `workspace` ids; a `--pane` reader gets those naming its panes. So `cornercase notify` in a script now reaches a program that shows notices, with no cornercase window open. `cornercase contract` lists the feature `notice-messages`.
- **A flow run that closes its agents after its pull request merges now says so to those programs too**, as a `flow-merged` message with the window toast's text and the workspace, sent before the team's panes close, so a team's tabs no longer vanish from them without a word. Closing agents yourself sends none.

## 0.13.38

- **A program can list the machines your window reached.** `cornercase remote --known` prints the machines a window on this computer reached, with `cornercase remote` or the machine button at the bottom of the sidebar, in the order its menu lists them, each with the `--command` it was reached with, and `--json` prints them as `{"machines": [{"destination": "devbox", "command": null}]}`. Another interface that offers to move to another server can offer them too, and a `me@10.0.0.5` you reached from the window needn't be typed again. It reads this computer's list, with no server and no `ssh`, and `CORNERCASE_REMOTE` changes nothing for it.

## 0.13.37

- **New branches can start from the up-to-date default branch.** A worktree's new branch started from the commit your project's own folder was on, which is often behind when you work only in worktrees, so an agent or a flow started on an issue could work on old code without a word. Turn on **settings → Worktrees → new branches** and every new branch (the New workspace dialog, an issue's start, a flow, a queued start) starts from the project's default branch, fetched from its remote first, as a routine's runs already do. If the fetch fails (offline, a login), the start fails and says why, and nothing is made. A branch that already exists is checked out as before, without fetching.
- **`--fresh` and `--no-fresh`** on `cornercase start`, `new-workspace`, `flow run` and `queue add`/`edit` choose it for one start, whatever the setting says (`fresh` over the socket, `fresh_branches` in `cornercase config`), and `cornercase contract` lists the feature `fresh-branches`. `flow run --help` now says what a run's branch starts from.

## 0.13.36

- **The Recap reads at a glance.** `now` starts with **Needs you**, then **In progress**, then **Done today**, one short line per item and the empty sections left out. `yesterday` is a stand-up of at most a dozen lines, one per line of work rather than per conversation, and `7 days` gives two or three themes per project, its merged pull requests and what is still open. Prompts are no longer quoted in full: the recap says what was asked in a few words, and quotes one only when a few words say it best.
- **Needs you lists only what is open.** cornercase picks its items from what is live when the recap is written: an agent waiting on a question, one that failed or that you marked for review, and an open pull request whose checks fail. The agent only words them. A workspace you closed never shows there; work closed while an agent was still on it gets one line at the end, and a conversation whose pane went away when the server stopped reads as closed, not as still working.
- **A `now` that no longer matches is written again.** Within its 30 minutes, opening the panel, clicking `now` or `cornercase recap now` writes it again when something it says needs you no longer does, a conversation it names has closed, or something needs you that it doesn't name. Until the new one is in, the places that changed are struck through, and while it is not being written the line under the header starts with `outdated`. While the panel stays open it only marks them, since every run spends tokens: click `now` or `↻`. A recap written by an older version is written again the first time you open it.
- **For scripts**: `cornercase recap --json` has `outdated` and `changed` (the ids of the places that changed), and each place carries the `status` its conversation had, or the `checks` its pull request had, when the recap was written.

## 0.13.35

- **`cornercase flow save --check` tells a flow's own problems from a name conflict.** With `--json`, its answer has `own_problems`: how many of `problems`, from the first, are the flow's own (a role in no stage, an agent a flow doesn't take…), which stop a save. What comes after them is a name conflict (another flow of that name runs instead), which a save keeps, as Settings › Flows does, so a program with a flow editor of its own can keep its Save available when only a conflict is listed. A save answers `0`. Without `--json`, `--check` now says a flow whose only problem is a name conflict can be saved.

## 0.13.34

- **` send now ` no longer sends your half-written line with the message.** When `cornercase send` holds a message because you are typing in a pane, the bar's ` send now ` pasted it after what you had typed and pressed Enter, so the agent got your unfinished sentence glued to it. Now, while you have a draft in that pane, ` send now ` pastes the message after your draft and leaves the Enter to you: you see both, send them with Enter or edit them first, and a toast says so. Without a draft it sends the message at once, as before.
- **`cornercase held --send-now` does the same**, for programs that draw that bar themselves: it prints that the message waits for the person's Enter (`after_draft` with `--json`), and `cornercase contract` lists the feature `held-after-draft`. The program or agent that sent the message gets an error saying it is in the person's input, so it does not send it again.
- **A message's Enter now ends the draft it sends.** After `cornercase send --force --enter` pressed Enter over what someone had typed, the pane kept saying `draft` for up to a minute and held the next messages for a line that was already gone.

## 0.13.33

- **A flow run can close its agents once its pull request merges.** Start it with `cornercase flow run NAME … --close-when-merged`, or turn it on for a run already going with `cornercase flow close-when-merged` (`--off` turns it off). Once the run's pull request or merge request has merged and none of its agents has been working, waiting, starting or typed into for 3 minutes, its agents close as **close agents** does, so finished runs stop piling up idle agents. They are kept: the workspace's `▶` or `cornercase agents reopen` brings each back in its own conversation (opencode and custom agents start over), and nothing is removed from disk. A shell you opened in one of the team's tabs keeps them open. `cornercase flow runs --json` and `status --json` give `close_when_merged` on such a run, and `cornercase contract` lists the feature `flow-close-when-merged`.

## 0.13.32

- **`cornercase collapse` and `expand` can say which run of the server their id is from.** Ids last one run of the server, so a program that draws another machine's agents, or a script that read an id there, could fold or unfold another agent's team (or another group, project or workspace) when that server restarted on the way, which the window already guarded against for its own folds. With `--boot BOOT`, the `boot` from `status --json` or from a machine's entry there, a server that restarted since refuses: nothing is folded or unfolded, the command prints why and exits with status 4 (`cornercase --remote vps collapse --pane 9 --boot "$boot"`), as `close`, `rename`, `mark`, `move-pane`, `account restart` and `context` already do. It works in every form (`--group`, `--project`, `--workspace`, `--worktree` and `--pane`), on a line of `requests --follow` for that line only, and a server too old to know `boot` is refused before anything is sent.

## 0.13.31

- **A merged pull request shows as merged sooner.** For 5 minutes after a pull request's checks finish, when most get merged, cornercase keeps reading it every 20 seconds, as while they run, instead of once a minute. And coming back to cornercase's window reads every open pull request again at once, unless it was read in the last 10 seconds: one you just merged in the browser turns purple a few seconds after you switch back, on its row, in `cornercase status` and in every program that draws cornercase with `view`. Your terminal has to tell cornercase about focus, as most do. GitLab merge requests work the same way.
- **A program that draws cornercase gets the same with `view-set --visible`**: when its view comes back from `--hidden`, the open pull requests are read again, with the same 10 seconds. A project whose last read failed still waits its 5 minutes, and opening the dialog or `cornercase pull-request` still asks at once.

## 0.13.30

- **`cornercase mark`, `move-pane`, `account restart` and `context` can say which run of the server their pane id is from.** Ids last one run of the server, so a program that draws another machine's tab, or a script that read a pane's id there, could mark another agent, move someone else's pane, restart another agent's conversation on an account nobody picked for it (or replace a shell someone was about to type in), or start a second `claude` on another agent's conversation, when that server restarted on the way. With `--boot BOOT`, the `boot` from `status --json` or from a machine's entry there, a server that restarted since refuses: nothing is marked, moved, restarted or read, the command prints why and exits with status 4 (`cornercase --remote vps mark --pane 9 --boot "$boot"`), as `close` and `rename` already do. It works in every form of the four commands, `--tab` included, on a line of `requests --follow` for that line only, and a server too old to know `boot` is refused before anything is sent. Every other command prints what it printed.

## 0.13.29

- **Collapsing an agent's team now folds that agent, not its pane.** The fold in the agents section stayed on the pane: once the agent you collapsed ended and you started another one in the same tab, the new agent's own team was born hidden under `▸ +n`, and `cornercase status` still said `(collapsed)`. Now a fold lasts while the agent you collapsed runs there. It ends when that agent exits or another conversation starts in its pane, after a restart that doesn't resume it, and when you cancel its resume. It comes back with that conversation: after a restart, a restart on another account, or `--resume` by hand. opencode and custom agents keep their fold while their process runs, and not across a restart. `status`, `status --follow` and `view` give `collapsed` only while the fold holds.

## 0.13.28

- **`cornercase start --mode default` starts an agent with no mode arguments.** `default` comes first among an agent's modes in **Settings › Agents** and in `cornercase config --json`, but `start --mode` refused it, so with another mode chosen there no command could start an agent without it, on this computer or on a machine with `--machine`. It now starts the agent with only its extra arguments, and a mode the agent lacks is refused with its modes, `default` first. `cornercase contract` lists the feature `mode-default`.
- **`default` in the schedule form and in `queue add --mode` means no mode arguments too.** It used to mean the mode chosen in Settings, so an agent could not be scheduled without that mode. The form's **Mode** list now opens on the mode chosen in Settings, and `queue add` without `--mode` still takes it, so an entry you don't change is scheduled as before.
- A mode named `default` in `agent_modes` is ignored: that name always means no mode arguments.

## 0.13.27

- **An agent's children stay with the agent that started them, not with its pane.** Agents started by another agent (with `cornercase start`, `new-tab`, `split` or `setup`, or a `flow run`'s orchestrator) used to hang under whatever agent ran in that pane later: when the agent that started them ended and you started a new conversation in the same pane, a whole flow's team showed up under it in the agents section, and closing the new agent closed those in its workspace. Now they become rows of their own once the agent that started them exits or another conversation runs in its pane, and `cornercase status`, `status --follow`, `view` and the `opened` event give `parent: null`, as when the pane closes. An agent that resumes its conversation, after a restart or on another account, keeps its children, and a flow's members stay under their orchestrator.
- A pane started from a plain shell keeps that shell as its `parent` only while no agent runs in it, and until the server restarts.
- After this update, agents an older cornercase saved under a parent come back as rows of their own, since that session does not say which agent started them.

## 0.13.26

- **A change made with a command reaches your own UI at once.** On a server where nothing changed in the last half second, a fold, a rename, a move or any other change made with a command (not the ones that come at a pointer's pace, such as `input` and `scroll`) now reaches `cornercase view` and `status --follow` as soon as the command answers, instead of half a second later, and so does a change to what `status --app --follow` and `flow runs --follow` show. Changes close together still come at most one line every half second to `status --follow`, and a view's own changes (`view-set`) can come sooner in its lines.

## 0.13.25

- **Stop subagents from notifying you.** The new setting **notices for subagents** in **Settings › UI** (`notify_subagents` in `config.json`, on by default) decides whether the agents that other agents start also notify you. Turn it off and only the agents you started yourself make a toast, a desktop notification, a sound, or a Telegram or Discord message. A subagent still shows its `!` or `✓` in the sidebar until you look at its tab, and a subagent whose parent has closed notifies again as a main agent.
- **Scripts can tell a subagent's notice apart.** With the setting on, the `notice` event of `cornercase events` carries `subagent: true` for an agent started by another agent, and `cornercase config` reads and writes `notify_subagents`. The feature is `notice-subagent` in `cornercase contract`.

## 0.13.24

- **`cornercase flow run --focus --view` shows the run in that view.** A program that draws cornercase itself, such as an editor extension or a GUI, now lands on the orchestrator's tab of a flow it starts, as `start --focus --view` does for an agent, and the window stays where it was, with no Flow panel opening in it. Before, the view stayed put and the window moved to the run. Without `--project` the flow runs in the project the view shows, `--json` adds the view's `projection`, and `cornercase contract` lists the feature `flow-run-view`. With `--machine`, `--focus` takes no `--view`, as for `start`.
- `cornercase view --help` names every command that takes `--view`: `flow run`, and `open`, `clone` and `new-workspace`, which already took it.

## 0.13.23

- **Another app can tell that a machine's cornercase is older, and offer to update it.** A command sent with `--remote` to a machine whose cornercase is older than yours now exits with status 5 instead of 1, which a machine that couldn't be reached or has no cornercase also gave. With `--json` it also prints one line of JSON on standard output, `{"error": {"code": "older", "message": "…", "destination": "vps", "there": "0.13.19", "here": "0.13.22", "update": ["cornercase", "--remote", "vps", "update"]}}`: that machine's version (`null` when its cornercase is too old to say), yours, and the command that updates it from here as a list of words, with `--remote-command` when you gave one, so a program never builds it or reads the message. `cornercase remote` exits with 5 too when the other machine is the older one. `update`, `restart`, `kill-server` and `logs` run there without checking its version, so they don't give 5 and their success says nothing about it.

## 0.13.22

- **Each workspace's row says what its branch changed.** A git workspace's row now ends with `+640 −9`, in green and red: the lines it adds and removes since it parted from its base branch, committed or not, new files included, what the Changes panel's **All** tab counts. On a project's own checkout, that is its uncommitted changes and the commits not pushed yet. Only the rows on screen are read, one workspace at a time and each at most every few seconds, those with a working agent first. In a narrow column the count makes room for the name.
- **Your own UI can show it too.** `cornercase status --json`, `status --follow` and `view` give each workspace `against_base` (`base`, `files`, `added`, `removed`) while a window or a view draws its row, and `cornercase status` prints it as `16 files +640 −9 vs origin/main`. A view's lines now also count the workspace that view shows in `changes`. `cornercase contract` lists the feature `against-base`.

## 0.13.21

- **Choose the shell new panes start.** **Settings › UI › shell** lists the shells found on this computer (on Windows PowerShell 7, Windows PowerShell, cmd and Git Bash; on Linux and macOS the ones in `/etc/shells`) and takes any other program: a full path, one starting with `~/` or a name on the `PATH`. **shell arguments** adds options such as `-NoLogo` or `--login`. The next tab, split or workspace starts it, with no restart; panes already open keep theirs. In `config.json` it is `"shell": "pwsh"` or `{"program": "…", "args": ["…"]}`, and `cornercase config set shell … shell.args …` changes it from a script. A shell that cannot start falls back to the default with a warning, so a pane always opens.
- On Windows, choosing cmd or Git Bash makes a pane's folder be followed, and choosing Git Bash accepts the agent arguments Windows PowerShell 5.1 would split (cmd refuses words with spaces or quotes too).
- On Windows, in a pane whose shell is not PowerShell, cmd or a bash (nu, for instance), an agent starts only when no word of its line needs quotes.

## 0.13.20

- **A login lock is no longer taken for an account.** While Claude Code renews an account's login it keeps a folder such as `personal.lock` beside it, and for those seconds Usage ran a probe in it and `cornercase account list`, Settings › Accounts and the account menus listed it as one more account. Such a folder beside its account is no longer listed, and `cornercase account add` refuses a new name ending in `.lock`, or one whose `.lock` folder is already there. An account you already have with such a name keeps working.

## 0.13.19

- **Your own UI can say when a machine's link tries again.** `cornercase machines --json` and the `machines` of `cornercase status --app` and `status --json` now have `retry_at`, the UTC time a link that fell tries next, in the form of `seen`, so a card of your own can count down to it as the window's `reconnecting in 4 s` does. It stays put until that try fails, so `status --app --follow` prints a line when it moves, not every second; a time that has passed means the try is under way, and `cornercase machines retry`, this computer waking up or changing network move it to that moment. It is left out while the link is up or connecting, and while it waits on a person: `state` says why for an older cornercase, and `error` for a missing one, this computer or the same server as another machine. `cornercase contract` lists the feature `machine-retry-at`.

## 0.13.18

- **Remove worktrees from a script, those of closed projects and their branches too.** `cornercase worktrees remove --path FOLDER…` removes what `cornercase worktrees list` shows, as the Worktrees dialog does: an open workspace, a closed project's worktree with its teardown, a prunable entry, a folder whose repository is gone. `--check` says what the dialog's confirmation would name and stops nothing. Without it, a folder at risk (uncommitted files, programs working in it, commits that would be lost, a lock) is refused until you pass `--force` or `--unlock`, `--delete-branch` also deletes the branch (never the default branch or the main checkout's), and nothing `worktrees list` does not know is ever touched. It prints one line per folder, or the answer with `--json`, and exits 3 when a folder was not removed, a branch was kept, or a teardown failed. Another window or a script gets the same with the request `worktrees-remove`.
- **The Worktrees dialog is safer about branches and links.** With **also delete the branch**, a branch that gained a commit since the confirmation is kept and named, and a merged pull request no longer hides commits made after it: the red line says they would be lost. Removing a worktree whose folder was replaced by a symbolic link now fails with a message, where git would delete what the link leads to.

## 0.13.17

- **Connect a phone from another program.** `cornercase config pair browsers`, `telegram.chat` or `discord.chat` does what the window's pairing dialogs do, so a program that draws cornercase itself can connect a phone without opening the window. It prints the address the QR code holds and the lines under it (`--json` for one line of JSON each, to draw the code from `url`), and again when they change, stays open while it waits, and ends with `{"paired": true}` (with the chat's name for a bot) once the phone connects. Why it cannot comes in words: remote access off, Tailscale not ready, `paste the bot's token first`. The code is dropped when the command ends, also when whoever reads its output goes, after ten minutes at most, and never reaches the log. If the window's dialog or another command holds the same key, they share one code, and closing one leaves it working for the others. It works through `--remote` too.
- Scanning a Telegram bot's code with the phone already paired to it closes the dialog now. Before, the bot said hello and the dialog went on waiting.
- When a paired browser cannot be saved, its code keeps working, so scanning it again works once that is fixed.
- When a bot's paired chat cannot be saved, the pairing dialog says so and the phone can try again. Before, it looked connected until the next restart forgot it.

## 0.13.16

- **Import a VS Code workspace from a script or another app.** `cornercase open work.code-workspace` does what choosing that file in the folder picker does: a group named after the file (a group of that name is reused), each of its folders a project in it, a folder already open moved there, a folder's `name` kept as the project's name unless you named it, folders that are gone or on another machine skipped. It prints the group's id; `--json` prints `{"group", "name", "projects", "missing", "failed"}`, what the picker's message says, and it exits with 3 when a folder was gone or couldn't start its shell, or nothing was imported. `--focus` shows its first project. The file is read on the server's machine, so `cornercase --remote devbox open '~/code/work.code-workspace'` imports the one on `devbox`.
- **`cornercase open --into GROUP`** opens a folder in that group, or moves it there when it is already open, and imports a `.code-workspace` file there, as the group's **add project** does. Over the socket it is `open`'s `into`, with the feature `open-code-workspace`, for clients that draw cornercase themselves. A folder without it answers as before.
- In the folder picker, importing a folder whose project was still closing now opens it again, instead of adding the closing project to the group, from which it then disappeared.

## 0.13.15

- **A program that draws cornercase itself can keep the plugins' window processes running.** Run `cornercase plugin windows` for as long as your window is open, and what each plugin that is on declares as `[[window]]` runs beside it, as beside cornercase's own window: it picks up a plugin turned on or off within a second, starts again what stops, keeps what `plugin remove` waits for, and needs no server. With `--json` it prints one line per change (`running` with its pid, `stopped` with the seconds until it starts again), so your program can show it. It stops them all on a signal or `Ctrl+C`, and when the reader of its output goes away; `SIGKILL`, which is what Rust's `Child::kill` sends, can't be caught, so close the pipe or send `SIGTERM` instead. Two programs run two copies, as two windows do. It refuses `--remote`, since those processes run on the machine that shows the window. It stays the version it started as until you start it again, and what it starts after `cornercase update` gets the new binary as `CORNERCASE_BIN`. On Windows a reader that left is noticed only at the next line it can't write. Settings › Plugins and `plugin status` now name the command where they say where a window process runs.

## 0.13.14

- **`cornercase start --placed`: the new tab's ids as soon as it is open.** A program that shows the new tab itself no longer has to wait for the agent, or to guess which tab is the new one: `cornercase start claude --machine vps --project 2 --issue '#7' --placed --json` answers with the project, workspace, tab and pane once the tab is open, here or on a machine, even while the agent asks whether to trust the folder, and the launch goes on, as it does from the window's dialogs. It takes no `--wait`, `--until` or `--timeout`, and it needs a server of 0.13.0 or newer, which the command checks.

## 0.13.13

- **Run a worktree's setup again from a script or another program.** `cornercase setup --workspace ID` (or `--worktree BRANCH`; by default the workspace it runs in) does what **run setup** in the workspace's menu does: a new tab runs the project's setup with `CORNERCASE_ROOT`, `CORNERCASE_WORKTREE` and `CORNERCASE_BRANCH` set, the workspace reads `setup: running`, its failed mark goes, and agents started there wait for it. It returns once the setup is done, with the pane's id, or exits with 1 naming the exit status. It takes `--focus`, `--view` and `--json` as `new-tab` does, and says why it refuses a workspace that is not a worktree, a project with no setup or a setup already running. Other programs send the `run-setup` request. `new-workspace --worktree` no longer says that an agent did not start, since it starts none, and it now fails when the setup's tab is closed before the setup ended.

## 0.13.12

- **The server of the Discord forum can be picked from a script or another program.** With forum mode on and the app in several of your servers, `cornercase status --app` now lists them in Discord's `forum`, as `servers`, each with its `id` and `name`, and `cornercase config forum-server ID` picks one, as a click in the forum's dialog does: the channel is made there, the same message shows, and `forum` goes on to `ready`. An id that is not in the list, or a moment when no pick is waiting, is refused and says why. Nothing changes in the window.
- `cornercase status --app` no longer names a step of the forum's setup once the bot or its paired chat is gone.

## 0.13.11

- **A program with a view of its own can run a plugin's buttons and popups.** `cornercase plugin run PLUGIN ACTION --view ID` runs a `button` action on what that view shows rather than on what cornercase's window shows: it gets `CORNERCASE_CONTEXT=button`, the view's ids and its workspace's folder. A popup action opens with it even with no window attached, sized from the view, so someone who only uses that program can open one, and it follows `view-set`. If the view goes away, the popup stays open as it does when the last window leaves. Without `--view` nothing changes. `cornercase contract` lists the feature `plugin-run-view`, and socket clients send `view` beside the command, as for `focus` and `start`.

## 0.13.10

- **Clone with the files git ignores, from a script.** `cornercase clone URL FOLDER --file .env --file web/.env.local` copies those files into the new clone with their permissions, as the Clone on machine dialog does with the ones you tick. With `--remote` the command reads them on your computer and the other machine writes them, so another program can offer the same form: `cornercase --remote vps clone git@github.com:acme/shop.git '~/code' --file .env --from ~/code/shop --json`. A path out of the repository, a missing file, a folder, a link or a file over 1 MB is refused by name before anything is cloned. A file the clone can't take, such as one the repository has, is named, under `unwritten` with `--json`, and the command exits 3.
- **List what can be copied.** `cornercase clone --list-ignored --from ~/code/shop --json` prints the git-ignored files the dialog offers, each with its size and `too_big`, and `left_out` for those past the first 200. It reads your computer's folder, with or without `--remote`, and needs no server.
- On Windows, `--file` and `--list-ignored` say they aren't supported yet, as the dialog does there.
- The Clone on machine dialog no longer offers a file whose name isn't UTF-8, which made the whole clone fail when ticked, and a file it can't open now names itself in the toast.

## 0.13.9

- **A program that draws cornercase can now act on a held message.** When `cornercase send` holds a message because someone is typing in a pane, the window's bar offers ` send now ` and ` wait turn `. `cornercase held --pane 9 --send-now` does the first (the first held message goes at once, as `send --force` does, still after an earlier message's Enter) and `cornercase held --pane 9 --wait-turn` the second (it only says the person saw it). Both refuse in words when nothing is held in that pane, and print what is held now (`--json` for `held_sends`, `held_from` and `held_queued`); the `held` request does the same on the socket. Each pane in `status --json`, `status --follow` and `view` also has `held_from`, the pane that sent the first held message, and `held_queued`, true once ` wait turn ` covers the newest one, so another window's bar can read as this one's. Nothing changes in cornercase's own window.
- `cornercase status --help` now lists every column of `--panes`, in order: it left out `held_sends`, `draft`, `account_restart`, `pid` and `memory`, so counting positions from it read the wrong column.

## 0.13.8

- **`cornercase close` and `rename` can say which run of the server their id is from.** Ids last one run of the server, so a script or another window that read an id, and then met a restart on its way, could close or rename whatever has that id now. With `--boot BOOT`, the `boot` from `status --json` or from a machine's entry there, a server that restarted since refuses: nothing closes or changes, the command prints why and exits with status 4 (`cornercase --remote vps close --workspace 7 --boot "$boot"`). It works in every form of the two commands, with `--worktree`, `--check` and `--agent`, on a line of `requests --follow` for that line only, and against a server too old to know `boot` it is refused before anything is sent, since that server would ignore the flag and act. Every other command prints what it printed.

## 0.13.7

- **Copy a changed line with its tabs from your own client.** `cornercase changes file --json` and `changes gap --json` now give a line that holds a tab a `raw` beside `text`: the line as it is in the file. `text` stays what a window draws, with tabs as four spaces, so a script or another UI that reads it sees nothing change; one that copies takes `raw` when a line has one, and a Makefile rule or a Go line pastes as it was. `cornercase changes file --help` lists every field of a line.
- A selection copied in the Changes panel of a machine's workspace keeps its tabs now, as it does on this computer.

## 0.13.6

- **Another window or a script can tell when the accounts change.** `cornercase status --app` now has `accounts_revision`, a number that moves each time the accounts `cornercase account list` names change: `account add`, `account remove`, or a folder another program made or deleted, seen within a second. `cornercase status --app --follow` prints a line for each change, so a client lists the accounts again only then, rather than on a timer, and a first account added by a command typed in a pane reaches it at once. Nothing else told it before, since neither of these changes `config.json`. The number is left out until it first moves, so nothing changes on a server without accounts, and `cornercase contract` lists the feature `accounts-revision` to tell this server from an older one. Nothing changes in the window.

## 0.13.5

- **A machine's last stats, without waiting for it.** `cornercase stats --cached --machine vps` and `--machine all` answer at once with the numbers your server read last and ask nobody, as `usage --cached` does: each machine with when it was read and last seen, its state and any error. Under `all`, a machine with no numbers yet is left out of the sum with `not read yet`; named alone, it fails and says why. A window or a script can show those numbers first, then run `cornercase stats --machine all` and show the fresh ones when they come. It is the `cached` field of the `stats` request, with the feature `stats-cached`, so a program can check that the server has it.
- `cornercase stats --machine vps` of a machine that is down now puts its numbers on the right days of the heatmap, as `--machine all` and the Usage dialog already did.

## 0.13.4

- **Machines: a machine's agents in the agents section.** With the agents section on (Settings › UI › agents section), every agent running on a linked machine gets a row there beside yours, under its project and tagged `☁ vps`, with its state, kind, model and context. A click shows that agent's tab on the machine, live, as a click on its workspace in the sidebar does. The rows fold like yours: the arrow, the `+n` and the attention of the hidden agents, and **collapse** / **expand** in the menu fold the agent on its machine. A machine that is down keeps its rows, dimmed, with `seen 2 min ago`, and pressing its arrow there says that nothing was sent. The compact mode's `Agents` menu lists them too.
- **Not on those rows yet:** close agent, mark as pending review and view context.

## 0.13.3

- **`cornercase status --json`, `status --follow` and `view` name the conversation a pane's agent is in**, as `conversation` on each pane: the id `places` gives in `cornercase recap --json`, `null` until the agent has one (for most agents, until its first prompt) and always for opencode. A program driving cornercase can now follow a recap's place as the panel's links do: the pane with the place's `agent` and `conversation`, then `pane` while `boot` is the server's, so it finds a conversation that a `cornercase restart`, or `agents close` and `agents reopen`, moved to another pane. A new id sends one more line to `status --follow` and `view`.
- **A recap's place keeps its conversation's id once the pane closed.** A conversation whose id came after it was first seen, as it does for most agents, had none in the journal, so a place written while it was closed could not find it again after `agents reopen`, in the panel or from a script.

## 0.13.2

- Nothing changes for users: the code behind the commands moved into smaller files, to make room for the next ones.

## 0.13.1

- **Routines: queue entries that repeat.** In the schedule form (` Issues ` › `Queue` › ` new `) the kind of time now also has `every` (30 minutes up to a year: minutes, hours, days or weeks), `every day at`, `every weekday at` and `every week on`; from the command line, `cornercase queue add --every 2h`, `--every 'day 09:00'`, `--every 'weekday 09:00'` or `--every 'monday 09:00'` (at least 30 minutes apart). Each time a routine fires it starts its agent, or a flow with `--flow`, in a new workspace of its own: cornercase fetches the project's remote and makes a worktree from the up-to-date default branch, on `routine/<name>-<date>-<time>`. If the fetch fails, the run fails and says why, rather than starting from stale code. Only git repositories can have routines. A run always starts, even while the previous one is still working; occurrences are counted from the schedule, so they never drift, and `every day at 09:00` stays at 09:00 across daylight saving changes. A routine only runs while cornercase's server does: if it was down for several occurrences, one `missed` run records the gap and the routine goes on with the next one after now. The checkbox `remove the workspace when it finishes` (`--cleanup`, off by default) removes a run's workspace and branch once its agent has been `done` for 3 minutes, but only when nothing would be lost: with uncommitted or unpushed work or a lock it stays and a `kept` run says why, and an agent that is still working or waiting, or whose finish you have already seen, is never removed. The countdown only runs while the server that started the run stays up: after a restart that run's workspace stays. The Queue tab shows each routine with its next time and `↻ every …`, its last 10 runs under its label, and ` pause `, ` resume ` and ` start now `; ` remove ` takes a routine and its runs away with ` undo `. `queue pause`, `queue resume`, `queue add --every` and the new `repeat`, `flow`, `cleanup`, `paused`, `next` and `routine` fields of `queue list` and `status --app` are reachable over the socket (the `queue-routines` feature). A queued agent's start or failure now also reaches Telegram and Discord while you are away, and `in 1w` works as a delay.

## 0.13.0

- **Machines: run your agents on another computer, and follow them from here.** List a cloud VM, the desktop at home or a Mac mini in the new **Settings › Machines** tab, and start issues, flows and workspaces on it from the dialogs you already use. Its workspaces show in your sidebar beside yours, you hear when its agents need you, and a click shows its tab here, live, to work in. Your cornercase server keeps a link to the cornercase server on each machine through your own `ssh` (your config, keys and jump hosts apply; cornercase never sees a password or a key). It starts the server there when none runs and never stops it: closing the window, restarting cornercase here, this computer sleeping or the link dropping leave everything on the machine running. The guide is at https://usecornercase.dev/docs/guides/machines/.
- **To start**, install cornercase on the machine (this version or a newer one, on the `PATH` of a command run through `ssh`, or in `~/.local/bin`, `~/.cargo/bin` or Homebrew's folders), connect once by hand (`ssh you@host true`) so the key and the host are known, since the link never asks, then click **+ add machine** and give it a name, an icon, the `ssh` destination (`user@host` or a `Host` of your `~/.ssh/config`) and the folder its clones go in (`~/code` by default). Each row says whether the machine is **linked** (with its version), **unreachable** (for how long, and what `ssh` said) or runs an **older** cornercase, with an **update…** row that updates it there. Searching the settings, or the window's search, finds the tab, each machine and **add machine**.
- **Start an issue, a flow or a workspace on a machine.** The Issues dialog, **start a flow…** and **new workspace** have a `run on` row: pick a machine and the work starts on its server, in its clone of the project, then shows in your sidebar and is selected, as soon as it is there, also while the agent asks whether to trust the folder. Before anything starts, the dialog checks the machine: the account step lists its accounts, the agent row says when the agent isn't installed or logged in there and offers **open login tab**, a tracker the machine can't reach is named, and **start a flow** lists the machine's own flows. A project needs a git remote to run elsewhere, since that is how cornercase finds the same project there, and **schedule** is hidden while a machine is picked.
- **Clone a project there, with the files git ignores.** When the machine has no clone of the project yet, **start** opens **Clone web-shop on vps**: the remote's address (which you can change), the folder there, and the project's git-ignored files, such as `.env`, each with a box that starts unticked. Only the files you tick are copied, with their permissions, never an ignored folder like `node_modules`, a link, or over a file the repository has. The clone runs on its own while you go back to the dialog, and a toast says how it went.
- **A machine's workspaces in your sidebar.** They show under the project here that is a clone of the same repository (https, ssh and `~/.ssh/config` aliases of one repository pair), after your own, tagged with the machine (`☁ vps`), with their tabs, agents' states and context lines; a project with no clone here gets a row at the end. When the machine is down its rows stay, dimmed, saying when it was last seen. When an agent there needs you, fails or finishes, you get the toast, notification and sound you get for one here, `claude on vps needs you in web-shop › main`, and ` go ` shows it. Its `×` and ` ⋯ ` rename it, close it, or remove its worktree there, asking first and showing what the machine found (changes not committed, a lock, its teardown), as for a workspace here.
- **Work in a machine's tab from this window.** A click on a machine's workspace or tab shows its active tab as it is on the machine, splits included, streamed as it happens and sized to your window. What you type and paste goes to its active pane, the mouse to a program that reads it, the wheel scrolls a pane's history, a click picks another pane, the dividers drag, and text you select is copied to this computer's clipboard, also what a program there copies, such as Claude Code when you select in it. While the machine is down the last screen stays, dimmed, under `vps unreachable` and the time to the next try, nothing you type is sent or kept, and the tab comes back live when the machine does, with nothing restarted on either side.
- **Changes and Files of a machine's workspace.** With one picked, ` Changes ` lists the files changed on the machine, with its Uncommitted, Commits and All tabs, the filter and the diff, and ` Files ` browses, searches and opens its files in the viewer. Both only read: staging, discarding, picking the base and opening a file in an editor aren't offered.
- **Stats and plan usage of every machine.** The Usage dialog has a row that picks **this computer**, one machine or **all**: Stats adds the machines up hour by hour (the most agents at once is the largest peak of one machine, not a sum), and Limits lists each machine's accounts, showing a Claude Code account logged in on two of them once, never added. A machine that is down shows the numbers it gave last and when.
- **Everything from scripts.** `cornercase machines` lists the machines with their state, and `machines add`, `edit`, `remove`, `update` and `retry` change them. `cornercase status` lists each machine's projects, workspaces and tabs after yours, and which project here each one pairs with; `focus --machine vps --workspace ID` shows one; `start`, `new-workspace` and `flow run` take `--machine vps`; `stats` and `usage` take `--machine vps` or `--machine all`; `events --notices` names the machine; and `cornercase --remote vps rename|close|changes|files` acts on a workspace there. Other apps get the same through the `machines`, `focus-machine` and `clone` requests and a `machine` field on `start`, `start-with`, `new-workspace`, `flow-run`, `stats` and `usage`; `placed` on `start` and `start-with` answers once the tab is open, without waiting for the agent to take its prompt; `cornercase contract` lists the features `machines`, `machine-workspaces`, `machine-start` and `machine-usage`.
- **Clone a repository from a terminal or a script.** `cornercase clone URL [FOLDER]` clones into a new folder named after the repository inside FOLDER (the current one by default), opens it as a project and prints its path; with `--remote` it clones on that machine. It refuses a folder that is there and not empty, a failed clone leaves nothing behind, and its messages never repeat the URL, so a token in it stays out of them and the log.
- A removal of a worktree, here or on a machine, whose teardown or a role's worktree fails now says `removed …, cleanup failed in part, see server.log`, and the log keeps the whole reason that a one-line toast used to cut. `account list --check` also says which agents the server finds installed, under `agents`.
- **What machines don't do yet.** A machine's tabs have no `×`, ` ⋯ ` or `+ Tab`, and its panes can't be split, closed or moved from here; clicking a path, opening links and pictures don't work in its tab; Changes and Files only read. Scheduling an agent there, sending it a TODO or a Telegram or Discord message, and starting work from a project that is only on the machine come later. A machine must run Linux or macOS (the link needs `sh` there): a Windows computer can link to machines but can't be one, and from a Windows computer a clone copies no git-ignored files yet. The links have been tested against a stand-in for `ssh`, not yet against every SSH server setup: if one misbehaves, please open an issue. A machine can't be called `all`. **Settings › Machines** keeps its own list, apart from the machine button that moves the window (0.12.291): a machine added in one isn't offered in the other yet.

## 0.12.292

- **Recap: an agent sums up what your agents did.** Click ` Recap ` in the footer (beside ` Worktrees `), the icon in the icon bar, the entry of the compact menu, or press `s` in the keys menu. The panel opens in the column right of the pane, and has three choices: **now** (where things stand, with what waits on you first: a question an agent asked, failing checks, work closed halfway), **yesterday** (Done / In progress / On you for the last day you worked with agents, so on Monday it is Friday) and **7 days** (per project: the themes, what was closed, what is still open). It quotes what you asked each agent, and every conversation and pull request it names is a link that takes you there. It covers every project, and only agent conversations.
- **cornercase now keeps a journal of your agent conversations for 30 days**, in a `journal` folder beside `stats.json`: when each conversation started, which prompts you sent, when it was working, waiting or done, and the project, workspace and tab it belonged to, so a workspace closed yesterday or whose worktree is gone still counts. It holds pointers to the agents' own transcripts, not the text. Conversations from before this version are not in it.
- **A Claude Code or Codex that you choose writes the recap in the background**, with no pane and with read-only tools, in its own folder (`recap`), never in a project. Settings > Agents > Recap sets the agent, its account, model, effort (low by default), the language (the one your prompts are in by default) and extra instructions such as `group by client`; all but the account go with *share settings*. `yesterday` is written once per day and `now` is kept for 30 minutes; ↻ writes it again.
- **`cornercase recap [now|yesterday|week]`** prints the recap (`--json`, `--fresh`, `--agent`, `--account`, `--model`, `--effort`, `--language`), `cornercase recap --dossier` prints what the agent reads without running one, `cornercase events` reports a recap starting, finishing or failing, and the `recap` request and feature are in the contract.

## 0.12.291

- **Switch machines from the window.** Once a window has reached another machine with `cornercase remote`, the bottom of the sidebar names the machine it is on, beside `Worktrees` (`devbox ▴`, or `this machine ▴` once you come back), and its menu moves the window to this machine or to any machine a window reached before, with the `--command` it was given then, without closing it: the shells and agents of the machine you leave keep running there. **add machine…** reaches a new one once the window itself asks you to confirm, so a server on another machine can't send your laptop's `ssh` anywhere on its own, and **forget…** takes one off the list, kept in `machines.json` in cornercase's state folder. Until the other machine answers, the window stays where it was, so **back** (or `Esc`) and a failure, such as a key `ssh` refused or another version there, leave you there and say why. Like reconnecting, switching never asks for a password: use a key in your SSH agent. With the icon bar, the machine is an icon above Help.

## 0.12.290

- Nothing changes for users: a test that failed now and then on a busy machine now reads the answer to its own request.

## 0.12.289

- **Two windows started at the same moment now both open.** With no cornercase server running, a window started together with another one (two terminal tabs restored at login, say) could close at once with nothing on screen: the other window, checking that the server's socket could be made, listened on it for an instant, and the first took that check for the server. The check no longer takes connections, so both windows reach the one server. A folder where the socket cannot be made is now refused at once, with what to do about it, instead of after five seconds of trying to start the server.

## 0.12.288

- **A Windows computer can be the other end of `cornercase remote` and `--remote`**: when its OpenSSH Server runs commands with cmd or PowerShell instead of `sh`, cornercase finds out which on the first connection, remembers it for that host (in `remote-shells.json` in its state folder), and asks again by itself if the name later reaches another machine. It runs the proxy in a line written for that shell, looking for cornercase on the `PATH`, in `%USERPROFILE%\.local\bin` (where the installer puts it) and in `.cargo\bin`. `--command` takes the path of `cornercase.exe` (`~\` for your profile folder), and `open`, `config project` and `flow save --path` take Windows paths such as `C:\Users\me\src` for that machine. The first time, `update`, `restart` and `kill-server` through `--remote` ask you to run them again rather than repeat themselves there. Linux and macOS machines get the same command as before, and pay one extra `ssh` session only after a connection that fails before reaching cornercase.

## 0.12.287

- **cornercase now ships for Windows**: every release has a Windows build for x64 (Windows on Arm runs it too), installed from PowerShell or a command prompt with `powershell -ExecutionPolicy Bypass -c "irm https://usecornercase.dev/install.ps1 | iex"`, which also works again while cornercase runs. Updating from the app or with `cornercase update` works while cornercase runs: Windows cannot replace a running program, so the old `cornercase.exe` is kept aside as `cornercase.old.exe` and deleted the next time cornercase starts once nothing runs from it. Plugins can ship a ready-made archive for `x86_64-pc-windows-msvc`. The website says how to install, update and uninstall cornercase on Windows, and its Known limitations list what is not there yet: a Windows computer cannot be the far end of `cornercase remote` (a Windows window reaching a Linux or macOS server works), phone access through `tailscale serve` and the chat bots have not been tried end to end, an agent argument its pane's shell would split is refused (in PowerShell one holding `"`, or a space and a final `\`; in cmd one holding a space), a PowerShell pane is followed from the folder it started in unless its prompt reports one, and a background job counts as the running program. Nothing changes on Linux and macOS.
- **On Windows, an agent started in a Git Bash or cmd pane gets its arguments as given.** cornercase typed its line with PowerShell's quotes there too, so bash dropped a `'` from an argument (`O'Brien` arrived as `OBrien`), doubled a `’`, dropped a lone `\` (`..\docs` arrived as `..docs`), cmd passed an argument PowerShell quotes with its quotes on (`'it''s'`), and an agent given by a quoted path, such as one under `C:\Program Files\`, did not start at all. A Git Bash pane now gets the line quoted for bash, and a cmd pane each word as it is, with what cmd cannot pass still refused. Nothing changes in PowerShell panes, nor on Linux and macOS.

## 0.12.286

- **On Windows, opening cornercase from your phone finds Tailscale**: its command there is `tailscale.exe`, looked for on the `PATH` and then where the installer puts it (`C:\Program Files\Tailscale\`), where cornercase used to say Tailscale was not installed. `cornercase remote` and `--remote` work from Windows with the OpenSSH client that comes with it. A path given with `--remote` is now read as the other machine's: `/srv/shop` is no longer refused as relative from Windows, `flow save --path` and `flow delete --path` find the flow file there, and a Windows path such as `C:\…` is refused with how to write it (from Git Bash, which turns `/srv/shop` into a Windows path, write `//srv/shop`). A Windows computer can't yet be the other end of `cornercase remote`: Windows' OpenSSH Server runs commands in cmd, which has no `sh`. On Linux and macOS, a `tailscale` in a relative `PATH` folder or without its execute bit is now skipped, as the agents' lookup does.

## 0.12.285

- **On Windows, paths work the way Windows writes them.** A path a program prints in a pane with backslashes, with or without a drive (`C:\src\app\main.rs:10:5`, `.\src\x.rs`, `src\x.rs:3`), is a link that opens the file at its line, as `src/main.rs:12` already was; a UNC path to a share (`\\server\share\…`) is never a link. In the folder picker, `\` goes into the selected folder as `/` does, `/` or `\` with nothing typed goes to the root of the drive (or network share) you are on, and a drive such as `D:` followed by `\` goes to that drive, so a pasted `C:\Users\you\code\web` walks there. `cornercase plugin install` takes a folder with its drive (`C:\code\tools`, `C:/code/tools`) or starting with `~\` or `.\`, and refuses a UNC path to a share (`\\server\share\…`), or a folder that leads to one through a symbolic link, with a message saying so, before anything opens it; a drive letter you mapped to a share is not refused. Nothing changes on Linux and macOS.

## 0.12.284

- **On Windows, programs sharing a pane's console use up fewer of the questions cornercase lets wait when it looks for which files agents hold open.** Every program in a pane holds a copy of the pane's console input, and while one of them reads it Windows cannot name it through any of them. cornercase gave each program's copy one of the 16 questions it lets wait, so a few programs in panes could use them all up, and Codex, Copilot, Cursor and opencode could then lose their model and context line. Such a file now takes one, however many programs hold it. Nothing changes on Linux and macOS.

## 0.12.282

- **On Windows, an agent installed by npm as a `.cmd` starts in any folder**, `R&D` included: cornercase reads the shim npm wrote and types `node` with the agent's script instead, so its arguments never go through `cmd.exe`, and such a launch is no longer refused. A batch file it cannot read as an npm shim (pnpm's, an older npm's, one of your own) is still refused a line holding a character `cmd.exe` would read. Nothing changes on Linux and macOS.
- **On Windows, an agent is not started with an argument its pane's shell would split**: in a PowerShell pane, an argument holding a `"`, or a space and a last `\`, or a bare `--%`, reaches the agent in pieces under Windows PowerShell 5.1, so part of it could become an option of its own; in a cmd pane, so does one holding a space or a character `cmd.exe` reads. Such a launch is refused, and the message names the argument. JSON in `agent_args` was already losing its quotes in PowerShell and is refused there too. A Git Bash pane passes every argument whole, so nothing is refused there. Nothing changes on Linux and macOS.

## 0.12.281

- **The test suite now also runs on Windows in CI**, so every change to cornercase is checked there before it is released, as on Linux and macOS. Nothing changes in the app.

## 0.12.280

- **The search finds settings.** Typing in the search now also lists matching settings, after your projects, workspaces and tabs, so those keep their places. Each shows where it lives and its value, such as `UI › prefix key`. Click one or press `Enter` and Settings opens on that row, with nothing changed. A row that doesn't show yet is listed muted with what it needs.
- **`cornercase search TEXT --settings`** adds the matching settings to what was said, for scripts and other apps.

## 0.12.279

- **cornercase now runs natively on Windows** (Windows 10 1809 or later): the window, the background server, the shells in ConPTY (PowerShell by default, or the shell `SHELL` names, such as Git Bash), worktrees, the changes and files panels, processes, ports, the coding agents and the commands for scripts and agents. For now it is built from source, which needs Zig 0.15.2 and the Visual Studio build tools; there is no Windows release, installer or `cornercase update` yet. `cornercase remote` from Windows reaches a Linux or macOS machine, but a Windows machine cannot be the remote end yet; the Telegram and Discord bots have not been tried on Windows; and an agent installed as an npm `.cmd` shim does not start when its launch line holds one of cmd's special characters (`& | < > ^ % ! "`). Also on Windows: browser pairing tokens come from the system's random generator; a plugin that declares `platforms = ["linux"]` no longer loads there, and one that declares `windows` does and shows in the plugin catalogue; code in the changes and files panels is coloured; `~` means your user folder; a sound file can be given as a `C:\…` path; and cornercase does not open a network path (`\\host\share\…`) that comes from imported settings, a pane's output or a `.code-workspace` file, which could otherwise hand your Windows sign-in to that machine. Nothing changes on Linux and macOS.

## 0.12.277

- **On Windows, worktree setup and teardown scripts and plugin scripts run without a Unix machine's `sh`**, the next step of the native port (it still says it does not run on Windows yet). They go through Git for Windows' own `sh`, found only inside Git's install, or through PowerShell when Git is missing, and a plugin's arguments reach its program as written. A plugin's manifest is checked by its owner and access list, as its mode is on Unix. Nothing changes on Linux and macOS.

## 0.12.276

- **On Windows, cornercase can now see which files a program holds open**, the next step of the native port (it still says it does not run on Windows yet). That is how it finds the records of Codex, Copilot, Cursor and opencode for a tab's model and context line, so those agents can show it there as they do on Linux and macOS. A file whose name Windows cannot give at once (a pipe or console another thread is reading) is skipped rather than holding the rest up. Nothing changes on Linux and macOS.

## 0.12.275

- **On Windows, a read on cornercase's socket no longer waits forever when the other end sends its last bytes and closes right away.** Windows could leave such a read blocked although the connection was over, which would have hung `kill-server` waiting for the server to stop, or kept a server thread waiting for a client that had left. Nothing changes on Linux and macOS.

## 0.12.274

- **On Windows, cornercase finds the coding agents installed with npm, reads their folders from your profile and types their commands in PowerShell's syntax**, another step towards running there natively. It still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.272

- **On Windows, project, workspace and worktree folders are stored and shown without the `\\?\` prefix**, and sessions saved with it open with plain folders. cornercase still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.270

- **On Windows, programs in a pane get the mouse**, the next step of the native port (it still says it does not run on Windows yet). vim with `set mouse=a` and other programs that ask for the mouse, with escape codes or through the Windows console, get clicks, drags and the wheel through ConPTY. A program using the oldest mouse encoding gets no click past column or row 95, where Windows would turn it into stray keys, as in Windows Terminal. Nothing changes on Linux and macOS.

## 0.12.268

- **On Windows, the cornercase server stops cleanly when you sign out, restart or shut down**, the next step of the native port (it still says it does not run on Windows yet). Windows asks it before the programs in its panes, and it stops the way `kill-server` stops it: plugins stop and the TODO list, the queue and the stats are saved, without holding up the end of the session for more than a few seconds. `taskkill /pid` without `/f` stops it the same way. Nothing changes on Linux and macOS.

## 0.12.266

- **On Windows, the Ports dialog and `cornercase ports` list the TCP ports a workspace's programs listen on**, another step towards running cornercase natively there. It still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.265

- **Another step towards running natively on Windows: panes there now run their shell in ConPTY**, Windows' own pseudo console. A new pane starts your `SHELL` when Windows can start it, else PowerShell 7 (`pwsh`), else Windows PowerShell, else `cmd`, with the folder, size and variables cornercase gives it; the tab's name follows the program you run, and a shell that exits closes its pane. cornercase still says it does not run on Windows yet, since the window and the server are not ported. Nothing changes on Linux and macOS.

## 0.12.261

- **On Windows, cornercase can now stop a program and everything it started**, the next step of the native port (it still says it does not run on Windows yet). A program with a window is asked to close it and ended if it still runs 3 s later; a console program, which has no window to close, is ended at once. On Windows the dialogs and `cornercase processes stop` and `ports stop` say so without naming Unix signals. Nothing changes on Linux and macOS.

## 0.12.259

- **On Windows, cornercase now reads processes**: their trees, names, arguments, folders, memory and CPU, another step towards running there natively. It still says that it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.258

- Nothing changes for users: five tests that failed now and then on a busy machine now wait for what they check.

## 0.12.257

- **On Windows, the window reads the console the way it reads a Unix terminal**, another step towards running cornercase natively there. It puts the console in raw VT mode, so keys, clicks, the wheel and pastes arrive as the same sequences; it follows resizes, leaves Ctrl+C to the program in the pane, detaches when the console window closes, and gives the console back as it found it, also after a panic. A token typed for `cornercase config secret` is not shown; in a terminal that cannot hide it, such as mintty, it asks you to pipe the token in instead. cornercase still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.256

- **The Windows port can now open File Explorer, an editor or the default app, play the notification sounds and keep the machine awake while agents work**, ready for when cornercase runs there. On Windows it still only says that it does not run there yet. Nothing changes on Linux and macOS.

## 0.12.254

- **On Windows, the cornercase server runs in the background**: it keeps running when the terminal that started it closes, stops with `kill-server`, and restarts in place. cornercase still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.250

- **On Windows, cornercase reads git's paths**, the next step towards running there: the changes panel, the merge check and the worktrees understand Git for Windows' forward slashes and names out of ASCII. cornercase still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.249

- **On Windows, cornercase's window and server can now talk to each other over a local socket** that only you can reach, another step towards running it there natively. cornercase still says it does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.244

- **The Windows port now knows where to keep cornercase's files**: settings in `%APPDATA%\cornercase`, the session and the log in `%LOCALAPPDATA%\cornercase`. cornercase still does not run on Windows yet. Nothing changes on Linux and macOS.

## 0.12.243

- **See what fills an agent's context.** Right-click a tab running an agent (or click its ` ⋯ `), or an agent's row in the agents section, and pick **view context**. For Claude Code a dialog shows how its window splits between the system prompt, the tools, MCP servers, memory files such as a long `AGENTS.md`, skills and the conversation, with each memory file and MCP server, the skill count and the biggest tools under it. cornercase asks a second `claude` that loads the same conversation in the same folder, account and model, so nothing is typed into your agent and no tokens are spent (your MCP servers are started a second time while it looks); ` refresh ` reads again. The other agents show their model and how full their context is.
- **`cornercase context`** prints the same numbers for scripts and other apps (`--json`, `--cached`), and `context` is a new request over the socket.

## 0.12.242

- **cornercase now builds on Windows**, the first step towards running it there natively. For now it only says that it does not run on Windows yet, with a link to follow the port, and exits with 1; `--help` and `--version` work. Nothing changes on Linux and macOS.

## 0.12.241

- **cornercase asks for a GitHub star once, right after your 5th prompt, in a dialog in the middle of the window.** It replaces the small card at the bottom right, which waited two weeks of use and went away by itself as soon as an agent worked or a toast showed, often before you could read it. The dialog stays until you answer: **star on GitHub** copies the repository's link, **no thanks** or `Esc` close it, and a click outside or `Enter` do nothing. Whatever you answer, it never asks again, and if you already answered the card with **star on GitHub** or **don't show again** it never asks at all. Turn it off in **Settings › UI › star prompt**, or with `"star_prompt": false` in `config.json`.

## 0.12.240

- **`‹` in a file you opened from the Flow panel goes back to the Flow panel**, scrolled where you left it. It used to show the files panel's tree, and the Flow panel had to be opened again. A file opened from the tree, a search or a path in a pane still goes back to the tree.

## 0.12.239

- **`cornercase flow run --issue` takes a prompt of your own.** `--prompt` or `--prompt-file` give the team your text in place of the one your prompt template makes from the issue, as editing the prompt in **start a flow** does, while the issue still names the branch and the workspace (`--worktree` and `--workspace-name` name others). It used to refuse `--prompt` with `--issue`. Apps that drive cornercase send `prompt` with `issue` in `flow-run` once `cornercase contract` lists `flow-issue-prompt`.

## 0.12.238

- **The Flow panel shows where a run stands, its team and what they sent each other.** Above the diagram: whether the run is running or reached its end, where it runs, its number and how many messages went through, a bar of its stages with `stage 2 of 3 · findings 1/3`, ` orchestrator ` to go to its pane and ` stop ` to close the whole team (it asks first). Then the team, one row per role with its status, agent, branch and pane: click one to go to it.
- **Every message, newest first.** Under the diagram, each message the team sent, with the step it moved the work along (`stage 1 → 2`, a loop, `outside the plan`), its number and age and its first lines, in the colour of the role it went to. Click one to read it whole and copy it.
- **The run's files show their size**, and ` open folder ` opens the run's folder in your file manager or editor (or copies its path when the window can open nothing).

## 0.12.237

- **`cornercase pull-request` reads a workspace's pull request as its dialog shows it.** It asks gh (or glab) at once, as opening the dialog does, even while cornercase waits after a failed read, and prints the pull request with every check: failed, pending, passed and skipped, each with its workflow (a GitLab job's stage) and the link to its job. `--json` gives the `pull_request` object of `status --json` plus `all_checks`, so a program that draws cornercase can show the same dialog and hand an agent the failed jobs' links. A read that fails exits with 1 and says why (`gh is not logged in: run gh auth login`); a workspace that is not on a branch, is on the default branch or has pull requests turned off says so.

## 0.12.236

- **Coming back to a window now repairs a garbled screen.** cornercase only sends the cells that changed, so when the terminal around it lost part of its screen, such as lines of a pane left as scattered letters or stale cells in the sidebar, they stayed that way until you resized the window. A window that regains focus is now drawn in full. The cause of the garbling is still being looked for, and terminals that don't report focus aren't helped.

## 0.12.235

- **Search the settings.** Settings now opens with a search field under the tabs: type and every tab is searched, by the start of each word (`def ag` finds **default agent**). Each tab shows how many results it holds, and `Enter` or a click goes to the row without changing it. A row that doesn't show yet, such as **closed workspaces**, is listed with what it needs.
- **`f ,` in the keys menu opens Settings**, next to the other searches, and a terminal can map one key to it: the docs show how for Ghostty.
- **`cornercase config search WORDS`** finds settings the same way, for scripts and other apps.
- Pasting into Settings now puts a single line in the search; several lines still open Share.

## 0.12.234

- **Keep one `cornercase` running for a program's commands.** `cornercase requests --follow -` reads one command per line of standard input as JSON (`{"args": ["focus", "--tab", "6"], "stdin": "…"}`), runs each in order through one connection and prints one JSON answer per line: its exit status, what it printed (`json` with `--json`, else `text`) and its error. A window that draws cornercase on another machine through `--remote` then pays one round trip per action instead of an `ssh` connection. Streams and `update`, `restart`, `kill-server` and `logs` are refused on their line, since they need a process of their own.

## 0.12.233

- **Commands through `--remote` that first ask the server what it supports open one `ssh` connection instead of two.** That is the commands with `--view`, which a program that draws cornercase sends to switch tabs, projects or agents, and options such as `focus --reveal`, `close --unlock`, `start --issue`, `--profile`, `--account` and `events --notices`. They asked on a connection of their own before sending the command on another, so switching tabs took about twice as long as scrolling. A command that sends a request of its own first, such as `focus --worktree BRANCH`, still opens two. On your own machine they save a connection too.

## 0.12.232

- **Machines are out again for now.** Settings › Machines, `cornercase machines` and the `machines` request, added in 0.12.228 to 0.12.231, are taken out until running work on another machine is ready, so they come back as one feature that does something. A `machines` list already in `config.json` is ignored, and the next change to the settings leaves it out of the file. Narrow windows cut off the last of Settings' tabs again, as before 0.12.231.

## 0.12.231

- **List the machines you work on in Settings › Machines.** It lists this computer and the machines you add with **+ add machine**: a name, an icon, an ssh destination (`user@host` or a host from `~/.ssh/config`) and a folder for clones. Each row says whether the machine is **linked** (with its version), **unreachable** (for how long, and why on the line at the bottom) or **older**, and an older one has **update…**, which installs your version there without restarting anything.
- A row of tabs that doesn't fit a narrow window, such as Settings' with its new **Machines** tab, now draws its tabs closer together instead of cutting off the last ones.

## 0.12.230

- **Machines from scripts.** `cornercase machines` (`--json`) lists the machines you work on with their state: **linked** (with its version), **unreachable** (for how long, and why) or **older**. `machines add`, `edit`, `remove`, `update` and `retry` change them; `update` installs your version on an older machine without restarting anything. It is the request `machines`, `cornercase contract` lists the feature `machines`, and `status --app` carries `machines`.

## 0.12.229

- **cornercase keeps a link to each machine in `config.json`'s `machines`.** It goes through your own `ssh` and keys, and starts the machine's server with `cornercase start-server` when none is running. It never stops that server: not when the link drops, when this computer sleeps, or when you remove the machine. Links come back by themselves, all at once when this computer wakes up or its network address changes, and nothing on the machine can act on this computer through them. For now the list is edited by hand; the next versions add the ways to see and manage it.

## 0.12.228

- `config.json` keeps a list of the machines you work on, under `machines`: a name, an icon, an ssh destination (`user@host` or a host from `~/.ssh/config`) and a folder for clones. Nothing uses it yet; the links to them and the ways to manage them come in the next versions.

## 0.12.227

- **Mistral's Vibe CLI is a known agent.** Start an issue with `vibe` or launch it in a tab: cornercase recognises it (its launcher becomes `vibe-rs`), leaves its "Trust this folder?" question to you, and shows whether it is working, waiting, finished or failed from its own OSC 7501 reports. Its modes (`ask`, `smart approve`, `auto-approve`) and `--add-dir` work, a prompt typed while it works waits, and flow roles run it unattended with `--agent auto-approve`. It has no `--model` flag, so a role that names a model says so instead of starting it with one.
- **Vibe CLI shows its model and context use, resumes, and counts in Stats.** Its tab shows `mistral-medium-latest · 23%` (or the configured alias) from its own session store under `$VIBE_HOME` or `~/.vibe`, and `compacted` after `/compact` until the next reply; the second line also says how many subagents it still runs. `cornercase read --last-message` and search read its journal, a restart resumes it with `vibe --resume <id>` (session logging must stay on), and Stats count its prompts, turns and token use (no cache-write split). The reader is pinned to Vibe 3.0.3, with fixtures from a successful turn and a live `/compact` captured through the real TUI, store and OSC path.

## 0.12.226

- **Killing `cornercase --remote devbox restart --when-idle` now calls the restart off on `devbox`.** Run without a terminal, as a script, an agent or another interface runs it, ending or killing the command here used to leave the restart pending there, and `devbox` still restarted once its agents were idle, stopping every program in its panes. Now the command there stops waiting within a second, as `Ctrl+C` does on your own machine, and its `ssh` ends too. The same goes for `update --when-idle`. Both machines need this version or a newer one.

## 0.12.225

- **List every worktree on disk from a script.** `cornercase worktrees list` prints the Worktrees dialog's rows in its order: each worktree's project and branch, folder, when it last changed, its size and the part in build folders, and what removing it would lose or stop (uncommitted files, unpushed commits, a lock, programs running there), with `merged` or `no commits`. `--json` adds each one's `safe` and the facts behind it, `--project ID` lists one project's, and `--no-sizes` answers without measuring. It removes nothing. It is the request `worktrees`, which `cornercase contract` lists.

## 0.12.224

- **Long lines wrap in the files viewer and the changes panel.** A line wider than the panel goes on in the rows under it instead of ending in `…`, so you can read it whole without dragging the border or going full screen, and the diff shows how a line changed even when the change is near its end. The extra rows leave the numbers blank and keep the line's colours, its change bar, the find matches and your selection. A click on any of them selects the line, and a selection can start or end on any row. A line that would take more than 100 rows, such as a minified bundle, still ends in `…`; **copy** and **open** give you the rest.

## 0.12.223

- **See what every pane runs, and stop a runaway program.** **More ▴ › processes** (or `k` in the keys menu) opens a Processes dialog with one row per pane of every open project: where it is, what runs in it, and the CPU and memory of everything under its shell. The totals sit at the top and cornercase's own use is the last row. Click a row to see its processes, each with its own figures, and sort by CPU, memory or name, or type to filter. ` go ` shows the pane and ` close ` closes it (or its agent, as **close agent** does). ` stop ` on a process asks first, then sends SIGTERM to it and everything it started, and SIGKILL to what still runs 3 seconds later; a pane's shell is never offered. It measures only while it is open, every 2 seconds, and holds the order of the rows while the pointer is over them.
- Scripts: `cornercase processes` (`--pane`, `--workspace`, `--worktree`, `--interval`, `--json`) prints the same list, and `cornercase processes stop PID` stops a program of a pane and what it started. They are the requests `processes` and `stop-process`, and `cornercase contract` lists both.

## 0.12.222

- **See how much disk each worktree takes, and free its build folders without removing it.** The Worktrees dialog shows each worktree's size and how much of it is build and dependency folders, such as `2.4 GB · 2.1 GB builds`; **largest first** sorts by it, and the bottom line sums every worktree and what freeing the builds of the ones idle for a week would recover. **free builds** on a row, or for the ticked rows, deletes only the folders git ignores among `node_modules`, `target`, `.next`, `.turbo`, `dist`, `build`, `.venv` and `__pycache__`: the worktree, its branch and its uncommitted changes stay. The confirmation says how much it frees and warns when a program still runs there. A project changes the list in **project settings → build folders**, and its setup can rebuild them the next time.
- Scripts: `cornercase worktrees size` and `cornercase worktrees free-builds` (`--check` first; `--force` while programs run there), the requests `worktree-size` and `free-builds`, and `cornercase config project --builds`. `cornercase contract` lists the feature `build-folders`.

## 0.12.221

- **Drive another machine's cornercase while it runs a newer version.** `--remote` commands no longer need the same version on both machines: when the other machine runs a newer cornercase than this one, `cornercase --remote devbox status`, `events` and the rest keep working, so an app on your laptop doesn't stop each time only `devbox` updates. When the other machine is the older one, commands still refuse, since its server could ignore what a newer command asks for, and say how to update it from here. The window, `cornercase remote devbox`, still needs the same version on both.
- **Update, restart and stop another machine's cornercase from here.** `cornercase --remote devbox update`, `restart`, `kill-server` and `logs` now run on `devbox` through your `ssh` instead of refusing `--remote`: same flags, the same questions when you are at a terminal (`--yes` skips them), and the exit status they have there. `cornercase --remote devbox logs --follow` follows that machine's log. The plugin commands that install or change plugins still act only on the machine they run on.
- `cornercase logs --follow` now ends soon after the program reading it exits, as the other commands that follow a stream already do, instead of waiting for the server's next log line.

## 0.12.220

- **Shared files are now a setting, off by default.** The `⇄n` badge on workspace rows and the `⇄` mark in the changes panel only show once you turn on **Settings → Worktrees → shared files** (`shared_files` in `config.json`, or `cornercase config set shared_files true`). While it is off, cornercase runs no background git scan for them. The **merge check** in the row's ` ⋯ ` menu still works either way, and checks the workspace against its base branch.

## 0.12.219

- **Plan limits load for Claude Code accounts with a busy week.** When cornercase asked Claude Code for your limits, Claude Code also worked out what drives your usage by reading every conversation of the last seven days, which cornercase never showed. With a lot of history that took longer than the ten seconds the Limits tab waits, so the account's section said `usage unavailable: claude did not answer in time`. cornercase now asks only for the limits, and each account answers in a second or two. This needs Claude Code 2.1.261 or later; older versions still read the conversations.

## 0.12.218

- **See when two workspaces change the same files.** When two workspaces of a project change the same files since their branches parted, committed or not, both rows show `⇄` and how many files they share, such as `⇄2`, and those files carry a `⇄` in the changes panel. Click the badge, or pick **merge check** in the row's ` ⋯ ` menu, to see which files each pair shares. It also merges the work in a scratch copy with `git merge-tree`: you see whether the workspace merges cleanly into its base branch and with each workspace it shares files with, and which files would conflict and how. No checkout, index or branch is touched. It needs git 2.38 or later.
- Scripts: `status --json` gives each workspace `shared`, the files it shares with each other workspace. `cornercase changes shared` prints them, and `cornercase changes merge-check` runs the check (`--with ID` for one workspace, `--base BRANCH` for another base; `--json` for the answer of the new `changes-merge-check` request). `cornercase contract` lists the feature `shared-files`.

## 0.12.217

- **Give an agent on another machine a file from yours.** `cornercase --remote devbox paste-file --pane 12 shot.png` copies the file to `devbox`, keeps it in cornercase's state folder there and pastes its path into pane 12, so the agent in it can open it: no more `scp` and typing the path. Without a file it reads standard input (`pngpaste - | cornercase --remote devbox paste-file --pane 12`), and a nameless image gets its extension. Files up to 32 MB; it prints the path (`--json`: `pane`, `path`, `bytes`). The file is removed when its pane closes, and files an earlier server left after 7 days.
- Apps that draw cornercase's terminals can turn a dropped file or a pasted image into an agent's input on the server: the request is `paste-file`, with the file in base64, and `cornercase contract` lists it.

## 0.12.216

- **Type into cornercase through one process.** `cornercase input --pane 12 --follow -` keeps running and sends each event as soon as its line arrives on standard input, until standard input ends; lines that arrive while the previous one is on its way go together. A line can name its own pane, `{"pane": 14, "key": {"code": "enter"}}`, so one process types into every pane a program shows. Apps that draw cornercase's terminals themselves no longer start a process for each batch of keys, and with `--remote` their typing goes through one `ssh` connection instead of one per batch.
- With `--json` it prints one line per request: the answer, with `events`, how many of your lines it answers, or an `error`. A line that is wrong or refused doesn't stop the next ones, and the command then exits with 3.

## 0.12.215

- **Other apps can browse, read and search a workspace's files, on this machine or another.** `cornercase files list`, `files read` and `files search` give what the files panel shows: each folder's entries with their kind, size, modification time, whether they are hidden and their git mark; a file's text, an image's bytes with its format and size, or that it is binary, too large or gone; and the panel's search by file name or by text. They follow the panel's rules: what git ignores is left out, at most 10,000 entries per folder, text up to 8 MB and images up to 32 MB, and only regular files are read. `--follow` prints a folder or a file again each time it changes. A path is relative to the workspace, and an absolute one, or one starting with `~/`, reaches any folder on the server's machine, so with `--remote devbox` a UI on your laptop can show the tree, the viewer and a folder picker of the other machine without reading its disk itself.
- `cornercase open '~/src/shop'` opens a folder in the home folder even when a program passes the `~` without a shell, and with `--remote` in that machine's home.
- `status --json` names the server's home folder (`home`), and `cornercase --remote devbox status` shows paths there as `~/…`.
- Scripts: `cornercase contract` lists the feature `files` and the stream `files`.

## 0.12.214

- **Drive another machine's cornercase from here.** `cornercase --remote devbox status --json`, `cornercase --remote devbox events --json` and every other command for scripts and agents now reach the server on `devbox` through your own `ssh`, the way `cornercase remote devbox` attaches the window. cornercase is found there even when it is not on the `PATH` of a command run through `ssh` (`--remote-command` says how to run it otherwise), arguments and standard input arrive as they are whatever the login shell there, both machines must run the same version, and a command that follows a stream ends there as soon as it ends here. Set `CORNERCASE_REMOTE=devbox` to send every command there without the flag. It never asks for a password or a passphrase: use a key in your SSH agent. As on your own machine, only `start-server` starts a server there; the other commands say `no cornercase server is running on devbox`. `update`, `restart`, `kill-server`, `logs` and the commands that install or change plugins refuse `--remote`, and `cornercase --remote devbox` alone opens the window there.
- Commands that first check what the server supports (`events --host`, `start --issue`, `focus --reveal` and others) now say `no cornercase server is running` when none runs, instead of asking you to update cornercase.

## 0.12.213

- **Commands that follow a stream stop once nothing reads them.** `cornercase events`, `status --follow`, `status --app --follow`, `changes list --follow`, `flow runs --follow`, `flow messages --follow`, `surface` and `view` now end, with status 0, soon after the program reading their output exits or closes it, for example when an `ssh` running one on another machine is killed or loses its connection. Before, they kept running until they next had something to print, which on a quiet server could take hours, so an app that drives cornercase over `ssh` left one more behind each time it reconnected.

## 0.12.212

- **Other UIs can show a plugin's popup and type into it.** `cornercase surface --popup` streams the popup open in the window as cells, in the same lines as a tab's terminals (one pane, at the popup's own size, with the plugin and action it belongs to), and ends when the popup closes. `cornercase input --popup` types keys, text, pastes and mouse events into its program. A browser view or another client built on the socket can now draw the popup instead of a blank. Nothing changes in the window.
- `input --popup --pane ID` names the popup by the id its surface lines give it, so keys meant for a popup that has closed never reach the next one.
- Like a pane, a popup can be read and typed into by any program that talks to cornercase, agents in your panes included: don't use one for a secret or a confirmation only you should see or give.
- Scripts: `surface` and `input` take `popup`, and `cornercase contract` lists the feature `popup-terminal`.
## 0.12.211

- **Act only on the version of a file you saw, from the command line.** `cornercase changes viewed`, `stage`, `unstage` and `discard` take `--digest`, with the file's `digest` from `changes list --json` or `changes file --json`. The command then acts only if the file is still that version: if an agent changed it since, `stage`, `unstage` and `discard` leave it alone and say so, and `viewed` does not mark the newer version. Apps that draw their own changes panel through these commands can now discard, stage or mark exactly what you reviewed. Without `--digest` they act on the file as it is now, as before.

## 0.12.210

- **Scripts and other apps can tell a partial answer from a failure.** `cornercase usage`, `cornercase issue list` and `cornercase read --last-message` with several panes now exit with 3, not 1, when they printed their whole answer but an agent, a tracker or a pane in it failed. Each one still says why (its `error` with `--json`; `issue list` also names failed trackers on standard error), so with `--json` the output is a complete answer whenever the status is 0 or 3. `cornercase --help` lists the statuses.
- `cornercase read --last-message` with several panes now says `no cornercase server is running` and exits 1 when there is no server, as other commands do, instead of printing that error under each pane.

## 0.12.209

- **See what each plugin's service is doing from the command line.** `cornercase plugin status` prints the plugins as Settings › Plugins shows them: on, off or cannot run, the note, and whether each service is running, waiting to start again or still starting. `--json` prints that for another app, with hidden characters escaped as in `plugin list --json`, including why `plugins.json` cannot be read. `plugin list` still reads the files and works with no server.

## 0.12.208

- **Preview a shared flow before importing it.** `cornercase flow import SOURCE --check` shows its roles, variables and arguments that run unattended, and agents missing on this machine, then exits without asking or saving, even without a terminal or when reading standard input. `--json` gives the preview as data for another app to show before importing with `--yes`. The same destination, name and replacement options apply, and a bad flow or a name conflict still fails.

## 0.12.207

- **Show a search match from a script.** `cornercase focus --pane ID --reveal TEXT` goes to the pane, scrolls it to the text and selects it, as `Enter` on a result of the search in sessions does. Pass `--line N` from `cornercase search --json` for a match on the pane's screen; leave it out for an agent's prompt or reply. `--json` prints `revealed`, which is `false` when the pane no longer holds the text (the pane is still shown and nothing stays selected). Other UIs find the `reveal` field of the `focus` request through the `focus-reveal` contract feature.
- `cornercase focus --json` prints its answer, so `focus --view --json` now gives the view's new tab and its `projection`, as the help already said.

## 0.12.206

- **Preview a plugin without installing it.** `cornercase plugin install SOURCE --preview` fetches the plugin and prints what installing it would do (where it comes from, its commit, what it asks for, how it is built or downloaded, and every command it runs), then exits without asking or installing anything, even with no terminal. `plugin update --preview` does the same for updates, or says a plugin is up to date. With `--json` (and an ID for `update`) the preview is data, so another app can show it in its own dialog.
- **Install exactly the commit you reviewed.** `--commit SHA` installs, or updates to, the commit the preview showed, and refuses if the plugin has changed since, so nothing you have not seen gets installed. Unlike `SOURCE@SHA`, which pins the plugin to that commit, later updates keep following its branch or tag.

## 0.12.205

- **`cornercase flow save` saves a flow from JSON.** It takes a flow as `cornercase flow list --json` gives it (each entry's `flow`), from a file or from standard input with `-`, checks it as Settings › Flows does and saves it into your flows, or the project's with `--to project`. `--check` lists its problems without saving, `--path` names the file of the flow you are editing so a new name renames it and `--to` moves it, and `--json` prints what was saved. Apps with an editor of their own can now create and edit flows from the command line instead of writing the TOML file themselves.

## 0.12.204

- **See and stop a workspace's dev servers.** A workspace's menu (` ⋯ ` or right-click) has **ports**: every port its programs listen on, with the address, the program, its pid and the tab it runs in (or the agent that started it), refreshed every two seconds. Each row can **copy** the address, **open** it in your browser, **go** to its tab and **stop** it; tick several to stop them together, or stop them all. Stopping always asks first, warns when it's an agent's or a program no tab started, sends `SIGTERM`, then `SIGKILL` after three seconds, and only to the program holding the port, never the shell or agent that started it.
- **open** works in a window on the server's own computer. In a remote window, your phone's browser or over `ssh`, the address is copied instead, since `localhost` there is the other machine.
- **`cornercase ports stop PORT`** stops a workspace's program on that port the same way, for scripts and agents, and says whether it stopped, had to be killed or is still running.
- `cornercase ports` now shows each program with its arguments cut to 40 characters, so a long command line no longer floods the list; `--json` still has them whole.

## 0.12.203

- **A large diff no longer keeps the server busy after you close Changes.** Files, the changes panel and Markdown code blocks now share one highlighter. While Changes is closed, the button's count is read without colouring every hunk, and a refresh does not start another copy of itself while the previous one is still working. A git command or a highlight that runs too long is stopped, and that text stays plain until it changes.

## 0.12.202

- `cornercase changes gap --help` now says that `--hunk N` counts from 0, as the hunks of `changes file` do: `--hunk 1` is the unchanged lines between the first and the second hunk, and the first hunk has no gap. Asking for a hunk with no gap says so too.

## 0.12.201

- **`cornercase config import --preview` shows a shared setup without applying it.** It prints what would change, section by section, and exits 0, without asking and without writing `config.json`. `--json` prints the same preview a program can draw, so a settings window can show the changes and the notes, then import the chosen sections with `--only` and `--yes`. A file that is not a setup, or one that does not fit this machine, still exits with 1 and changes nothing.

## 0.12.200

- **Undo queue removals from the command line.** `cornercase queue remove ID` now prints an undo number, and `queue clear-started` removes every started entry at once with the same undo. `queue restore NUMBER` puts that removal back with its captured prompt, agent, mode, destination, accounts and state. The last 16 command removals stay available until the server stops, independently of the window's undo notice. Both removal commands support `--json` with the removed entries and undo number; clearing nothing prints no number. External UIs can discover these actions through the `queue-undo` contract feature.

## 0.12.199

- **`cornercase ports` lists the ports a workspace listens on.** Each TCP port held by a program its tabs started, or, in a workspace with a worktree of its own, by any of your programs working in that worktree, with the URL to open (`http://localhost:5173`), the program and its pid, and the pane that started it when a tab did. A port opened by an agent, or by something it started, says which agent. From a tab it lists that tab's workspace; `--worktree BRANCH` picks another and `--all` lists every port your programs listen on. `--json` gives the same for scripts and agents, so an agent that just started a dev server can find its address. Ports published by Docker belong to Docker, not to a workspace.

## 0.12.198

- Leaving the Files search idle no longer scans the whole workspace every ten seconds. Its file list refreshes when you change the query, return to the search bar, or the tree sees files added, removed or renamed. New scans cancel the previous one and use at most eight threads, keeping large workspaces quieter.

## 0.12.197

- Internal change with nothing new to see: the code that works out which tab started a process, used by the Worktrees dialog to name processes running in a worktree, is now shared so upcoming views can use it too.

## 0.12.196

- A pane that floods output now slows its program instead of building an unbounded backlog in memory. Keys, clicks and script requests keep being handled, and interrupting the program no longer leaves the server busy parsing old output for minutes.

## 0.12.195

- **A tidier footer: the tools, then More.** Under the lists, **Issues**, **Changes**, **Files** and **TODO** now sit in two columns, and Settings, Usage, Remote, the update and Quit moved into one button, **More ▴**, at the bottom next to **Help**. Click it for **settings**, **usage**, **remote…** (once browser access or a chat bot is set up), **update to x.y.z** when there is one, and **quit**. More turns cyan when an update is waiting and shows a green dot while a browser is attached or you're away on a chat app.
- **Worktrees has a button of its own.** The dialog that lists every worktree on disk, with when it last changed and what makes it safe to remove, now opens from **Worktrees** at the bottom of the sidebar (above More when the lists are side by side), instead of from Settings › Worktrees › worktrees on disk. A project's menu still opens it for that project alone.
- In the icon bar, Worktrees gets a slot after TODO, and Settings, Usage, Remote, the update and Quit are now behind a gear at the bottom that opens the same menu, with Help just above it.
- TODO's dot now follows its label: ` TODO ● `.

## 0.12.194

- **The name field has a cursor.** In **New workspace**, **New group** and **Rename**, the arrows, `Home` and `End` now move the cursor, `Ctrl+←` `Ctrl+→` or `Option+←` `Option+→` move by word, and a click puts the cursor where you click, so you can fix a letter in the middle without deleting the rest. `Shift` and the mouse select, and a right-click copies or cuts, as in the other text fields.
- **`Cmd+←` and `Cmd+→` reach the start and end of a text field** in Ghostty on a Mac. It sends them as `Ctrl+A` and `Ctrl+E`, which every text field with a cursor now takes, like `Home` and `End`. Outside the fields, `Ctrl+A` and `Ctrl+E` still go to the program in the pane.

## 0.12.193

- **A rejected tracker token says which one it was.** When GitLab, Shortcut, Linear, Jira, Plane or Asana rejects a token, the message now says whether it was the token saved in Settings (paste a new one there or with `cornercase config secret`) or one from a variable such as `LINEAR_API_KEY` in the server's environment, which wins over a saved one until you unset it and restart the server. This shows in the Issues dialog and in `cornercase issue sources`, `issue list`, `issue read`, `issue people` and `start --issue`.
- Trying to save or remove a token while its variable is set now says the server read it when it started and to restart the server once it is unset. `cornercase issue sources` prints `saved` for a saved token, and `from LINEAR_API_KEY, over the saved one` when a variable hides a saved token (`shadowed` in `--json`).
- The Issues dialog no longer shows an old list as if it were current: a list that fails to refresh says *showing the list from before*, and a rejected token clears the list and shows the whole message in its place.

## 0.12.192

- **A Discord forum for your workspaces.** Turn on **forum mode** in Settings › Remote, with the Discord rows, and each workspace gets its own post in a private forum channel of a Discord server you own, titled `project › workspace`, so parallel work no longer shares one direct message. A dialog walks you through the setup and ticks each step as Discord confirms it: Guild Install and the Message Content intent in the Developer Portal, the app added to a server you own (a QR code and a link with the permissions already in it), and the forum channel, which cornercase makes for you. The direct message works as before, and commands stay there. Without the Message Content intent the direct message still works; only replies in posts wait for it.
- Each post carries a tag, `working`, `needs you` or `done`, that follows its agents, so the forum list shows at a glance which task needs you. Notices and buttons go to the workspace's post; write in a post and it reaches that workspace's agent (or asks which one, if there are several). `/new` makes the post of the new workspace, and the direct message links to it.
- **Posts tidy themselves away.** Closing a workspace archives and locks its post, or deletes it if you set **closed workspaces** to `delete`. Closing a workspace's agents archives its post, and reopening them brings it back. Deleting a post by hand is fine: the next notice opens a new one.
- Scripts: `status --app` gains `forum` in Discord's row (`on`, `ready`, `guild`, `channel`, `pending`), and each workspace in `status --json` and `watch` gains `post` (`url`, `archived`) while it has one. New `config.json` keys: `discord_forum` and `discord_forum_close`. Turned on with `cornercase config`, the forum is set up without the window once the app is in one server; with several servers, picking one stays in the window, and `pending` says what is left meanwhile.

## 0.12.191

- The Limits tab of the Usage dialog and `cornercase usage` no longer fail with `usage unavailable: Invalid request: invalid type: map, expected unit` for Codex CLI 0.153 and older: they show those versions' plan limits too.

## 0.12.190

- Scripts: with `--view`, commands that first check what the server can do no longer fail saying the server is too old: `surface --patches`, `view-set --hidden` and `--visible`, `start` with `--issue`, `--workspace-name`, `--profile` or `--account`, and `new-tab` with `--profile` or `--account`.

## 0.12.189

- **Move by word in text fields.** `Ctrl+←` and `Ctrl+→`, and on a Mac `Option+←` and `Option+→`, move the cursor to the previous or next word in every text field with a cursor: TODO items, the schedule form, the prompt when starting a flow, a flow's prompts and notes and its import page in Settings › Flows, a project's setup and teardown, the paste field in Settings › Share and the tour's first prompt. A line break counts as a stop. `Ctrl+←` and `Ctrl+→` switch desktops on a Mac by default; turn off **Move left a space** and **Move right a space** in System Settings › Keyboard › Keyboard Shortcuts › Mission Control, or use Option.
- **Select text in text fields.** Drag across a field's text, double-click a word, or hold `Shift` with the arrows, `Home` or `End` (with `Ctrl` or `Option` too, a word at a time). Typing, `Backspace` or `Delete` replace or remove the selection, and a plain arrow, `Home` or `End` drops it. Right-click a field to **copy** or **cut** the selection, or **select all**; paste with your terminal's paste, as before.
- Text fields now run on ratatui-textarea; typing, pasting, clicks, wrapping and scrolling work as before.

## 0.12.188

- In the icon bar, **Help** now sits right under **Usage**, above Settings and Quit.

## 0.12.187

- **Plugins get a button and a popup.** A plugin can now put a button of its own in the window: in a row at the foot of the projects column (shown only when a plugin has one, with ` ⋯ ` for those that don't fit), in the icon bar after Flow, and in the projects menu in compact mode. With one action the button runs it; with several it opens a menu of them. An action can also open a **popup**: a terminal in a dialog over the window running the plugin's program, as large as the plugin asks (or 80 % of the window), that every key goes to, `Esc` included, and that closes when the program ends or with its `×`. Scripts can list the buttons, run a button's action with `cornercase plugin run <plugin> <action>`, see an open popup in `status --app` and close it with `cornercase plugin popup-close`. See the plugins guide for the manifest's `[button]`, `contexts = ["button"]` and `placement = "popup"`.

## 0.12.186

- **Flows: the orchestrator keeps an eye on its team's context.** Its brief now has it check each role's context before sending it a large piece of work, and compact a role that has used more than about 70 % of its window first, with that agent's compact command and what the role must keep. Each role's command is in the team list. When its own context passes about 80 %, it tells you, since it can't compact itself.
- `cornercase send --enter '/compact …'` to Claude Code or Codex no longer fails with `not confirmed` while the compaction runs: it returns once the agent records the compaction.
- After an agent compacts its conversation, the line under its tab reads `compacted` where the percentage goes (`Opus 5.5 · compacted` for Claude Code), until its next reply. opencode no longer shows the summary's old figure after `/compact`.
- Scripts: each pane in `status --json`, `watch` and `view` has `compacted: true` while its context is empty because its conversation was just compacted; `status --panes` gains `compacted` as its last column, and the text form reads `Opus 5.5 · compacted`.

## 0.12.185

- **Select part of a line in the files viewer and the changes panel.** Press on the text and drag to select characters, from where you pressed to the pointer and across lines, as in a pane; **copy** then copies exactly them, as they are in the file: a tab stays a tab, and a line cut at the panel's edge gives its hidden end too. A click on the text still selects its line, and a press or drag on the line numbers still selects whole lines; **ask agent** types the lines the selection covers, such as `src/main.rs:12-14`. In the changes panel a selection stays in one file, over its added, removed and unchanged lines.

## 0.12.184

- **File type icons.** The files tree, the changes panel's file rows and the files search results show an icon for each file's type, and folders an open or closed folder, in the colour of the type (the name keeps its git colour). They show in Ghostty, kitty and WezTerm (also inside tmux) and in the browser window, which already have the font that draws them, and in any window where the icon bar is on. Settings → UI → **icons**: `auto` (the default) decides for each window, `on` draws them in every window (other terminals need a Nerd Font), `off` never.
- The compact bar's and the panels' search and full-screen buttons now follow that setting instead of the icon bar's; with `auto`, turning the icon bar on still turns them on everywhere.
- Scripts: `cornercase config set icons auto|on|off`.

## 0.12.183

- **Stacked pull requests.** When a workspace's pull request is part of a stack on GitHub, its row shows its layer after the number, `#483• 2/3`, counted from the bottom, in red when a pull request below failed its checks and in orange when one has merge conflicts, since either keeps this one from merging. Click it (or the number) to see the whole stack, top first, with each layer's checks and the workspace that holds it (click a layer to go there), what keeps the merge waiting, and, when a layer below was merged and your branch is behind, that it needs a pull before you push again. It costs one more `gh` call per stack; a pull request outside a stack is checked every 5 minutes, and GitHub Enterprise Server, which has no stacks yet, only once.
- Scripts: `pull_request` in `status --json`, `watch` and `view` gains `stack` (`null` outside one): its number, base, this layer's `position` and `size`, and every layer from the bottom with its state, checks, conflicts and review. The text form adds `layer 2 of 3 of stack #484 on main`.

## 0.12.182

- **Pick the flow the start dialog opens on.** In Settings › Flows, **`set default`** makes the selected flow your default: it is tagged `default`, and the start dialog (an issue's **`start a flow`**, or **start a flow…**) opens with it selected, so going fast starts the flow you chose and not Full issue. A default that was deleted, hidden or has problems never blocks a start: the dialog falls back to Full issue, or to the first flow that can start, as before. Renaming the default flow keeps it the default.
- **Put your flows in your order.** Drag a flow up or down in Settings › Flows (`Esc` cancels), and a click on the selected flow still opens it. The start dialog and `cornercase flow list` follow your order; flows you have not placed, such as a new built-in flow or an import, come after, by name.
- Scripts: `cornercase flow default NAME` (or `--clear`) and `cornercase flow order NAME…` (or `--clear`), the `flow-default` and `flow-order` requests. `flow list` follows your order and marks the default flow with `default: true`. Neither setting goes into the setup you share with a colleague.

## 0.12.181

- Scripts and plugins: each pane in `status --json`, `watch` and `view` now has `pid`, the process id of its shell, and `memory`, the memory its shell and the programs under it use, in bytes, while **Settings → UI → memory** is on. `status --panes` gains the two as its last columns.

## 0.12.180

- **Flows: the orchestrator hears when a role finishes.** When a role finishes work the orchestrator sent it and the orchestrator wasn't waiting for it (it had ended its turn, or you wrote to it while it waited), cornercase tells the orchestrator once its turn is over, with the role's pane and how to read its answer. A follow-up you ask for after the plan no longer sits finished until you ask. It waits while you're typing to the orchestrator, sends one message for roles that finish together, and stays out of turns you start yourself in a role's tab. If the orchestrator's tab is gone or can't take the message, you get the role's notification instead.
- The orchestrator's brief keeps its rules after the plan, waits up to 9 minutes at a time with one wait for all the roles it waits on, and waits again after you write to it.
- Scripts: each role in `flow runs --json` has `awaited` (`working` or `finished`) while it holds work the orchestrator sent it.

## 0.12.179

- **`+ Tab` and `+ New` in the middle of an empty window work.** A workspace without tabs now opens a shell from the **`+ Tab`** in the middle of its pane, which lights up under the pointer like the other buttons; with closed agents it sits below ` ▶ reopen agents `. In a project whose last workspace you closed, it starts the default workspace first. With no project open, the **`+ New`** under the logo opens the same menu as the one under the projects: **open project** or **new group**.
- The ` ▶ reopen agents ` button of an empty pane takes the click on all of it at every window width (one column was missed on some), and the agents it reopens start at the pane's size.

## 0.12.178

- **Close agent only closes agents.** The agents section's ` × ` and **close agent** close the agent's tab and the tabs of the agents it started in that workspace, and never remove anything from disk. An agent in a worktree of its own leaves the workspace, its worktree and its branch as they were (the workspace's ` × ` and the Worktrees dialog remove them). Closing a member of a flow run closes its whole team and ends the run; the run's worktrees and folder stay. The confirmation no longer checks git or offers to delete the branch.
- Scripts: `cornercase close --agent` does the same, refuses `--force` and `--unlock`, and `--delete-branch` is gone. Its answer keeps its shape (`removes` is always null, `branches` empty). The new contract feature `close-agent-tabs` tells a client that the server's `close-agent` never removes anything, and `close --agent` checks it, so restart the server after updating.

## 0.12.177

- **Share your setup with a colleague.** In Settings, **share** › **copy my setup** copies your settings as a text to send in a chat: how your agents start, the prompt, issue branches and trackers, worktrees, the UI, and each repository's setup and teardown, matched by its git remote wherever your colleague cloned it. Tokens, bots, paired phones, accounts and personal settings stay out. Your colleague pastes it in Settings, clicks **preview** to see each setting that would change (what will run on its own in red), unticks what they don't want and clicks **import**; a text with a value the settings refuse imports nothing. From a terminal, `cornercase config export` and `cornercase config import FILE` do the same, and scripts have the `config-export` and `config-import` requests.

## 0.12.176

- **A guided tour for your first steps.** The first time you run cornercase, a card at the bottom right shows you around: projects, workspaces, tabs and panes, then your first prompt to an agent (an idea you can edit, and a button that starts the agent with it), the status icons, and the settings worth a look. It points at the part of the window it talks about, and opens it when it is a panel, a dialog or a page of Settings (closing it again when you move on, unless you had it open), and a step that asks you to do something moves on as soon as you do it. Skip any step, or end the tour; it never takes the keys from your shell. If you already use cornercase, it does not pop up: a toast says it is in Help.
- **Help, beside Quit.** The new ` Help ` button (in the icon bar too, and `h` in the keys menu) opens the tour again, a catalogue of short tours (issues to agents, reviewing changes, files, flows, TODO, the queue, search, your phone, Telegram and Discord, accounts, keys, scripts and plugins), and copies the link to the docs or to report a bug.
- Settings › UI has **guided tour** (whether it shows by itself on a new install), **start the tour** and **reset tour progress**. `cornercase tour` opens it from a shell; `tour list --json` gives every step as data for other apps, and the app feed (`status --app`) carries where you are.

## 0.12.175

- **GitLab merge requests on workspace rows.** When a workspace's branch has a merge request on GitLab (gitlab.com or your own instance), its row shows it the way it shows a GitHub pull request: the number coloured by its pipeline (`✓` passed, `•` running, `✗` failed), an orange `!` when it has merge conflicts, purple once merged. Click it to see the pipeline's jobs, failed ones first, copy its link, or hand the failed jobs and the conflict to the agent. It is read with `glab`, GitLab's CLI, which must be installed and logged in (`glab auth login`); **Settings → Worktrees → pull requests** says why when it can't be read. A flow whose end is a pull request now also lights up from a merge request, and its brief says to open a merge request with `glab mr create` on GitLab.
- Scripts: `pull_request` in `status --json`, `watch` and `view` gains `provider` (`github` or `gitlab`); for GitLab, `number` is the merge request's number in its project (`!486`).
- Stats' merged merge requests now read glab's errors correctly when glab styles them (an old glab is told to update, a missing login is explained).

## 0.12.174

- **Close a workspace's agents and reopen them later.** Right-click a workspace, or use its ` ⋯ `, and pick **close agents**: every tab running an agent closes, your shells stay, and a cyan **`▶`** on the workspace row brings them back, each in its own conversation, with the mode and account it had. It asks first only when it matters: an agent still working, one that can't resume its conversation (opencode starts a new one), or other programs in those tabs. Closed agents stay closed through `kill-server` and a reboot. A flow's team closes with its orchestrator and comes back whole, the orchestrator last with its team's new pane ids. The row's menu also has **reopen agents** and **forget closed agents**, and the keys menu has `w a` and `w o`. Removing or closing the workspace forgets its closed agents, and says so first.
- Scripts and other apps: `cornercase agents close`, `agents reopen` and `agents forget` (the `agents-close`, `agents-reopen` and `agents-forget` requests); `closed_agents` on each workspace of `status --json`, `watch` and `view`; a closed run in `flow runs` with `state: "closed"`.

## 0.12.173

- **Select and copy lines in the changes panel.** Click a line of a diff to select it, or press and drag over several lines of one file; hold the pointer on the first or last row shown, or past it, and the panel scrolls with the selection. The bottom of the panel then says which lines, such as `lines 9-12`, with **ask agent**, which types a reference such as `src/returns/address.rs:9-12 ` into the workspace's agent, and **copy**, which copies their code as it is in the file, tabs included, without the `+`/`-` bar and the line numbers. A click on an empty spot of the diff clears the selection.

## 0.12.172

- **Stage a file from the changes panel.** In Uncommitted and in Every project, hover a file and click the **`+`** between `↺` and `✓` to put its changes in git's index, as `git add` does; a green **`●`** then marks it staged, and **`◐`** a file only partly staged (it changed after you staged it). Click a staged file's mark (it shows **`−`** under the pointer) to unstage it. Nothing asks first, since it is easy to undo; if the file changed after the panel showed it, nothing is staged and a message says so.
- **`cornercase changes stage PATH`** and **`cornercase changes unstage PATH`** do the same from a script, and `cornercase changes list` tags staged files.

## 0.12.171

- **Each pane shows and changes its own account.** Once you have an account, every pane has a row under it with its accounts: a Claude Code, Codex or Gemini CLI pane shows that agent's button, such as ` claude: work ▾ `, and a shell one button per agent, the accounts a `claude` typed there would use. Pick another account there and only that pane changes: an agent restarts on it in the same conversation (Gemini CLI starts a new one), and a shell at its prompt starts again in the same folder with that account. An agent that is working restarts once its turn is over; pick its account again to cancel. With another program in front, such as `vim`, the buttons are dimmed and the menu says to stop it first. The right-click menu of a pane and a tab's ` ⋯ ` menu have **account ›** too, also when **Settings › UI › account switcher** is off.
- **The account bar at the bottom of the window is gone.** It chose the account new tabs used; now **+ Tab** takes the accounts of the workspace's active pane, like a split, so a tab next to a personal agent is personal too. The account picked in **Settings › Accounts** (or with `cornercase account use`) is the default for new workspaces and projects, scheduled and issue agents and scripts run outside a pane, and changing it no longer says that open tabs keep theirs, since it changes none of them.

## 0.12.170

- **Discard a file's changes.** In the changes panel's Uncommitted mode and in Every project, hover a file and click the **`↺`** left of its `✓` to put it back as it is in the last commit; a file git doesn't track is deleted, and a renamed one gets its old name back. A confirmation names the file and nothing changes until you click **discard**; if the file changed after your click (an agent kept writing), nothing is discarded and a message says so.
- **`cornercase changes discard PATH`** does the same from a script: it asks on a terminal, and `--yes` skips the question.

## 0.12.169

- **Restart open agents on another account, keeping their conversation.** After choosing another account for an agent, the agents already open kept the old one. `cornercase account restart claude` now restarts them on the account in use (or `cornercase account restart claude personal` on another): each one comes back in the same pane, in the same conversation, with the mode it ran in. Claude Code's and Codex's conversations are added to the other account's folder first (as hard links, never overwriting a file); Gemini CLI starts a new conversation. An agent that is working, or waiting for your answer, restarts once its turn is over, and its pane shows that with a ` cancel ` button. Agents of a flow are left as they are.
- **A shell on another account.** `cornercase account restart claude personal --pane 5` on a shell at its prompt starts a new shell in its place, in the same folder, with that account, so the `claude` you type next uses it. A shell running a program is left alone until you stop it.
- `cornercase status` says `(restarts after this turn)` on an agent waiting to restart. Scripts and other apps: the `account-restart` request, and `accounts` (each pane's account per agent) and `account_restart` on each pane of `status --json`, `watch` and `view`.

## 0.12.168

- **Find text in the open file.** In the files panel, **`⌕`** next to **`▢`** opens a field under the file's header: what you type lights up every match in the file (case is ignored unless you type an uppercase letter, as in the files search), the one you're on in cyan, and the file jumps to the first match from the top of what you see. `↓` or `Enter` goes to the next match and `↑` to the previous one, as do the field's **`↑`** and **`↓`**, with a count such as `2/17`. `Esc` clears the field, then closes it. Opening a text match from the files search opens the file with the field already holding your search, so `↓` takes you to the next match in that file. The matches follow the file while an agent edits it, and your selected lines stay selected.

## 0.12.167

- **Close an agent from the agents section.** Every agent row has a `×` (it shows on hover, and always, dimmed, in the compact layout), and its right-click menu a **close agent**. A confirmation says what will stop, what keeps running and what could be lost, and nothing stops until you confirm. An agent in a worktree of its own (or in a flow's run) closes its whole workspace and removes the worktree, after checking for uncommitted files, commits no remote has and locks; the branch is deleted only if you tick **also delete the branch**. An agent in a project's main checkout closes its tab and the tabs of the agents it started there, and the other tabs stay. Agents it started in another worktree or project keep running.
- **`cornercase close --agent --pane ID`** does the same from a script, with `--check` to see first what it would stop and lose, `--delete-branch`, `--force` and `--unlock`, and `--json` for the answer.

## 0.12.166

- No changes in the app. The app reaches workspaces and tabs through one set of lookups.

## 0.12.165

- **Agents started by an agent use its accounts.** An agent that starts another with `cornercase start` or `cornercase new-tab` from its pane now gives it that pane's accounts, as splitting a pane already did, instead of the ones picked in the window: a Claude Code logged in as `personal` no longer starts its helpers on `work`. `--account` still picks another account for the agent it names, and `--profile` still replaces the pane's accounts. Scripts run outside a pane, the window, the queue and the chat bots keep using the account picked in the window.

## 0.12.164

- No changes in the app. Each part of the app's state is changed through its own methods.

## 0.12.163

- **Clean up your worktrees in one place.** The new **Worktrees** dialog lists the worktrees of your open projects, and those in the worktrees folder (`~/.cornercase/worktrees` by default) whose project you have closed, with the project, branch, folder, how long ago it last changed and what it has: `●n` changed files, `↑n` commits no remote has, `merged`, `no commits` for a branch never pushed that has nothing of its own yet, `upstream gone`, `locked`, the program running in it (`claude`, or `2 running`), `n outside` for processes using its folder from another terminal or another tab, `open`, and `prunable`, `repository gone` or `unknown to git` for leftovers. Leftovers come first, then the merged ones, then the oldest. Open it from **Settings → Worktrees → worktrees on disk**, or from a project's `⋯` menu → **worktrees** for that project alone. On a row of an open project, **changes** opens that workspace's changes panel.
- **Remove several at once, safely.** Tick the rows and click **remove n**: the confirmation checks them again, then names for each what it would lose (uncommitted files, unpushed commits, a lock, agents and shells that stop, processes outside cornercase or in another tab using the folder). Nothing stops before you confirm. Removal runs in the background. Branches are only deleted if you tick **also delete the branch**, the ones with commits nobody has are listed in red first, and a branch is kept if the worktree switched to another one since the confirmation.

## 0.12.162

- No changes in the app. The app's state is kept with the part of the app that uses it.

## 0.12.161

- No changes in the app. Its functions are split into smaller ones.

## 0.12.160

- **Name the branch before an issue's worktree is made.** **start** in the Issues tab now shows the branch and the workspace's name, filled in as before: change them to follow your team's convention, or press `Enter` to keep them. A branch that already exists is checked out, and one a workspace has open gets a new tab there, as before. Starting in a new tab asks nothing.
- **Set your team's convention once.** Settings › Worktrees › **issue branches** takes a template such as `feat/{key}-{slug}` or `{user}/{key}`, with `{key}`, `{number}`, `{slug}`, `{source}` and `{user}` (your git `user.name`). It names the branch everywhere an issue starts: the Issues tab, scheduled issues, flows and `cornercase start --issue`. Empty keeps each tracker's own names, and the setting warns when a template would stop GitLab from closing its issues by itself.
- **The same for a flow started from an issue.** **start a flow**'s dialog fills its branch from the same template, and now also has the workspace's name under it; both can be changed, and a branch git would refuse is pointed out before the team starts.
- Scripts and other apps: `cornercase start --issue` and `cornercase flow run --issue` take `--workspace-name`, and `--worktree` names the branch; the template is the `issue_branch` setting of `cornercase config`.
- The docs now say that workspaces are listed in the order you made or dragged them, not by name.

## 0.12.159

- **Switch accounts from the window.** Settings has a new **Accounts** tab: add an account of Claude Code, Codex or Gemini CLI (it opens a tab to log in there), see whether each one, and the agent's own login, is logged in and as whom, and remove an account (it asks first, and reminds you to log out before). Once you have an account, a status bar at the bottom of the window shows a button per agent, such as ` claude: work ▾ `: click it and pick the account its new tabs use. Open tabs keep theirs, so a work agent and a personal one can run side by side.
- **Name your accounts.** **rename…** gives an account, or the agent's own login in `~/.claude`, the name the window shows, such as `work`; the folder stays where it is, so nothing logs out. `cornercase account rename` and `cornercase account use` do the same from a shell.
- **See which account an agent uses.** Its tab names the account after the model, such as `Opus 5.5 · work · 12%`, in the tab bar and the agents section too.
- **Start with another account once.** Starting an issue, starting a flow (one list per agent of the team) and scheduling one each offer an account list, set to the one in use; your choice applies to that start only. `--account claude=personal` on `start`, `new-tab`, `flow run` and `queue add` does it from a shell.
- **Plan usage per account.** Usage › Limits shows a section for each Claude Code and Codex account, by its name, and marks the one in use.
- The three new switches in Settings › UI (**account**, **account switcher**, **account picker**) turn each of these off; none of it shows until you add an account.
- Scripts and other apps: `cornercase account list --check` asks each account whether it is logged in, `usage --json` names each entry's `account` and `label`, the queue's entries take `accounts`, and profiles keep working from the command line.

## 0.12.158

- **Open a project, a workspace or a file in Finder, the file manager or your editor.** Right-click a project or workspace row (or click its `⋯`) and choose **open in…**: it lists what your computer has, Finder on macOS or the file manager on Linux, then VS Code, Cursor, Zed and Sublime Text when they are installed. A workspace opens its own folder, so a worktree under `~/.cornercase/worktrees` is one click away. The pane menu opens the folder its program is in, following your `cd`. In the files panel, ` open in… ` next to ` open ` does the same for the file you are reading: an editor opens it at the first selected line, and **default app** opens it in Preview or your image viewer. A right-click on a file or folder in the tree opens the same menu.
  - It opens on the computer your window is on. A window from `cornercase remote`, your phone's browser or an SSH session shows **copy path** instead, since the folders are on the other computer.

## 0.12.157

- No changes you will notice: running the tests no longer leaves a fake agent behind that kept using the CPU.

## 0.12.156

- **A new look.** cornercase's colour is now a cobalt blue instead of purple: the logo on the welcome screen, the `●` of an agent you marked for review, the groups of the keys menu, the end of a flow once it is reached, the card that asks for a star and the heatmap in Usage › Stats. Merged pull requests stay purple, as GitHub shows them. The website and the docs have the new look too, in light and dark.

## 0.12.155

- **A message sent to an agent waits while you are typing to it.** When another agent or a script ran `cornercase send --enter` into the pane you were typing in, its text joined your half-written prompt and both went out as one, broken. Now `send` (and `todo send`) waits until you are done: while you have text in the input you have not sent, while you typed in the last 2 seconds, or while an earlier message to that pane has not gone out. Your prompt goes first and the message follows right after. It works for every agent cornercase runs and for plain shells.
  - A bar on the pane's bottom row says `1 message waiting from pane 40 · goes after yours`, with **send now** to send it at once and **wait turn** to say you saw it: the bar then shows the working icon and `queued: goes right after yours` until it goes out. A new message shows the bar with **wait turn** again.
  - A draft ends with Enter, Esc, Ctrl+C or Ctrl+U, when the program in the pane changes, or after a minute without typing; in Claude Code also as soon as its input box is empty again (its grey suggestion does not count).
  - While a message sits between its paste and its Enter, keys typed into that pane are dropped with a toast, so nothing lands in the middle.
  - `send --timeout` bounds the wait and says what held it; `--force` does not wait for you (only for an earlier message's Enter); `keys` never waits. Scripts see `held_sends` and `draft` for each pane in `status --json`, `status --panes`, `status --follow` and views.

## 0.12.154

- **Keep two accounts of Claude Code, Codex or Gemini CLI and choose which one new agents start with.** An account is a folder of its own where the agent keeps its login (`cornercase account add claude work --login` makes one and opens a tab to log in there), and a profile picks one account per agent (`cornercase profile new Work claude=work codex=work`). `cornercase profile use Work` makes new tabs and agents start with those accounts, without logging out of anything; tabs already open keep theirs, so a work agent and a personal one can run side by side. `--profile NAME` on `start`, `new-tab` and `flow run` uses another profile once. See Accounts and profiles in the docs.
  - Accounts share your settings, instructions, skills and commands through links to the agent's usual folder; the login, history and sessions stay with each account. cornercase never reads or copies a token.
  - Agents resume their conversations with their account after a restart, and `status --json` names each agent's `account`. A button in the window comes in a later release.

## 0.12.153

- No changes you will notice: a test that failed now and then is fixed.

## 0.12.152

- No changes you will notice: a test that failed now and then is fixed.

## 0.12.151

- **Collapse an agent's team in the agents section.** An agent that started others (with `cornercase start`, `new-tab` or `split`, or a flow's orchestrator) now has a `▾` before its icon: click it to fold the agents under it into its row, and `▸` to show them again, or right-click the row for **collapse** and **expand**. A click on the rest of the row still jumps to the agent. A collapsed row says how many agents it hides (`+4`) and shows `!`, `●` or `✓` when one of them needs you, so a team you put away can still call you. Jumping to an agent hidden in it, with `a`, a notification or **go**, opens the way to it, and what you collapsed is saved with your session.
  - Scripts and other apps: `cornercase collapse --pane ID` and `expand --pane ID`, and `collapsed: true` on the pane in `status --json`, `status --follow` and view lines (`(collapsed)` in `status`).

## 0.12.150

- **Other apps and scripts can follow a flow run.** `cornercase flow runs` prints where each run stands: its stage, the rounds of its loops, the last step and the last one outside the plan, each role's pane and status, and whether the orchestrator marked the end; `--follow` prints it again as it changes. `cornercase flow messages` prints what the orchestrator and the roles sent each other, as the Flow panel's arrows show it, and `cornercase flow files` lists the run's folder, also after the run ended.
- **Flows can be managed from scripts.** `cornercase flow hide NAME` deletes a built-in flow and `flow restore NAME` brings it back, as Settings › Flows does; restoring a built-in you edited deletes your version. `flow delete NAME` deletes yours or the project's.
- `flow list --json` gives each flow whole (stages, loops, prompts, arguments, variables and worktrees) and the deleted built-ins, and an app with its own editor saves a flow as JSON with the `flow-save` request, after the editor's own checks.

## 0.12.149

- **Other apps and scripts can list and run plugin actions.** `cornercase plugin actions` lists the entries your plugins add to the row and pane menus, for one kind of row or all of them, and `cornercase plugin run PLUGIN ACTION --pane ID` (or `--tab`, `--workspace`, `--project`) runs one as its menu entry does: in the workspace's folder, with the ids of what you name, stopped after 5 minutes, its output in the plugin's log. It waits for the action, prints how it ended and exits with 1 when it failed. An action listed before the plugins changed is refused rather than run.
  - Other apps can also read the plugins as Settings › Plugins shows them, including what each service is doing, with the `plugin-list` request. See Scripts and agents → Plugins.

## 0.12.148

- **A flow's agents are named by their role in the agents section.** A run's team already hangs under its orchestrator there; now each member's row says the role it plays (`coder`, `reviewer`, `security`) instead of repeating the run's project and workspace, so two members on the same agent can be told apart. The orchestrator keeps its project and workspace and adds `· orchestrator` when the column has room; a member whose orchestrator is no longer listed shows its place and its role. Agents outside a flow look as before.
  - Scripts and other apps get the role too: `role` in `status --json`, `status --follow` and view lines, a new last column `role` in `status --panes`, and `(role coder)` in `status`.

## 0.12.147

- **A flow's end lights up once its pull request exists, and shows its checks.** In the Flow panel, `◆ open a pull request` used to turn purple only while the orchestrator rested with its review mark, so it went grey again as soon as the orchestrator kept working, asked you something or got one more change to make, even with the pull request open. Now it turns purple as soon as the run's branch has a pull request (open, a draft or merged), and once the orchestrator has marked its pane for review the run remembers it, also after a restart. A flow that leaves the commits lights from that mark.
  - Next to it, the pull request's number coloured by its checks, as on the workspace's row (`#485✓`, `#485•`, `#485✗`, `#486!` for merge conflicts). Click it to open the pull request dialog, where **ask agent** sends the failed checks to an agent.
  - Scripts see it as `run` in each workspace of `status --json`, `status --follow` and `view`: the flow's `end` and whether it was `reached`.

## 0.12.146

- **Scripts and other apps can read your plan limits.** `cornercase usage` prints what the Usage dialog's Limits tab shows: for Claude Code and Codex, how much of each limit you have used and when it resets, extra usage or credits, and how old the numbers are. Like the tab, it asks the agents on the server's machine, which sends no prompt and costs no tokens, and waits for a probe already on its way rather than asking twice; `--cached` prints the last answer without asking. Nothing is asked between requests.
  - `--json` gives each limit's kind, model, percentage, severity and reset time in UTC, for another app to draw. See Scripts and agents → Plan usage.

## 0.12.145

- **Other apps and scripts can show the changes panel.** `cornercase changes list` prints a workspace's changed files, or every project's with `--every`, and `--follow` keeps printing them as they change, using the same git options that never take the index lock while an agent commits.
  - `changes file PATH` prints a file's diff; with `--json` each line has its numbers, the words that changed and its highlighting.
  - `changes gap` prints the unchanged lines between two hunks, `changes base` the branches it can compare with (naming one picks it), and `changes viewed` marks a file as viewed, as the panel's `✓` does. The base and the marks are shared with the window; the mode of a followed list is its own, so the panel's tabs don't move.
  - `status --json` gives each workspace its count of changed files, for a badge.

## 0.12.144

- **Other apps and scripts can follow the TODO list, the queue, away, updates and keep awake.** `cornercase status --app` prints them as JSON, and `status --app --follow` prints them again each time one of them changes. See Scripts and agents → Follow the rest of the app.
- **`cornercase todo` does what the TODO panel does**: `todo edit`, `todo undone`, `todo move` (before another item, or `--last`), `todo clear-done`, and `todo restore` to undo `rm` or `clear-done`, whose number they now print. Removing the item the panel is editing now closes the panel's field.
- **Other apps can check for an update and install it through the server**, as the update dialog does (`update-check` and `update-install`); the restart stays `cornercase restart`. The update dialog now shows `downloading…` for an install another client started.

## 0.12.142

- **A worktree git has forgotten can be closed again.** When git no longer knows a worktree (after `git worktree prune`, or a removal that failed half way) but its folder is still there, its workspace used to stay in the sidebar for good: removing it failed with `is not a working tree` and closing it did nothing. Now it goes away as soon as its tabs are closed, like a worktree whose folder was deleted. The leftover folder stays on disk for you to delete. If cornercase cannot read git's list of worktrees, it keeps every workspace rather than guess.

## 0.12.143

- **Scripts and other apps can browse your issues and start work on one.** `cornercase issue sources` says which trackers are connected for a project and as whom, what is still missing (a token, Jira's site and email, Plane's workspace) and why one fails. `issue list` lists issues with the Issues dialog's filters (closed, assignee, author and the others) from the same lists and caches, `issue read KEY` prints an issue with its description and comments, and `issue people SOURCE` lists whom the filters can name.
  - `cornercase start --issue KEY` (a key such as `#482`, `sc-48` or `ENG-42`, or the issue's URL) starts an agent on it as the dialog's **start** does: in a worktree on the branch named after the issue, with your prompt template. `cornercase flow run NAME --issue KEY` does the same for a team, like **start a flow**.
  - Shortcut, Linear, Jira, Plane and Asana issues aren't tied to a repository: when several places are open, the command lists them and asks for `--project` or `--workspace`, as the dialog asks **where…**.
  - Trackers are connected as before with `cornercase config secret`, with the dialog's checks. Issue texts never reach the log. See Scripts and agents → Issues.

## 0.12.141

- **A sound when an agent needs you or finishes.** cornercase now plays a short sound on the computer you are looking at when an agent in another tab needs you (a question, a permission, a failure) or finishes its turn, at the same moments as its toast. It plays even while the window is focused, when Ghostty and other terminals hide the desktop notification, and also inside tmux and through `cornercase remote`.
  - The two sounds differ, so you can tell which one happened without looking. **sound when it needs you** and **sound when it finishes** take a file of your own, on the window's computer.
  - Only agents you started play a sound: those started by another agent or by a flow stay quiet unless you turn on **sound for subagents**.
  - It is on by default; turn off **sound** in Settings → UI to stop it. The toast and desktop notification are unchanged. A window opened inside a plain `ssh` session plays nothing.

## 0.12.140

- **`cornercase remote` no longer starts a second server.** The server's socket now sits next to your session, in `~/.local/state/cornercase/` (or `$XDG_STATE_HOME/cornercase/`), instead of a folder that depends on the login. An SSH session without `XDG_RUNTIME_DIR`, a script run from cron or another login now reach the same server instead of starting a second one that restored an old copy of your session, resumed the same agents again and overwrote your saved session and stats.
  - That folder is made private to you (`0700`), and cornercase never asks you to remove it.
  - A server started by an earlier version is still found where it was, and offered a restart as after any update.
  - If the socket's path is too long, or your home folder is on a network disk that cannot hold a socket, cornercase says so right away: set `XDG_STATE_HOME` to a folder on a local disk, or `CORNERCASE_SOCKET`.

## 0.12.139

- **An agent stays working while its subagents run.** When Claude Code or GitHub Copilot CLI ends its turn while subagents it started in the background are still at work, its tab keeps showing it as working, with how many are left under its name (`2 subagents`), and normally turns `✓`, with one notification, only once the last of them has ended (a subagent silent for 10 minutes stops counting, so then it can turn `✓` early and notify again when it really ends). Before, the tab could show `✓` and tell you it finished as soon as the agent's own turn ended, then tell you again when it really did.
  - A question from the agent still shows `!` first. A subagent that has written nothing for 10 minutes stops counting, so one that crashed can't keep the tab working.
  - `cornercase wait` (`--until turn-over` included), `restart --when-idle` and the Telegram and Discord notices wait for the subagents too.
  - Scripts see the count as `subagents` in `status --json`, `status --follow` and `view`, as `(2 subagents)` in `cornercase status`, and as the last column of `status --panes`.
  - Codex, Gemini CLI, opencode, Grok Build and Cursor CLI are not covered; see Help → Limitations.

## 0.12.138

- **A pull request with merge conflicts says so.** When a workspace's pull request conflicts with its base branch, its number on the row turns orange with a `!` (`#486!`) whatever its checks say. GitHub runs no `pull_request` workflows until the conflict is resolved, so the few checks it had (often only a review bot's) made it look green before.
  - The pull request dialog says it at the top (`open · conflicts with main · 1 passed`) and why its list of checks may be missing some.
  - **ask agent** is offered for a conflict too: it pastes `pull request #486 has merge conflicts with main` into the workspace's agent, with the failed checks when some failed.
  - GitHub works out whether a pull request conflicts in the background, so a new conflict can take up to a minute to show.
  - Scripts see it too: in `status --json` each pull request has `conflicts` and `base`, and `status` says `pull request #486 open, conflicts with main, checks passing`.

## 0.12.137

- **Scripts and other apps can arrange the session.** `cornercase group new`, `group style` and `group delete` create a group (with the next icon and colour), change its icon and colour, or delete it, keeping or closing its projects. `cornercase move` puts a group, project, workspace or tab before another or at the end, or moves a project into or out of a group; `cornercase collapse` and `expand` fold groups, projects and workspaces; and `cornercase move-pane` swaps two panes or moves one to an edge of another, as the right-button drag does.
  - Programs keep running, and `status --follow` shows each change.
  - See Scripts and agents → Arrange.
- **Check a worktree before removing it.** `cornercase close --remove-worktree --check` says what the Remove workspace dialog shows (changes that are not committed, a lock with its reason and whether its process still runs, the worktrees of a flow's roles that go with it, and whether the project's teardown runs first), and stops nothing.
  - `cornercase close --remove-worktree --unlock` removes a locked worktree, as the dialog's **unlock and remove** does. Changes still need `--force`.

## 0.12.136

- **A build from source keeps to its own folders.** A debug build of cornercase (`cargo run` in a checkout) no longer shares your installed cornercase's server, session, settings or log: each checkout, and each worktree, gets its own server, with its session, log, stats, TODO list and queue in `~/.local/state/cornercase-dev/`, and every checkout shares one set of settings in `~/.config/cornercase-dev/`. So `cargo run -- kill-server` stops only that checkout's server, and working on cornercase from inside cornercase leaves your everyday session alone.
  - Installed releases, `cargo install` and `cargo run --release` keep their folders, and `CORNERCASE_SOCKET` still puts everything next to the socket you give.
  - A debug build's settings start empty: copy your `config.json` into `~/.config/cornercase-dev/` to start from yours.

## 0.12.135

- **Settings for scripts and other apps.** `cornercase config` lists every setting of the Settings dialog with its value, default, choices and the note the dialog shows, whether each account and bot is connected (and as whom), refused or not set, and each project's setup and teardown.
  - `cornercase config set KEY VALUE` changes settings with the dialog's own checks, all or none, and applies them at once as the dialog does: browser access starts or stops, keep awake takes effect, the layout changes.
  - `config project` sets a project's setup and teardown. `config secret KEY` checks and saves a tracker's token or a bot's, read from standard input; it says which account accepted it, never the token. `config remove KEY` removes one.
  - Programs that follow the session see `config.revision` grow in `status --follow` when a setting changes. See Scripts and agents → Settings.
- **Editing config.json applies at once.** The server notices within a second and applies the change, with no restart: browser access, keep awake, the layout, and an open Settings dialog all follow.
  - A change made in cornercase meanwhile rewrites only the keys it touches, so the rest of your edit stays.
  - If the file isn't valid JSON, cornercase now keeps the settings it was using, says why, and no longer writes over the file until you fix it (before, the next change saved the defaults over it).

## 0.12.134

- **Surfaces can send only what changed.** For programs that draw cornercase's terminals with `cornercase surface`: with `--patches`, the first line is complete and the next ones carry only the rows that changed in each pane, plus its cursor, and its modes, scroll position and colours when they change. Output that scrolls arrives as the rows that moved plus the new ones, so an agent streaming a reply costs a few hundred bytes a line instead of the whole tab. Each such line names the `revision` it applies to (`base`).
  - A complete line comes again whenever the layout, a size, the panes or the view change, after a reader fell behind, and on request: `cornercase redraw --surface ID`.
  - Programs that don't ask keep getting complete lines, exactly as before. See Scripts and agents → Stream a tab's terminals.

## 0.12.133

- **A program that draws cornercase counts as looking at what it shows.** The tab a view shows (`cornercase view`, while it is active and has a size) now counts as seen, like the tab on screen in the window: an agent that finishes there gets no `✓`, one already marked loses it, and one that needs you there sends no toast or desktop notification.
  - While that program's window is hidden or minimised, `cornercase view-set --view ID --hidden` says so and agents there notify again; `--visible` says it is back, and `cornercase view --hidden` opens a view hidden.
  - While a view is open, the tab the window shows counts as seen only while a window is attached, so a program running cornercase without a window hears about agents in every tab. With no view open, windows work as before.
- **Other programs get cornercase's notices about agents.** `cornercase events --notices` also prints a line each time cornercase tells you an agent needs you, failed or finished, with the same rules as the window's toasts (a second's wait, once per change, never for a tab someone is looking at), and with `--json` its token, agent, status, place, message and panes.
  - `cornercase go TOKEN` does what a click on that notification does, in the window, or with `--view ID` in that view.
  - See Scripts and agents → Follow events.

## 0.12.132

- **The agents section shows who started whom.** An agent started by another agent (`cornercase start`, `new-tab` or `split` from its pane) is drawn right under it, indented, with lines joining them, and a flow's team hangs under its orchestrator, so you can see which agent works for which. Rows still move only when an agent starts or closes. A child whose parent closes becomes a root again. The tree comes back after a restart or an update.
- **Scripts see it too.** Every pane in `status --json`, `status --follow` and `view` has `parent`, the pane that started it (`null` when none); `status --panes` has it as its last column and the text tree shows `(parent N)`. A pane's `opened` event in `cornercase events` names its parent.

## 0.12.131

- **Programs see the colours of the app that drives cornercase.** `cornercase start-server --theme FILE` (or `-` for standard input) gives the server the foreground, background and 16 ANSI colours that programs in its terminals get when they ask, with no window attached. Claude Code, Neovim and delta pick their light or dark look from them.
  - `cornercase theme FILE` changes them while the server runs, for an app that follows the system's appearance. Programs that turned on colour-scheme reports are told when light and dark switch.
  - `cornercase theme --clear` gives the terminals back the window's colours, and `cornercase theme` says where they come from (also `theme` in `status --json`).
  - A window that attaches later keeps its own look and leaves those colours alone. Without `--theme` nothing changes.
  - See Scripts and agents → Colours for programs.

## 0.12.130

- **Send a TODO to an agent.** In the TODO panel, each item left to do has a **`▸`** next to its `×` (on hover; always shown in the compact layout). It opens a menu of every agent running, by project and workspace, and picking one types the item into that agent and sends it, as `cornercase send --enter` would. Once the agent has taken it, the item is checked off and a message says where it went; what `send` refuses (an agent waiting for your answer, resuming, showing a dialog or its survey) the button refuses too, with the reason, and the item stays to do.
- `cornercase todo send ID [--pane N | --tab N]` does the same from a script or an agent: the same target, refusals and confirmation as `send --enter`, then the item is checked off and it prints `sent todo 3 to pane 5`. A refused or unconfirmed send leaves it pending and exits 1; for an agent whose prompts cornercase cannot confirm (a `/` command, an agent it does not read) the text is sent, the item stays to do and it says so (exit 0). See Scripts and agents → Leave notes.

## 0.12.129

- **Surfaces carry everything a cell looks like.** For programs that draw cornercase's terminals with `cornercase surface`:
  - Underline styles (double, curly, dotted, dashed), underline colours and overline are in the styles, so Neovim's undercurl diagnostics come through.
  - Hyperlinks (OSC 8), from `ls --hyperlink`, compilers or `gh`, come as a table of addresses the cells point to, and a link that wraps onto the next line is one link.
  - Each pane carries the colours its program changed (OSC 4, 10, 11, 12), so a program that redefines a colour looks as it does in a terminal.
  - Clients that don't know these keys keep working: they are left out when a terminal uses none of them.
- **`cornercase link --pane ID --cell X,Y`** says which file a click on that cell opens in the window: the path, its line or range, and whether it is inside the pane's workspace, so a program that draws the terminals gets cornercase's path detection without copying it. See Scripts and agents → Drive a tab's terminals.
- **Backgrounds painted by clearing now show.** A line or region a program clears after setting a background colour (vim with a colour scheme, less, htop) keeps that colour in the window and in surfaces; it showed the terminal's own background before.

## 0.12.128

- **GitHub Copilot CLI is now a full agent.** A tab running `copilot` shows whether it is working, needs you (a permission prompt, a question or a plan to approve) or is done, its model and how full its context is, and the project, workspace and tab rows carry the same icons as for the other agents. A background command it left running shows as working, as Claude Code's does. Its conversation comes back after a restart in the mode it ran in (`copilot --resume=<session id>`), `cornercase send --enter` confirms that it took the prompt, `read --last-message`, `wait` and the search in sessions read it, and Stats counts its prompts, turns, time and tokens.
- Settings → Agents lists `copilot` with its modes (plan, autopilot, allow all), `start --effort` takes its `--reasoning-effort` levels, and flows can give it roles: it runs unattended with `--allow-all --no-ask-user` (never autopilot), gets the run's folder with `--add-dir`, and several roles can share one worktree.
- Copilot's rate-limit and session-limit questions are not written to its session files, so they show as working rather than `!`. A resumed Copilot asks again whether you trust the folder unless you told it to remember it. Installs through npm and `gh copilot` are recognised too, but were not checked on a real install, and nothing was checked on macOS.
- Shells no longer inherit the variables GitHub Copilot CLI sets for its own session (`COPILOT_AGENT_SESSION_ID`, `COPILOT_LOADER_PID` and others) when cornercase was started from one of its shells, so a `copilot` started in a pane is not confused with that session.

## 0.12.127

- **What programs ask of the terminal reaches other programs that draw cornercase.** `cornercase events --host` also prints, for each pane, the text a program copies to the clipboard (OSC 52, such as a yank in Neovim or `/copy` in Claude Code, with the text in `--json`) and its bells, at most one line a second per pane with how many rang. Followers that don't pass `--host` get nothing new. `status --json` and `status --follow` give each pane its `title`. `selection --copy` prints what it copied, so a program without a window can put it in the clipboard itself. Windows work as before.

## 0.12.126

- **Drive a tab's terminals from another program.** For a program that draws cornercase's terminals itself with `surface`:
  - `cornercase input --pane ID EVENT…` types keys with their modifiers, text and pastes into that pane, and sends it mouse events. They are encoded for what the program asked for (its keyboard protocol, application cursor keys, bracketed paste, its mouse mode), whatever the window shows, even with a dialog open there.
  - `scroll` moves a pane's view through its history. `selection` selects text, prints or copies the selection, and clears it. `ratio` moves a divider. `resize --surface ID` lays a `surface` stream out at another size without starting it again: each of its lines now names its stream with `surface`.
  - Input that cannot be sent is refused with a reason and nothing is sent: a program that stopped reading answers `busy`, a pane that changed size since answers `conflict`. Mouse events and key releases the program does not take are said, not dropped silently.
  - `send` and `keys` work as before, with their checks.
  - See Scripts and agents → Drive a tab's terminals.

## 0.12.125

- **Views for programs that draw cornercase themselves.** `cornercase view --cols N --rows N` opens a view of your own that lives while the command runs. It picks its own project, workspace and tab (`cornercase focus --view ID`, or `--view ID` on `new-tab`, `split`, `start`, `send` and the other commands), so an editor extension or a GUI can show another tab than the window without switching it, and each such program its own. `cornercase surface --view ID` streams the tab the view shows and follows it. The view's lines carry a `projection` number that changes with each move, so a program can drop frames drawn before it. `cornercase view-set` resizes a view, turns it inactive or active, or takes its tab back.
- **Terminal sizes follow whoever last took them.** A tab's terminals take the size of the window or the view that claimed it last, without the window's sidebar and panels. Only that one resizes them, so two programs showing one tab no longer fight over its size. A view claims the tab it shows when it opens, moves there or turns active; using a window takes back the tab it shows. Closing a view or turning it inactive hands the tab back. Windows still mirror each other and share one size. See Scripts and agents → A view of your own.

## 0.12.124

- **A pane takes no input while its agent comes back.** After a restart or an update, a pane where Claude Code, Codex, Gemini CLI, Grok Build or Cursor CLI was running shows **resuming claude…** until the agent is back in its conversation. Keys and pastes typed meanwhile are dropped, with a note saying why, instead of landing in front of the resume command or in the agent's start-up, where an Enter could answer a question you never saw. **cancel** gives you the pane back at once, as a plain shell if the command was not typed yet. A trust question still takes your answer.
- `cornercase send` refuses a pane that is resuming, unless `--force`, and `cornercase status` shows it as `resuming` (also a new last column of `status --panes`).

## 0.12.123

- **Flows have their own tab in Settings**, right after Agents: every flow with the selected one's diagram beside it, and edit, duplicate, export, delete, import and new, one click away. The flows row left the Agents tab. Settings now opens at the size of that list on every tab, so the diagram fits beside it and the tabs stay where they are.
- **Delete the built-in flows you don't use.** **delete** on a built-in flow asks first, then hides it from Settings, the start dialog and `cornercase flow list`; `cornercase flow run` refuses it and says how to bring it back. A built-in you edited offers both **restore default** and **delete**. **deleted built-ins**, at the end of the list, brings them back. A run already going keeps its flow, and a project's flow named like a deleted one still never runs under that name. The names are kept in `hidden_flows` in `config.json`.

## 0.12.122

- **Stream a tab's terminals to another program.** `cornercase surface --tab ID --cols N --rows N` keeps running and prints the tab as one JSON line each time it changes. Each line holds every pane's cells with their characters, colours and attributes, its cursor, the modes its program turned on (mouse, bracketed paste, alternate screen…) and how far it is scrolled, together with the panes' places and the dividers between them, laid out at the size you give. It works on a tab the window isn't showing, without switching to it. It stops when the tab closes or the server stops, and leaves the shells running when you stop it. Each line is complete and carries the server's `boot`, its own `revision` and the `session` revision of `status --follow`, so a program that falls behind just gets the latest state. Terminals keep the size the window gives them for now. See Scripts and agents → Stream a tab's terminals.

## 0.12.121

- **Select a whole file in the files panel.** While you drag over the lines of a file, holding the pointer on the first or last line shown (or past it) scrolls the file and the selection follows; the wheel scrolls it too while you keep the button pressed.
- **copy** with no lines selected now copies the whole file instead of its path. Copied text is now exactly what is in the file, so tabs stay tabs.

## 0.12.120

- **The icon bar is readable on every theme.** Its icons used fixed greys and white, which faded or disappeared on light themes such as Solarized Light. They now use your theme's grey when it stands out enough from the background, else a grey that does, and the hovered icon and its name use your terminal's own text colour. The same goes for the rest of the window's grey and white text: rows that are not selected, inactive tabs, the breadcrumb, buttons in dialogs, and the changes and files panels.

## 0.12.119

- **`cornercase status --follow`** keeps running and prints the whole session as one JSON line each time something in it changes, for other programs that show or drive cornercase: the first line is the state now, and later lines replace it completely. Each line carries the server's `boot` and a `revision` that goes up by one with every change, so a program can tell what it already has. It covers what `cornercase events` does not, such as renaming, reordering, moving a project to another group, splitting a pane, dragging a divider, folding, and changes to branches and pull requests. A reader that falls behind gets at most four older lines and then skips to the latest state instead of piling up old ones; reconnecting gives the state as it is now.
- `cornercase status --json` now also gives each group its icon and colour, each project, workspace and tab the name you gave it (`custom_name`), each project and workspace whether it is collapsed, and each tab its split layout (`layout`), with the direction and ratio of every split and the pane ids at its leaves.

## 0.12.118

- The TODO button's dot for pending items now sits inside the button, after its name (` TODO ● `), like Remote's (` Remote ● `), and a click on it opens the list.

## 0.12.117

- **Read a file full screen.** An open file in the files panel has a **▢** button next to its **×**: it gives the file the whole window, keeping where you were, the selected lines and the highlights. **❐** or `Esc` puts it back in the panel at the width you gave it, and your programs keep their size. Going back to the tree, **open**, **ask agent** (when it finds an agent) and switching tabs put it back too.

## 0.12.116

- **`cornercase start-server`** starts the server without opening a window, or finds the one already running, and returns once its session is restored, so a script or another program can start cornercase and create tabs, split panes and start agents right away. It needs no terminal. New terminals get 160×48 until a window attaches (`--cols` and `--rows` choose another size); the first window then takes over with its own size and colours, and finds the same tabs: nothing is restored twice. Commands that open terminals on a server with no window yet now point to `cornercase start-server`. See Scripts and agents → Start without a window.

## 0.12.115

- Plugins: a folder with a `cornercase-plugin.toml` can add entries to the ` ⋯ ` and right-click menus of projects, workspaces, tabs and panes, run a command on every event `cornercase events` prints, keep a service running in the server (restarted if it stops), and keep a process running next to each window on this computer. Plugins talk back through the cornercase commands, so they can be written in any language.
- `cornercase plugin link <folder>` adds a plugin, turned off; `enable`, `disable`, `list`, `logs` and `unlink` do the rest, and Settings has a new Plugins tab to turn them on and off.
- `cornercase plugin install owner/repo` installs a plugin from GitHub (or any `https://` git address, or a folder), pinned to a commit, with `@tag`, `@branch` or `@commit` to choose one. A repository can hold several plugins in folders: `cornercase plugin install owner/repo/plugins/notes` (or `address//folder` outside GitHub). Before anything runs it shows where the plugin comes from, what it asks for and every command it will run, and asks; it is installed turned off. A plugin can ship prebuilt archives, checked against their sha256 before they are unpacked, or build steps that run once you confirm.
- `cornercase plugin update` fetches installed plugins again and, when one changed, shows the new version's commands and asks before updating; `cornercase plugin remove` turns a plugin off, waits (up to 10 seconds) until its service and window processes have stopped, then deletes its installed copy; if something still runs, cannot be checked, or the plugin was turned on again meanwhile, it says so and deletes nothing, leaving the plugin installed.
- Find plugins at usecornercase.dev/plugins: every public GitHub repository with the `cornercase-plugin` topic shows there, with each plugin it holds and the command that installs it; see what is trending and new, search it, and sort by stars, trending, recent activity, newest or name. Nobody reviews them, so read a plugin or trust its author before turning it on. To publish yours, add that topic to its repository.
- A plugin runs as you and can do anything you can, including typing into every terminal. What it asks for is shown before you turn it on, but not enforced: only turn on plugins you trust.

## 0.12.114

- **A click on a notification takes you to the agent.** In kitty, VS Code, Contour, foot 1.18 or later and Konsole 24.12 or later, clicking the desktop notification of an agent that needs you or finished shows its project, workspace and tab, with its pane focused. foot and Konsole now get kitty's kind of notification, so Konsole, like foot, no longer shows one while its window is in front.
- The toast that comes with it has a **go** button that does the same in any terminal, and stays 6 seconds. In Ghostty, iTerm2 and WezTerm, where a click only brings the window forward, the toast comes back with its **go** when you return to the window, if the agent still needs you.
- When you quit, restart or stop the server, cornercase closes the last 64 notifications it sent (where the terminal can), so clicking one later types nothing into your shell.

## 0.12.113

- **A folder for each flow run.** Every run gets a folder of its own, outside the worktree so nothing in it is ever committed, and every agent of the team has its path in `$CORNERCASE_RUN_DIR`. Each role writes its answers there, one file per answer, and replies with the file's path and a few lines; the orchestrator passes paths on instead of pasting reports, and writes its own decisions there, so a run leaves a record of what each role produced and what was decided. Claude Code, Codex and Cursor CLI get `--add-dir` for it.
- The **Flow panel** lists the run's files under the diagram, newest first; click one to read it in the files panel. `cornercase flow run` prints the folder on standard error (`run_dir` with `--json`), and `cornercase status --json` gives each workspace's `run_dir`.
- The folder is kept when the run ends, and removed with its workspace, when you close it or remove its worktree. It lives in `~/.local/state/cornercase/runs/` (next to the session), readable only by you.

## 0.12.112

- **A role of a flow can work in a worktree of its own.** Set a role's **worktree** to **own** in the flow editor (`worktree = "own"` in its file, which then says `version = 2`) and cornercase makes it a worktree and a branch of its own, `<run's branch>--<role>`, from the run's branch: its tab opens there, the project's setup runs there, and its box in the diagram says ` own worktree `. The orchestrator's brief tells how to read each candidate from its branch, and a role that works in the run's worktree merges or cherry-picks the winner; cornercase never merges for you.
- The new built-in flow **Arena** puts two or three competing coders, each on a different agent when you have them, in worktrees of their own, then a judge that tests every candidate, an integrator and a reviewer. It is meant for measurable work or an unclear shape, not for everyday features.
- Two roles that edit the run's worktree side by side in one stage now keep a flow from starting, since they would overwrite each other: give all but one a worktree of their own, or put them in stages of their own. opencode can take several roles when they work apart.
- A role's worktree goes with the run's workspace: removing the workspace checks all of them for uncommitted changes, runs the project's teardown in each and removes them; their branches are kept. One cannot be removed alone while its run lives.

## 0.12.111

- A new **Asana** tab in the issues browser reads tasks from Asana and starts an agent on one like on any other tracker's issue. Connect it from the tab: paste a personal access token from **Settings → Apps → Developer apps** in Asana (`ASANA_ACCESS_TOKEN` works too). When the account belongs to several workspaces, cornercase asks which one to use; it is saved in **Settings → Issues → Asana**.
- The tab lists your open tasks, or, when you set **Asana projects** in **Settings → Issues → Asana** (IDs or links, separated by spaces or commas), the open tasks of those projects. **closed** adds completed tasks, and **people** filters by assignee and creator. In your-tasks mode the assignee is always you, so choosing someone else asks you to set Asana projects instead. Subtasks, milestones and approvals are not listed.
- A task's description and comments are read as Markdown (mentions show as plain `@name`, images as `[image]`). Its branch is named after its ID field, such as `ENG-42-fix-login`, or `asana-<task id>-fix-login` when its project has none.
- `cornercase queue add --issue` takes an Asana link, in the old or the new format, or an ID-field key such as `ENG-42`; a bare task id needs `--source asana`.
- **Settings → Issues → Asana** has the workspace, the projects and the access token. Lists saved before get the Asana tab added once, at the end.

## 0.12.110

- **Community flows.** Anyone can publish a flow: add the topic `cornercase-flow` to a public GitHub repository with a `flow.toml`, and usecornercase.dev/flows lists it, most starred first, within a day, after the built-in flows that come with cornercase, which have pages of their own. `cornercase flow import OWNER/REPO` (or typing it on the Flows import page, or an `https://` address) fetches one, shows its roles and always asks before saving: nobody reviews these flows, and their agents never ask for permission.

## 0.12.109

- **`cornercase contract`** says what the running server supports, for scripts and other programs that drive cornercase: its version, the version of its contract, the boot that its ids belong to, its commands and the version of each stream it sends (`--json` for the full description). `cornercase status --json` now names the boot too.
- Programs talking to the socket can opt into a strict mode by sending `contract` or `boot` with a request: errors then carry a code (`unsupported`, `malformed`, `stale-boot`, `not-found`, `unknown-field`, `unavailable`, `failed`), a field the server does not know is refused instead of ignored, a `contract` newer than the server's is refused as `unsupported`, and a request from an earlier boot is refused before it acts on an id that may name something else now. Requests without them are answered exactly as before. See Scripts and agents → Contract and compatibility.

## 0.12.108

- **Set up each new worktree.** A project's ⋯ → **project settings** takes the commands to run in every new worktree (`npm ci`, copying a `.env`…). They run in the worktree's first tab before its agent starts; the agent starts only if they succeed, and a failure shows a red `!` with the output right there. **teardown** runs before a worktree is removed (a failing teardown is reported but does not stop the removal). **run setup** in a workspace's menu runs the setup again. Saved in `config.json` under `projects`.

## 0.12.107

- `cornercase kill-server` no longer stops the server it runs in without asking. Typed in a terminal inside cornercase, it says what would stop, including that terminal, and asks `Stop it now? [y/N]`; without a terminal, such as from an agent's tool, it refuses unless you pass `--yes`. To stop another server from inside cornercase, set `CORNERCASE_SOCKET` to its socket. Outside cornercase nothing changes.

## 0.12.106

- **Merged pull requests in Stats.** Usage → Stats has a new row, `merged PRs`, with the pull requests and merge requests you opened that were merged, for the last 24 h, 7 days and in total since counting began. It reads them with your own `gh` (every GitHub account you are logged in to, including the ones that are not active, without switching) and `glab`, and counts only repositories that one of your open projects has as a remote, once each however many accounts or projects see them. A `+` after a number means some account could not be read, so the real number may be higher. The row is hidden when `gh` and `glab` are missing, logged out or too old, or when no project has a remote.
- It also shows in `cornercase stats` and its `--json` (`merged_pull_requests`), and goes on the shared card (link version 3) only when every account was read. Turn it off in **Settings → Worktrees → merged PRs in stats** (`merged_pull_requests`); `glab` in `config.json` names the GitLab CLI to run.

## 0.12.105

- **Collapse a workspace.** Click `▾` beside a workspace in the workspaces list to hide its tabs, and `▸` to show them again. Shells and agents keep running; clicking the rest of the row opens the workspace and expands it. Folds are saved with your session and shared with the tree.
- A collapsed workspace shows one icon for its agents, the most urgent first: orange `!`, red `!`, `●`, `✓`, `◐` (or the spinner) and `○`. In the tree, a collapsed workspace now shows working and idle agents too.

## 0.12.104

- Click a workspace's pull request number (`#485✗`) to see its pull request and checks, the same dialog as **pull request #485** in its menu. It works in the lists, the tree and the compact menu, and the number is underlined under the pointer.

## 0.12.103

- The Flows dialog draws the selected flow's diagram beside the list, so you see a flow's plan before opening it. A click selects a flow and a second click edits it, as before; the wheel over the diagram scrolls a tall one. In a narrow dialog, **diagram** shows it in place of the list and **list** brings the list back. A file that cannot be read says why instead of drawing a diagram.

## 0.12.102

- **Cursor CLI is now a full agent.** Tabs running `cursor-agent` show their model and how full the context is, whether the agent is working or finished, and its conversation comes back after a restart (`cursor-agent --resume <chat id>`, in the mode it ran in). `cornercase send --enter` confirms the prompt was taken, `read --last-message` and the search in sessions read its answers, and Stats counts its prompts, turns and time. Settings → Agents lists `cursor` with its modes (plan, ask, auto review, run everything).
- Cursor shows `!` when it needs you only with `/status-indicators` turned on in Cursor; without it a permission prompt shows as working. Cursor keeps no token counts on disk, so Stats has none for it.
- This was built from Cursor CLI's code and has not been checked against a live session: if its chat store looks different from what cornercase expects, the tab shows no model or context rather than a wrong one.
- A tab running a Node 24 program started through a launcher is named after the program instead of `MainThread`.

## 0.12.101

- **Search what was said.** The search has a second mode, **in sessions**, that looks in what your agents were told and answered (Claude Code, Codex, Gemini CLI, opencode and Grok Build) and in everything every pane printed, shells included, in every open project. Click the `❯` button at the right end of the search bar, or press `Tab`, to switch; with a prefix key, `f` `s` opens the search already there. Each result shows the matching line, who said it and `project › workspace › tab`. Choosing one goes to that pane and scrolls to the match, selected.
- It ignores case, runs in the background so typing stays responsive with long scrollbacks, leaves out panes being closed or removed, and lists at most 20 matches per pane and 300 in all.
- `cornercase search TEXT` finds the same matches from a shell, a script or an agent: one line per match with the pane's id, or JSON with `--json`. No match prints a header and exits 0.

## 0.12.100

- The Issues list offers ` start a flow ` beside ` start ` and ` schedule `, so a flow starts on the selected issue without opening it first. It reads the issue and asks where to run it when the tracker needs a project, then opens the same dialog as the issue's own button. A narrow window drops ` schedule ` first, then ` start a flow `, which the issue's page keeps.

## 0.12.99

- After about two weeks of use (days on which a window was open and an agent ran), a small card at the bottom right asks for a star on GitHub. **star on GitHub** copies the link and never asks again, **later** asks again in about three months, and **don't show again** stops it for good. It never appears while an agent is working or waiting for you, never takes the keys from your pane, and is skipped below 90 columns. Turn it off in **Settings → UI → star prompt**, or with `"star_prompt": false` in `config.json`. Nothing is sent anywhere.

## 0.12.98

- **Share a flow with a teammate.** In **Settings → Agents → flows**, **export** copies the selected flow's text to your clipboard, and **import** (or just pasting on the list) opens a flow your teammate sent you in the editor, unsaved, so you can read it before you save it. What the flow sets for its agents (variables and arguments, which run without asking) is shown in red, and agents you do not have installed are named.
- `cornercase flow export NAME > file.toml` and `cornercase flow import FILE` do the same from a shell, into yours or, with `--to project`, the project's flows. A flow that sets variables or arguments asks first (or needs `--yes` without a terminal). A name that is already taken is refused unless you pass `--replace` or `--name`.
- A flow file that cannot be read now says which line is wrong.

## 0.12.97

- **Flows** start a whole team of agents on an issue or a prompt. A flow is a saved team and the plan it follows: an orchestrator agent, and roles such as coder, reviewer, security and tester, each with its own agent, model and effort. The plan is a list of stages, which can work in parallel and go back when there are findings. Choose ` start a flow ` next to ` start ` in an issue, **start a flow…** in the workspaces' `+ New`, or `w s` with a prefix key. cornercase makes a worktree, opens a tab per role and starts every agent there, and the orchestrator runs the plan with cornercase's own commands, from the first message to the pull request.
- Four flows come built in (**Full issue**, **Cross review**, **Quick**, **Bug, test first**), with the agents you have installed. Change them to your liking, or make your own, in **Settings → Agents → flows**: stages, roles, agents, models, efforts and prompts, with the plan drawn beside them. **restore default** brings a built-in flow back. Yours are saved in `flows/` next to `config.json`, and a project's in its `.cornercase/flows/`.
- The new **Flow** panel draws the plan as boxes and arrows and lights it up as the work moves: the box of an agent at work, the arrow the work went along, the rounds of each loop. Click a box to go to that agent, or an arrow to read the last message sent along it. It opens when a flow starts, and from the workspace's menu (**show flow**), the icon bar or `w f`.
- Every agent of a flow runs without asking for permission, so nothing stops the team halfway. A project's flow that sets environment variables or arguments on its agents says so in red before it starts, and Claude Code's one-time consent to that mode is still yours to give.
- `cornercase flow list` and `cornercase flow run` start flows from scripts and agents, and `cornercase start` takes `--model`, `--mode` and `--effort`.
- opencode has two modes in **Settings → Agents**: plan, and auto (which skips its permission prompts).
- The workspaces' `+ New workspace` button is now `+ New`, with **new workspace** and **start a flow…**.
- Text fields with long prompts take line breaks, and wide characters (Chinese, Japanese, emoji) no longer put the cursor in the wrong place, in the TODO panel too.

## 0.12.96

- Schedule issues or prompts for later from the **schedule** button in Issues, the new **Queue** tab at the end of the Issues dialog, or `cornercase queue add`. Choose a clock time, a date, a delay such as `in 2h`, or the next Claude/Codex five-hour plan reset, and pick the agent, mode and destination: a project root, a workspace tab or a worktree. Clock times use your client's time zone, including remote terminals and browsers.
- Every due entry starts together, without moving your active pane. Queued starts submit the stored prompt automatically and always accept the agent's folder trust question, so they can run unattended; immediate starts keep your existing trust setting.
- The queue survives server restarts and keeps started entries so you can see what ran. On the **Queue** tab, edit, remove or start entries now, and clear the started history; a removal can be undone from its notice for a few seconds. Work more than ten minutes late is marked **missed** and waits for you. A closed destination or failed start shows its reason; interrupted starts ask you to check the workspace before retrying.
- `cornercase queue add --issue` takes an issue URL or key. A URL must point to the project's own repository, or to the Jira site or the Plane or Linear workspace you are connected to; a bare key such as `482` that more than one tracker could read asks for `--source`.

## 0.12.95

- cornercase can message you on Discord, as it does on Telegram: while you are away, an agent that needs you or finishes its turn sends you a direct message with its question and buttons to answer it, or what it wrote, and what you reply goes to that agent. `/status`, `/new`, `/away` and `/back` work there too, as slash commands: type `/` in the chat with the bot to pick one.
- To set it up, make an application in the Discord Developer Portal with **User Install** on, **Install Link** set to **None** and **Public Bot** off (so the app stays yours alone; cornercase tells you in Settings when it is not), paste its bot token in **Settings › Remote › Discord › bot**, then select **phone** and scan the code to add the app to your account. No code to type and no server to share: the bot writes to the app's owner. The guide is at usecornercase.dev, **On Discord**.
- Telegram and Discord can both be set up and away at the same time. `o` in the keys menu (now **away on chat apps**) and `cornercase away` turn away on or off on every one that is set up, and the **Remote** menu has an entry for each.

## 0.12.94

- No changes in the app. The Telegram bot's shared parts (the notices, replies, away, `/status` and `/new`) no longer depend on Telegram, so a second chat app can use them.

## 0.12.93

- GitLab is an issue source. The new **GitLab** tab of the issue browser lists the issues of the project your repository's remote points to, on gitlab.com or on your own GitLab server, and **start** works on one in its own worktree, on a branch named after its number (`482-returns-page-crashes`), so GitLab links the merge request from it to the issue and, with its automatic issue closing on, closes the issue when the merge request reaches the default branch. Connect it from the tab with your server's address (leave it empty for gitlab.com) and a personal access token with the `read_api` scope; both can be changed later in **Settings → Issues → GitLab**. A token in `GITLAB_TOKEN` takes precedence instead, and is changed outside cornercase, then `cornercase kill-server`.
- Shortcut and Plane no longer follow a redirect with your token: a server that answers with one is reported in the list, so the token is never sent to another address.

## 0.12.92

- A workspace whose branch has a pull request on GitHub shows its number at the end of its row, coloured by its checks: `#485✗` in red when one failed, `#483•` in yellow while they run, `#482✓` in green when they all passed. It turns purple once merged and is crossed out once closed. cornercase asks `gh` in the background, every 20 seconds while checks run and every minute otherwise.
- The workspace's menu (` ⋯ ` or right-click) has **pull request #485**, which lists every check. **copy link** copies the pull request's address, and **ask agent** hands the failed checks, with links to their logs, to the workspace's agent, for you to add a note. With a prefix key, `g p` opens it.
- It needs `gh` installed and logged in: **Settings → Worktrees → pull requests** says why when none show, and turns it off. `cornercase status` lists each workspace's pull request too.

## 0.12.91

- Agents that report their state with OSC 7501 now drive the status icons, spinner and notifications directly. Other recognised agents, including custom commands, get status indicators when they emit the protocol. Agents without it keep their existing status detection.
- A failed agent shows a red `!`, reports `failed` to scripts and sends a failure notification, including on Telegram while away.

## 0.12.90

- On Telegram, answering a question from its buttons now brings the agent's next question, with its own buttons, when it asks several in a row or shows another permission prompt right away. Before, only the first one came.

## 0.12.89

- The buttons at the bottom of the sidebar can become a column of icons on the left edge, like an editor's activity bar: turn on **Settings → UI → icon bar**. Hover an icon to see its name. The number of changed files, the TODO dot and the Remote dot sit at the corner of their icons, and the lists get the rows the buttons took. The icons need a Nerd Font, which Ghostty, kitty and WezTerm include. Off by default.

## 0.12.88

- Mark an agent as **pending review** when you want to check its work later: right-click its tab, its pane or its row in the agents section and pick **mark as pending review**, or press `m` in the keys menu. Its tab, workspace, project and group show a purple `●` that stays when you look at it, until you pick **mark as reviewed**, send the agent a new prompt or answer its question.
- Marked agents, and the `✓` of agents that finished while you were elsewhere, now come back after a restart or an update, with the agent's conversation.
- Scripts and agents can do the same with `cornercase mark` (`--reviewed` to take the mark off); `status`, `wait` and `events` show the state as `pending`.

## 0.12.87

- A working agent shows the still `◐` again, as before 0.12.84. The spinner is still there: choose it in **Settings → UI → working icon**, or set `"working_icon": "spinner"` in `config.json`.

## 0.12.86

- The stats heatmap always shows its 26 weeks: days without agent work are grey squares, also the ones before cornercase started counting, so a few days of work no longer look like loose squares.
- The shared stats card shows the same rows as the Stats tab: turns, time waiting for you, tokens in and tokens from cache join the ones it had. Links shared before keep opening, with the numbers they hold.

## 0.12.85

- Grok Build is followed like the other agents. A tab shows when it is working, when it needs you and when it has finished, plus the model and how full its context is, including after a turn that called the model more than once. The working icon spins, as it does for the other agents.
- After a restart, a Grok Build pane comes back with `grok --resume`.
- `send`, `read --last-message` and `wait` work with it. A prompt typed while it works waits. Pressing Enter again sends that prompt now and cancels the turn. `/` and `!` are local commands.

## 0.12.84

- An agent that is working shows a spinning `⠋` on its tab, in the tab bar and in the agents section. It steps through `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`, about ten times a second, and stops when the agent does. `!`, `✓` and `○` stay still.

## 0.12.83

- Keep working with your agents from Telegram when you leave the computer. Make a bot with @BotFather, paste its token in **Settings › Remote**, and scan the code shown under **phone** to pair your chat.
- Click **Remote**, at the bottom of the sidebar, then **continue on Telegram**, press `o` in the keys menu, or run `cornercase away`. While you are away, an agent that needs you sends you its question, with buttons for its options, and one that finishes sends you what it wrote. Reply to a message and your reply goes to that agent. It stays on until you turn it off the same way, or with `/back` from the chat.
- Remote access from your phone's browser moved to the same **Settings › Remote** tab, and **Remote** now opens a menu with both.
- From the chat, `/status` lists your agents, with buttons to write to one, see its screen or stop its turn, and `/new` starts an agent, in a new worktree if you like.

## 0.12.82

- No changes in the app. Each supported agent now has one reader for its conversation and activity.

## 0.12.81

- No changes in the app. The saved agent stats file can now hold any number of agents: a file with fewer or more is read instead of discarded.

## 0.12.80

- No changes in the app. Supported agents now share one identity, with each agent’s rules kept in its own folder.

## 0.12.79

- No changes in the app. Each supported agent's rules, readers, plan probes and test fake moved into its own folder.

## 0.12.78

- No changes in the app. The socket variable is read in one place, the code keeps one calendar and the base64 crate encodes what the clipboard and Jira need.

## 0.12.76

- No changes in the app. Code that nothing used was removed.

## 0.12.75

- No changes in the app. The source files moved into folders by domain.

## 0.12.74

- No changes in the app. The search, the Every project view and the saved session build their data outside App.

## 0.12.73

- No changes in the app. Projects, workspaces, tabs and panes are found by id in one place.

## 0.12.72

- No changes in the app. Each overlay's view, submission and mouse handling run through their own methods.

## 0.12.71

- No changes in the app. It keeps one side panel at a time.

## 0.12.70

- No changes in the app. It keeps one drag at a time.

## 0.12.69

- No changes in the app. Its state is grouped by concern.

## 0.12.68

- No changes in the app. Background job answers are grouped by domain.

## 0.12.67

- No changes in the app. Background jobs start through one helper.

## 0.12.66

- No changes in the app. The issues browser's code is split into files by concern.

## 0.12.65

- No changes in the app. The settings model is split into files by concern: choosing a row, submitting a pick or an edit, the Issues page, keys and row texts.

## 0.12.64

- No changes in the app. The issues dialog's view and hit testing now live with the app, and its browser takes sizes and hits instead of UI types.

## 0.12.63

- No changes in the app. The ssh window and the client no longer import each other.

## 0.12.61

- No changes in the app. The terminal and the browser access no longer import the app: they send their own events, and the app builds the environment of every shell.

## 0.12.60

- No changes in the app. The settings dialog's view is now built in app/settings_dialog.rs instead of in the settings module.

## 0.12.56

- No changes in the app. Session and config types now belong to their models instead of the UI, and group preset and saved-icon rules live with the groups.

## 0.12.55

- No changes in the app. The plan usage dialog's view is now built in app/usage_dialog.rs instead of in the usage module.

## 0.12.54

- The model, context and last message of a Gemini CLI tab no longer disappear for a moment when Gemini starts a process. The same goes for opencode.

## 0.12.53

- No changes in the app. The code of cli.rs and client.rs moved into files of their own.

## 0.12.52

- No changes in the app. The code that answers commands for scripts and agents moved from app/control.rs into one file per family of requests.

## 0.12.51

- No changes in the app. Helpers that several parts share (the version, file locations, times, saving files, cutting text, lists, HTTP) moved into small modules of their own.

## 0.12.50

- No changes in the app. The tests of changes, context, files, graphics, issues, todo, usage and web moved into files of their own.

## 0.12.49

- No changes in the app. The code that draws the screen moved from ui.rs into one file per part of it.

## 0.12.48

- No changes in the app. The tests of the modules at the top of src moved into files of their own.

## 0.12.47

- No changes in the app. The code that draws the screen moved from ui.rs into one file per part of it.

## 0.12.46

- Switching browser access off and on quickly no longer fails with "port is taken" while a command that just started still holds the port. Tests that failed now and then on a slow machine wait for what they check.

## 0.12.45

- No changes in the app. Its largest source file, app.rs, is now one file per concern.

## 0.12.44

- No changes in the app. The tests that count agent work moved into their files' test modules.

## 0.12.43

- No changes in the app. The tests of the app, ui, server, client and cli trees moved into files of their own.

## 0.12.39

- No changes in the app. The tests of app.rs and ui.rs moved into files of their own.

## 0.12.38

- No changes in the app. The app tests share their helpers, and new tests pin what session.json and config.json look like.

## 0.12.37

- Open cornercase from your phone. Turn on **remote access** in Settings › UI, click the new **Remote** button at the right of the Usage row, and scan the QR code with your phone: the same session opens in its browser, in the compact layout, over [Tailscale](https://tailscale.com), so nothing is published on the internet. Swipe to scroll, tap to click; the screen makes room for the keyboard, and the page reconnects by itself when the connection drops. Only the browsers you pair with a code (once, valid ten minutes) and only your Tailscale account can open it, and Settings › UI forgets them all in one go. The button shows a green dot while a browser is attached. You need Tailscale on the computer and on the phone, with HTTPS certificates turned on for your tailnet; the docs page *From your phone* walks through it.

## 0.12.36

- Usage now opens on Stats: see your agents' work over 24 hours, seven days and all time, with parallelism, prompts, turns, time waiting for you, token kinds and a purple heatmap. Counts stay local and include only agents running inside cornercase.
- Run `cornercase stats`, `--json` or `--share`, including with the server stopped. Share copies a link to a card made in your browser that you can download as a PNG; plan limits remain on the Limits tab.

## 0.12.35

- The **TODO** button shows a grey dot, ` TODO ● ` (or ` ☐ ● ` in the compact layout's top bar), while at least one item is left to do, so a closed list no longer looks the same with ten items as with none. The dot carries no number and goes away once every item is done or the list is empty. Turn it off in **Settings → UI → TODO dot** (`todo_dot` in `config.json`).

## 0.12.34

- In Ghostty (1.0 or later), kitty (0.31 or later) and foot (1.12 or later), the mouse pointer turns into a resize arrow over the borders you can drag: ↔ on the borders between columns and between panes side by side, ↕ on the line between stacked lists, the line above the agents section and between panes one above the other. It stays while you drag and goes back to normal when you let go, when a dialog opens and when the window quits. Other terminals, and cornercase inside tmux, screen or Zellij, keep their usual pointer.
- `Esc` now ends a column or divider drag where it is, instead of reaching the program in the pane. The prefix key ends it too as it opens the keys menu.

## 0.12.33

- No changes in the app. A test that fails no longer leaves a fake agent running, which kept piped test runs from ending.

## 0.12.31

- Scroll back through a pane's output with the mouse wheel, over a shell or any program that doesn't use the mouse. The wheel scrolls the pane under the pointer without making it active, and ` ↓ n more ` at the bottom right says how far up you are; new output doesn't move what you are reading. Click it, type or paste to get back to the bottom. You can select and copy text up there too. In `less`, `man` and git's pager, the wheel scrolls the page.
- Each pane now keeps its last 10 MB of output, as Ghostty does: about 14,000 lines at 80 columns. It kept far fewer lines than the 5,000 it was meant to (about 600), so `cornercase read --lines` reaches much further back too.

## 0.12.30

- Restarting cornercase (after an update, from Settings, or with `cornercase restart` or `cornercase update --yes`) no longer flashes the shell you started it from and a blank screen: the window keeps showing your session until it comes back. The first restart into this version still flashes once, since the old version does it.

## 0.12.29

- The Changes panel's button now reads **expand all** and **collapse all** (it said **unfold all** and **fold all**), the words other review tools use for it. The settings note on counts says *collapsed group* too.

## 0.12.28

- `Esc` now closes the changes, files and TODO panels, as their `×` does. A panel field with text clears first, so `Esc` `Esc` clears the search, filter or TODO text and then closes the panel. While a panel is open, that `Esc` no longer reaches your pane; in the compact layout it used to reach a pane hidden behind the panel, where it could interrupt an agent unseen. Press `Esc` again once the panel is closed to reach your program.

## 0.12.27

- Fix windows that stop accepting keys and clicks after startup, including over SSH. The smaller terminal query avoids dropped replies, late replies stay out of your shell or agent prompt, and malformed input no longer disables the window's terminal modes. A lost terminal now detaches cleanly while its shells keep running.

## 0.12.26

- Deleting a group that holds projects now asks what to do with them: **keep projects** leaves them open without a group, as before, and **close projects** closes them along with the group, stopping their shells, instead of closing them one by one afterwards. Folders and worktrees stay on disk. `Enter` still keeps the projects.

## 0.12.25

- Review uncommitted changes across every project in the Changes panel, grouped by project and workspace. Files start folded and load their diff when opened; filters, viewed marks and hunk actions work across the collection.
- Keep your chosen Changes scope across sessions. Background scans visit one workspace at a time and read patches only for unfolded files.

## 0.12.24

- New setting, **keep awake** (Settings → Agents, off by default): while an agent is working, the computer no longer goes to sleep on its own, so a long refactor or test run started before you walk away is finished when you come back. It lets the computer sleep again 30 seconds after the last agent stops working; an agent waiting for you, or one whose turn is over while a shell it started in the background still runs, does not keep it awake. The display still turns off and the screen still locks, and closing the lid still sleeps. It uses `caffeinate` on macOS and `gnome-session-inhibit` or `systemd-inhibit` on Linux; the row says whether the computer is being kept awake now, or why it can't be on this machine. `cornercase status --json` shows it as `keep_awake`.

## 0.12.23

- Gemini CLI tabs now show working, waiting and finished status, notifications, model and context use, and resume their conversations after a restart in the same mode. The status needs Gemini's dynamic window title (on by default). When two Gemini CLI instances run in the same folder with the same Gemini home, cornercase cannot tell their conversations apart, so neither tab shows its model and context, resumes, or answers `read --last-message`; their status icons still work.
- Scripts can wait for Gemini, follow its events, confirm submitted prompts and read its last message. Local slash commands and shell input return after Enter without a prompt confirmation.
- Gemini CLI has a built-in plan mode.

## 0.12.22

- A new **Plane** tab in the issues browser reads work items from Plane (plane.so), on Plane Cloud or a self-hosted server, and starts an agent on one like on any other tracker's issue. Connect it from the tab: type your workspace (the part after `app.plane.so/`, such as `acme`), then paste an API key from **Profile settings → Personal access tokens**; `PLANE_API_KEY` works too. The list shows the work items that are not done, newest first, and **people** filters them by assignee and creator, with *me* or any member. A work item's description and comments are read as Markdown, and its branch is named after its key, such as `ENG-42-fix-login`.
- **Settings → Issues → Plane** has the workspace, the URL of a self-hosted server (empty is Plane Cloud), a filter and the API key. The filter takes query parameters, such as `priority=high&label_id=…`, added to what the list asks for. Lists saved before this version get the Plane tab once; hide it in **Sources shown**.

## 0.12.21

- Click a file path in a pane to read it in the files panel even when it is outside the workspace, such as `/tmp/report.md`, a plan in `~/.claude/plans/` or a file in another project or worktree. Paths beginning with `~/` now expand to your home folder. Outside files show their absolute path, which **open**, **ask agent** and **copy** use too; they have no git marks. **`‹`** returns to the tree or your search results, and closing and reopening the panel keeps the file.

## 0.12.20

- `cornercase read --last-message` reads several agents in one call: repeat `--pane` or `--tab` to get each message under a header with its pane, agent, whether its turn is over and when it was written. `--json` puts their answers in a `panes` list. A pane without a message gets its own error, the others are still read, and the command exits 1 once it has read them all. Reading one agent keeps the same output as before.

## 0.12.19

- The files panel shows images. A click on a PNG, JPEG, GIF, WebP, BMP or ICO file shows the picture itself, drawn by your terminal, with its format, size in pixels and file size above it; ` ask agent ` and ` copy ` take its path. Ghostty and kitty show it with kitty graphics, iTerm2, WezTerm and Warp with iTerm2's inline images, and foot, Konsole and xterm (started as a VT340) with sixel; inside tmux, Ghostty and kitty need `set -g allow-passthrough on`, and a tmux built with sixel draws sixel pictures itself, with no setting. A terminal that cannot show images gets, where the picture would be, a line saying why and what to do about it. Every window attached to the server gets what its own terminal can show, in its own size, and an image an agent rewrites shows again as it changes. `CORNERCASE_IMAGES=kitty`, `iterm`, `sixel` or `off`, set where you start cornercase, picks for a terminal cornercase does not recognise.
- `cornercase remote` no longer loses its window when the link to the other machine is slow while a large frame, such as an image, is on its way.

## 0.12.18

- `cornercase restart --when-idle` and `cornercase update --when-idle` restart the server only once no agent is working, so none loses a turn in the middle of a tool call or a build. Idle, done and waiting for you count as stopped, and so does a Claude Code agent whose turn is over while a shell it started in the background still runs. The server restarts in the same moment it sees that, so no agent starts a new turn in between. Meanwhile every window shows `restart pending until 2 agents end their turn` in its corner, with a **cancel** button. `--timeout` gives up after that many seconds and keeps the server running, as does stopping the command. `update --when-idle` installs the release at once and restarts on it once the agents are done.

## 0.12.17

- `cornercase send` no longer answers Claude Code's feedback survey. While Claude Code shows `How is Claude doing this session? (optional)` with `1: Bad  2: Fine  3: Good  0: Dismiss` above its input box, a digit sent alone, such as `send --enter 2` answering an agent's numbered question, rated the session instead and the prompt was lost. `send` now refuses while the survey shows and says how to dismiss it, `cornercase keys --pane N 0`; `--force` sends anyway. `cornercase status` marks such a pane `(survey open)` (`survey` in `--json`, and a new last column of `status --panes`).

## 0.12.16

- `cornercase status --panes` lists every pane on a line of its own, for scripts: the ids of the pane, its tab, workspace and project, what runs in it and what its agent is doing, the workspace's branch and the pane's folder, in columns separated by tabs under a header line. `--panes --json` gives the same rows as JSON, in one flat list. A script or an agent coordinating others no longer has to walk the tree of `status --json` to find a pane by its agent, status or branch. `status` and `status --json` stay as they were.
- `cornercase status` no longer ends with a panic message when what reads its output stops early, as `head` does.

## 0.12.15

- A click outside a dialog now closes it, as its cancel button would: settings, issues, usage, the folder picker, the update and restart dialogs, confirmations and forms, like right-click menus and the search already did. A dialog that is busy, such as one creating a worktree or installing an update, stays open until it is done.

## 0.12.14

- Tabs without an agent now show an icon before their name too, so every tab's name starts in the same column: a grey `▸` while a program runs in the tab (a dev server, a build, an editor) and a grey `›` while the shell waits at its prompt. They never light up the workspace or project rows.
- With **settings → UI → memory** on, every tab shows how much memory it uses, not only agent tabs: a shell tab running `yarn dev` gets `412 MB` on a second line. A split tab counts every pane, so a shell next to an agent now counts too.

## 0.12.13

- Nothing changes in the app. A test that checks how cornercase tells two opencode in one folder apart failed now and then on macOS; it now runs a fake opencode that cannot be mistaken for a second one.

## 0.12.12

- `cornercase read --last-message` prints the last message the coding agent in a pane wrote, as plain text. It comes from the agent's own record (Claude Code's transcript, Codex's rollout, opencode's database) rather than the screen, so it is whole even once it scrolled off, and free of the input box, the status lines and Claude Code's grey suggestions. `--json` adds when it was written and whether the agent's turn is over. An agent that starts others can now read their answers directly, instead of asking each one to write its report to a file.

## 0.12.11

- `cornercase send --enter` now makes sure the prompt was submitted: for Claude Code, Codex and opencode it returns once the agent has recorded the prompt in its own history, and fails with `not confirmed: the prompt may not have been submitted` when it records nothing, instead of reporting success for a prompt that went nowhere. A Codex that is working keeps a prompt until its next step, so `send` returns then; `--timeout` now works without `--wait` to give up sooner.
- `cornercase send` refuses a Claude Code agent that shows a dialog, a panel or its `!` shell mode instead of its input box, such as the details of a background shell, where the text could stop the shell and the Enter would just close the panel. `--force` sends anyway. `cornercase status` shows such an agent as `(dialog open)`, and `"dialog": true` in `--json`.

## 0.12.9

- The sidebar, the panels and the dialogs start their labels and titles with a capital letter, so they read as names: **Projects**, **Workspaces**, **+ New workspace**, **+ Tab**, **Issues**, **Changes**, **Files**, **TODO**, **Settings**, **Usage**, **Quit**, the changes panel's **Uncommitted**, **Commits** and **All**, and dialog titles such as **New workspace** or **Remove workspace**. Menu entries and the buttons inside dialogs stay as they were.

## 0.12.8

- `cornercase events` follows what happens as it happens, for scripts and agents that coordinate other agents: it prints a line when an agent starts working, waits for an answer, is left with a background shell, finishes or goes idle, when the program in a pane ends, and when a project, workspace, tab or pane opens or closes. `--pane` keeps only some panes and stops once they have all closed, and `--json` prints one JSON object per line, with the ids, the old and new state and the time. Without `--pane` it keeps running until the server stops, so a script can react to each change instead of polling `cornercase status`.

## 0.12.7

- `cornercase wait` can watch several panes at once: repeat `--pane` or `--tab` and add `--any` to return as soon as one of them meets the condition, or `--all` to return once every one has. It prints one line per pane, its id and how it ended (`15 idle`), and `--json` gives the same as a list. A pane that closes meanwhile ends as `closed` instead of failing the wait. An agent coordinating others no longer needs one background wait per agent.

## 0.12.6

- Commands for scripts and agents can name a workspace by its branch: wherever they take `--workspace ID` (`new-tab`, `close`, `rename`, `focus`), `--worktree BRANCH` picks the workspace on that branch in the current project, the way `start --worktree` already did. So `cornercase close --worktree feat/x --remove-worktree` takes down a worktree an agent started, without looking its id up in `cornercase status`. A branch no workspace is on, or one several are on, exits with status 2 and lists the workspaces to pick from.

## 0.12.5

- Scripts and orchestrating agents can now tell when a Claude Code agent's turn is over but a command it started in the background (a test watcher, a dev server) still runs. The tab keeps showing it as working, as before, since Claude wakes up when that command ends, but `cornercase status` now says `working (background shell)` (`"background_shell": true` in `--json`), and `cornercase wait --until turn-over` returns as soon as the turn is over, printing `shell` in that case. `start --wait` and `send --wait` take the same `--until`. A plain `wait` that times out on such an agent now says so.

## 0.12.4

- Keyboard shortcuts, if you want them: pick a prefix key in **Settings → UI → prefix key** (press the combination you want, such as `Ctrl+]`). Pressing it opens a small menu at the bottom of the screen listing what each next key does: `n` and `p` switch tabs, `]` and `[` workspaces, `}` and `{` projects, the arrows move between panes, `a` jumps to the next agent that needs you, `c` opens a tab, `|` and `-` split, `f f` finds a file by name and `f w` searches the text in your files, `g d` opens the changes, and more. Nothing to memorise: the menu is on screen, and a click on an entry works too. Press the prefix twice to send it to the program in the pane. It is off by default, so every key still goes to your programs until you turn it on.

## 0.12.3

- opencode tabs now show what opencode is doing, like Claude Code and Codex: `◐` while it works, `✓` when it finished in a tab you weren't looking at, with a toast and a desktop notification, and `○` while it waits for your next message. They also show the model and how full the context is, such as `DeepSeek V4 Pro · 12%`, the memory they use when that setting is on, and they appear in the agents section. opencode doesn't save its permission prompts and questions anywhere, so while it waits for you the tab keeps showing `◐` instead of `!`. With two opencode in the same folder, neither shows its status, model or context until one of them exits.

## 0.12.2

- Claude Code and Codex now come back in their conversations after `cornercase kill-server`, a reboot or the restart after an update: each pane that ran one types `claude --resume <id>` or `codex resume <id>` into its new shell, in the mode the agent was running in. The agent opens idle with the conversation on screen, waiting for you. Turn it off in **Settings → Agents → resume conversations**. Before restarting, cornercase now says how many conversations will resume.

## 0.12.1

- Homebrew installs now update with `brew update && brew upgrade cornercase`, the command the update dialog copies and `cornercase update` prints. `brew upgrade` alone often missed a new release, since Homebrew refreshes its taps only once a day.

## 0.12.0

- Bring your VS Code workspaces along: `.code-workspace` files now show up in the folder picker (**`+ new`** → **open project**), and opening one turns it into a group named after the file, with each of its folders as a project. Folders you already had open move into the group, and folders that no longer exist are skipped. Importing the same file again adds the folders that are new.
- Right-click a group, or click its `⋯`, and choose **add project** to open a folder straight into that group. The picker starts next to the group's projects.

## 0.11.16

- Tabs can move out of the sidebar into a bar above the terminal, like an editor's: set **Settings → UI → tabs** to *top*. Only the active workspace's tabs show there, each with its status (`!`, `✓`, `◐`, `○`), and the sidebar keeps groups, projects and workspaces, so more of them fit; in the tree it ends at the workspaces. A grey line under the tabs shows the model, context and memory of the pane you are in. Click a tab to show it, `⋯` and `×` on hover open its menu and close it, `+` opens a shell, drag a tab sideways to reorder it, and `‹` `›` or the wheel scroll the tabs when they don't fit. The default stays *sidebar*, and below 90 columns the compact menu lists the tabs as before.

## 0.11.15

- Keep your agents on another machine and the window on your laptop: `cornercase remote devbox` attaches to the cornercase server on `devbox` over your own `ssh` (your config, keys and jump hosts apply), starting it there if needed. Keys, the mouse, your colours, copying and desktop notifications go through your local terminal. When the connection drops, after the laptop slept or the Wi-Fi changed, the window stays, says it is reconnecting and comes back by itself, with every shell still running there; `Esc` gives up. Both machines need the same version of cornercase, and it tells you which one to update when they differ.
- Answering `y` when cornercase offers to restart a server from another build no longer leaves the window hanging blank now and then.

## 0.11.14

- A split tab keeps the name of its first pane, the top-left one, instead of changing every time you click another pane, and its row ends with a grey `+n` saying how many other panes it holds. A long name is cut before the count is.
## 0.11.13

- The server now keeps a log of what it does, so when something goes wrong there is a trail to follow: windows attaching, commands from scripts and their answers, tabs and panes opening and closing, each step of starting an agent, every change of an agent's status, dialogs opening, git runs and issue lists that failed or took long, and every error. It never holds what you type, paste or see in a pane, nor tokens. `cornercase logs` prints the end of it (`--follow` keeps printing, `--path` says where it is).
- The log moved to `~/.local/state/cornercase/server.log`, next to your session, so it survives a logout or reboot. Past 8 MiB it moves to `server.log.1` and starts over. Restart the server with `CORNERCASE_LOG=debug` to log every click and key name it handled too.

## 0.11.12

- Every project, group, workspace and tab row has a `⋯` button next to its `×`, shown while you hover the row (always, in the compact layout). It opens the same menu as a right-click: rename, move to group, icon and colour, delete group.
- **+ new group** creates the group as soon as you name it, with its own icon and colour: the first eight groups each get a different one, starting with a blue `●`. Change them later from the group's `⋯` or right-click menu, **icon and colour**.
- The button at the end of the projects list now reads `+ new`, since it opens a project or creates a group.
- Restart cornercase from **settings → restart**, or with `cornercase restart` in a shell. Like after an update, it first lists what is running in your terminals, then brings your projects, workspaces, tabs and splits back with new shells.
- **Settings → UI → counts** hides the number of workspaces after each project, and of projects after a folded group. The settings tab called TUI is now UI.
- The TODO item you are editing keeps its `×`, so you can delete it without leaving the field first. Undo brings it back with what you typed.

## 0.11.11

- Removing a worktree that is locked no longer stops its programs and then fails with git's "cannot remove a locked working tree". The dialog says it is locked and why, and when the lock names a process, whether it still runs: Claude Code locks the worktrees it creates, and a restart that ends its session leaves the lock behind. **unlock and remove** unlocks and removes it. `cornercase close --remove-worktree` refuses a locked worktree before anything stops and says how to unlock it.

## 0.11.10

- An agents section for the sidebar: every Claude Code and Codex running in any project, one row each, with its status (`!` waiting for you, `✓` done, `◐` working, `○` idle), its project and workspace, and its model and how full its context is. Click a row to jump straight to that agent, whatever project you're in. Turn it on in **Settings → TUI → agents section**. It sits at the bottom of the sidebar in every layout, and you can drag the line above it to make it taller or shorter. On a narrow terminal it's a third menu: ` agents › ` in the projects menu.

## 0.11.9

- Move a pane within its tab by dragging it with the right button onto another pane: near an edge it goes to that side, in the middle the two swap. The part it would take is tinted while you drag, the programs keep running, and `Esc` cancels. Two panes side by side become one above the other by dropping one on the other's bottom edge. A right-click without moving still opens the pane menu, now on release.

## 0.11.8

- Clicking the checkbox of a TODO item while you edit its text now checks it, keeping what you typed. Before, the click only moved the cursor, and you had to leave the field first.

## 0.11.7

- Searching file names in the files panel puts the file you name first: `workspace-session` now lists `workspace-session.ts` before `workspace-session-handler.ts`, even when the longer name sits in a shallower folder. Between two equally good matches the shorter file name wins.

## 0.11.6

- When an agent cornercase starts asks whether you trust the folder, you now answer it yourself, and the issue's prompt waits until you have. Saying yes lets the repository's own agent settings, hooks and MCP servers run, so it is your call. Before, cornercase said yes for you, and if you had turned that off, it typed the prompt into the question. **Settings → Agents → trust prompts** still answers for you; it starts off once after this update, even if you had it on.
- Removing a worktree no longer holds the dialog open while its folder is deleted. The dialog says right away when the worktree has changes that are not committed, and **remove** closes it at once: the workspace's row shows `removing…` until git is done, then goes with a `removed …` message, or comes back with git's reason. You can remove several at once and keep working meanwhile.
- Split panes never shrink to nothing. Dragging a divider stops where a pane on either side, panes split inside it included, would get smaller than 10 columns or 3 rows, and a smaller terminal shrinks them down to that. When even that doesn't fit, as when you attach from a phone, the tab shows only its active pane until there is room again.

## 0.11.5

- A files panel: ` files `, under ` issues ` (` ▤ ` in the narrow bar), opens the active workspace's files beside the pane, folders first, leaving out what git ignores. Click a folder to open it and a file to read it, coloured for about 60 languages; the rest borrow the colours of a close relative.
- What changed shows as in the changes panel, following its tab: changed files get their letter and colour in the tree and folders holding changes a dot. In a file the margin marks new lines in green, changed ones in blue and deleted ones in red; click a mark to see the old lines.
- A search bar at the top of the panel finds text in every file of the workspace, grouped by file with the match lit; with nothing typed the panel shows all the files. The ` ▤ ` next to it switches to file names, found by a few letters of their path (`ptyhand` finds `src/relay/pty-handler.ts`). Arrow keys pick a result and Enter opens it; a text match opens the file at its line with the text lit.
- Click a path in a pane, such as one Claude Code or Codex prints, `git status` lists or a compiler error points at, and the file opens in the panel at its lines (`src/app.rs:120-140`), selected. A path under the pointer is underlined when it can be opened. In Claude Code a drag that starts on a path still selects text there.
- Click a line, or drag over several, then ` ask agent ` hands `path:12-30` to the workspace's agent, ` copy ` copies them and ` open ` opens your editor there. An open file follows its edits, so you can watch an agent write it.

## 0.11.4

- Before cornercase restarts, after an update or when a new build finds an old server, it now says what will stop: how many agents are working or waiting for you, and which other programs run in which project. Nothing running? It says so. The update dialog has a **later** button, `cornercase update --yes` prints what it stopped, and so does `cornercase kill-server`.
- cornercase uses less CPU while agents print in tabs you are not looking at: their output no longer redraws the screen, and a tab printing without pause is drawn at most about 60 times a second.

## 0.11.3

- A shell that can't start while your session is restored, for example in a folder you can no longer enter, no longer cuts the restore short and loses the rest: every other project, workspace and tab comes back, a message names the projects that lost a tab, and `server.log` says which folder failed and why. If no shell could start at all, one opens in the folder you started cornercase from. The session as it was saved is kept in `session.json.bak`.
- Starting an agent on an issue no longer types the prompt too early when the agent is slow to start, on a busy machine or the first run after an update, for example. cornercase used to paste it before the agent had asked whether you trust the folder, and the prompt became the answer. It now waits until the agent has drawn something.

## 0.11.2

- A new look. Dialogs have rounded corners and dim the rest of the screen while they are open, their buttons look like buttons, and the selected row in a list is marked with a bar on its left instead of a bright cyan fill.
- In the sidebar, tabs hang from their workspace on thin tree lines, the bar that marks the active row sits on the left edge and covers the whole row, and borders and separators are quieter.
- The usage bars are thin lines, and TODO items have round boxes that turn into a green check when done.
- A workspace without tabs says so in the middle of the pane, and with no project open the pane shows the cornercase logo and how to open a folder.

## 0.11.1

- With **memory** on, an agent tab now shows the memory its agent really uses: on macOS the figure Activity Monitor shows, on Linux each process's private memory, including what was swapped out. Code that several processes share, such as the agent's own program, used to be counted again for every process, so the figure was about twice what the agent costs; a fresh Claude Code tab now shows about 200 MB instead of 440 MB.

## 0.11.0

- Jira: the issue browser has a **Jira** tab for Jira Cloud. Open it, type your site (`acme.atlassian.net`, or just `acme`), your email and an API token from id.atlassian.com, and its issues show up next to GitHub, Shortcut and Linear: read them (descriptions and comments are turned into Markdown), filter them by assignee or reporter, and press **start** to put an agent on one in a worktree on a `SHOP-77-…` branch.
- **settings → Issues → Jira** holds the site, the email and the token, plus an optional **Jira filter**: a JQL condition such as `project = SHOP` for when your site has more than you want to see. `JIRA_API_TOKEN` in the environment works like the other trackers' variables.
- If you hid some issue tabs before, the Jira tab is added at the end of your list once; hide it in settings if you don't use Jira.
- Issues from different trackers are now sorted correctly in the **All** tab when their times come with a time zone.

## 0.10.0

- cornercase can now be driven from the command line, by your scripts, git hooks and coding agents. `cornercase status` lists your projects, workspaces, tabs and panes with their ids; `open`, `new-workspace` (with `--worktree` for a git worktree), `new-tab` and `split` make them, typing a command if you give one; `start` starts an agent in a new tab or its own worktree and hands it a prompt; `send` and `keys` type into a pane, `read` prints its screen or its last lines, and `wait` waits until an agent stops working or needs you, a program ends, a line shows up or the output stops. `close`, `rename`, `focus`, `notify` and `todo` do what their buttons do. `cornercase --help` explains each one, and `--json` prints the answers as JSON.
- So an agent in one tab can coordinate others: start them in their own worktrees, wait until they finish or ask something, read what they wrote and send the next step. Teach your agents with the skill: `npx skills add usecornercase/cornercase-terminal --skill cornercase -g`, or `cornercase skill` to print it.
- These commands never move what your window shows, unless you ask with `focus` or `--focus`. Run inside a pane, a command acts on that pane: every shell now has `CORNERCASE_PANE` set to its pane's id.
- `cornercase --help` and `cornercase COMMAND --help` now describe every command, and a mistake in how a command is called exits with status 2.
- A server started before this update answers these commands with "too old": restart it once (cornercase offers to when you open it).
- Pasting a long text into a pane whose program isn't reading it, such as one waiting in `sleep`, no longer freezes cornercase until the program reads.

## 0.9.2

- In the compact layout (below 90 columns, as on a phone over SSH), every group, project, workspace and tab row now shows its `×` all the time, dimmed, instead of only on hover, which touch screens don't have.
- Because it is easy to tap by accident there, closing a tab or a workspace in the compact layout asks first, as closing a project always does. The wide layout is unchanged.

## 0.9.1

- Most bugs in cornercase no longer take your shells and agents down with them. Until now, when the server hit a bug (a panic), it stopped, and every terminal and coding agent running in it went too. Now cornercase drops only what it was doing at that moment (a dialog or menu you had open may close), says `cornercase hit a bug, see server.log` for a few seconds and carries on.
- `server.log` gets where the bug happened, with a backtrace. Please add it when you [open an issue](https://github.com/usecornercase/cornercase-terminal/issues).
- A dialog waiting for something running in the background (creating or removing a worktree, installing an update, checking a token, starting an issue) no longer stays busy forever when that hits a bug: it shows the error, and you can close it or try again.

## 0.9.0

- cornercase now starts with one column on the left, the projects on top and the active project's workspaces under them, so your panes get the width the workspaces column used to take. Drag the line between the two lists to share the height. If you prefer the three columns, pick **settings → TUI → sidebar → side_by_side**; a `config.json` that already names `side_by_side` keeps it.
- A new sidebar layout, **tree**, shows one list with your groups, every project, their workspaces and their tabs, so a tab in another project is one click away. Click `▾` to fold a project or a workspace and `▸` to open it again; a folded row shows `!` or `✓` when something inside needs you. Each project ends with `+ new workspace` and each workspace with `+ tab`, and rows drag to reorder as before. With **memory** on, the tree measures the tabs of every open workspace, not only the active project's. Below 90 columns the compact menu stays as it was.
- Grey text, such as titles, the buttons at the bottom, the search field and the tree's arrows, no longer disappears in themes whose *bright black* is close to the background, such as Warp's Adeberry or Solarized Dark. cornercase then uses a grey that shows on any background, and keeps your theme's own where it reads well.
- What you fold is saved with your session. The first time, only the project you were on stays open. The session file gets a new format for this, so going back to an older cornercase afterwards starts with an empty session.

## 0.8.0

- A TODO list: click **`todo`** under `changes` (or `☐` in the compact bar) to open it in the column right of your panes. Add items with **`+ new todo`**, click an item's text to edit it (with a cursor you move with the arrows), click `[ ]` to check it off and drag items to reorder them. Done items sink to the bottom, struck through, and **`clear done`** removes them.
- Deleting asks nothing: the message that says what went has an **`undo`** button for a few seconds.
- The list is the same in every project and is kept in `todos.json` next to your session.

## 0.7.2

- A tab no longer gets stuck as `?` after you close it, or after its shell exits, while a process it started keeps running in the background. It happened when a program detached itself from the shell, such as Neovim's server outliving its window when the tab closed under it, and the tab could not be closed again. Now the tab goes as soon as its shell ends, as in tmux.

## 0.7.1

- cornercase now looks for a new version every hour instead of once a day, so a release reaches you the same morning. It is still one small request to GitHub (plus the changelog once a new version is out), and **settings → TUI → check for updates** still turns it off.
- The update dialog now shows what changed in every version since yours, newest first, so if a second release comes out before you update, you also see what the first one brought.

## 0.7.0

- A new setting, **settings → TUI → memory**, shows how much memory each Claude Code and Codex tab uses at the end of the line under its name: `Opus 5.5 · 23% · 1.2 GB`. It counts the agent and everything it started (MCP servers, language servers, background commands), as `ps` does, so take it as a guide to which agent is growing. It is off by default; while on, the tabs of the project on screen are measured every 2 seconds.
- The model and the context on that line are now separate settings, **model** and **context**, so you can show only `Opus 5.5`, only `23%`, or neither. The `context_line` key of 0.6.0 becomes `context` in `config.json`; if you had turned it off, the model stays hidden too.

## 0.6.1

- The **`usage`** dialog now shows your Codex plan too, under Claude Code's: the five-hour session and the week, how much of each you've used and when it resets, plus your credits when you have some. It asks Codex itself (`codex app-server`), so the numbers are live, cost no tokens and cornercase never reads your login.
- Only the agents you have installed get a section (with neither installed, both show and say why they couldn't run), and a Codex you haven't signed in to just says `not signed in · run codex login`. If an agent isn't on the server's `PATH`, tell cornercase where it is with `agent_commands`.

## 0.6.0

- A new setting, **settings → TUI → context line**, hides the line under Claude Code and Codex tabs that shows their model and how full their context is, so every tab takes one row. It is on by default.

## 0.5.2

- Codex tabs now show what Codex is doing, like Claude Code tabs: `◐` while it works, `!` when it waits for your approval, `✓` when it finished while you were in another tab, `○` while it waits for your next message. `!` and `✓` also show on the workspace, project and collapsed group rows, and on the compact `≡`.
- Codex in a tab you aren't looking at now notifies you too, with the same toast and desktop notification as Claude Code: `codex needs you in shop › main` or `codex finished in shop › main`. With Claude Code and Codex in the same workspace, each gets its own notice, named after the agent.
- Nothing to set up: cornercase reads the title Codex gives the terminal and the session file it already follows for the context line. If you take the activity out of Codex's terminal title (`/title`), the tab still shows working and finished, but not `!`.

## 0.5.1

- Filter the changes panel by path: click **`⌕`** next to its `×` and type. A piece of a path (`order`) or a pattern like in `.gitignore` (`*.test.js`, `src/api/**`) keeps only the files that match, `!` leaves files out (`!*.snap !*.lock`), and the summary says how many are left (`3 of 31 files`). `Enter` keeps the filter and gives your keys back to the pane; `Esc` clears it. While the field has the keys, click in a pane to type there again, and on the field to come back.

## 0.5.0

- New `cornercase update` command: installs the latest release from any shell, without waiting for the daily check, then asks whether to restart the server. Your projects, workspaces, tabs and splits come back, each pane with a new shell. `--yes` skips the question and `--check` only says whether a newer version is out. Homebrew installs, and folders cornercase can't write to, get the command to run instead.
- Restarting from `cornercase update` reopens every attached window on the new version, even when you run it inside cornercase. A server from 0.4.2 or older can't do that yet, so this first time its windows close: run `cornercase` again to get your session back.

## 0.4.2

- Tabs running Codex, Gemini CLI or another script file run by Node, Bun, Deno, Python or Ruby are now named after the script, such as `codex`, instead of `node-MainThread` or `node`. Modules (`python3 -m …`) and inline code (`node -e …`) keep the interpreter's name. Known agents are named after their kind (`cursor-agent` shows as `cursor`), and search finds those tabs by that name. A custom tab name still wins.

## 0.4.1

- Codex tabs now show their model and context use under the tab name, such as `gpt-5.4 · 20%`, in wide and compact layouts. The percentage turns orange from 75% and red from 90%.
- Each pane follows its own Codex session, including npm installations and sessions run by Codex's background app-server (matched by folder, so two Codex in the same folder show no line). The line appears after the first message. cornercase respects `CODEX_HOME` and uses Codex's reported context window. When the percentage is unavailable, or after a model change or compaction, it shows the model alone until fresh usage is recorded.

## 0.4.0

- Closing a project now asks first. The `×` on a project row opens a dialog that says how many tabs it stops, agents included, and that its folder and worktrees stay on disk. Press **close** or `Enter` to close it, **cancel** or `Esc` to keep everything running. Tabs, and workspaces without their own worktree, still close at once.

## 0.3.0

- Delete a group from its row: hover the group's header and click the `×` at its right end, like on a project. Right-click → **delete group** still works too.
- Deleting a group now asks first, whichever way you start it, and says what happens to its projects: they stay open, outside the group.

## 0.2.0

- Safer on shared machines: cornercase only uses a socket folder that is yours alone (it refuses one another user owns or can write to, or a symbolic link), checks that the server and every window talking to it run as you, and after an update restarts into its own program instead of the one the server names. Without `XDG_RUNTIME_DIR`, as in some SSH sessions and containers on Linux, another user of the same machine could otherwise pose as the cornercase server and see what you type.
- If cornercase now refuses to start and names its own socket folder, check who owns it (`ls -ld` on that folder). If it is yours, remove it (only the link, if it is a symbolic link) and start cornercase again. If it belongs to someone else, you can't remove it, and someone may be trying to pose as cornercase: tell whoever runs the machine, and meanwhile point `CORNERCASE_SOCKET` at a socket in a folder only you can write to.
- If you set `CORNERCASE_SOCKET` and cornercase refuses its folder, don't remove that folder, which may hold your other files: point the variable at a socket in a folder only you can write to.

## 0.1.16

- Put your projects, groups, workspaces and tabs in the order you want: press on a row and drag it. A cyan line shows where it will land, and it moves there when you let go. Groups move with their projects, workspaces stay in their project and tabs in their workspace.
- Drag a project onto a group's header or between its projects to put it in that group, or among the projects at the top to take it out. The `move to group` menu is still there.
- `Esc`, or letting go outside the list, cancels a drag. A plain click still selects the row, now when you release the button. Holding a drag over `↑ n more` or `↓ n more` scrolls the list.
- The order is saved with your session, so it is still there after a restart.

## 0.1.15

- Updated the diff library the changes panel uses to pick which words of a changed line to highlight. Its matching now follows git's more closely, so on some heavily edited lines the highlighted words may differ slightly from before.

## 0.1.14

- More room for your projects and workspaces: the cornercase logo at the top of the sidebar is gone, so the search bar sits on the first row and both lists start three rows higher.

## 0.1.13

- See how full Claude Code's context is without opening its tab: once Claude has answered, a second line under the tab's name shows its model and how much of its context window the conversation takes up, such as `Opus 5.5 · 23%`, the same percentage as Claude's own status line. It turns orange from 75% and red from 90%.
- The numbers come from the transcript Claude Code keeps for the session. The size of the window is worked out the way Claude Code does it, from the model and from `[1m]`, `CLAUDE_CODE_DISABLE_1M_CONTEXT` or `CLAUDE_CODE_MAX_CONTEXT_TOKENS` in Claude's settings or environment.

## 0.1.12

- Give your panes more room: settings → TUI → sidebar puts the workspaces column below the projects column (projects_on_top), or above it (workspaces_on_top), in one column. Drag the line between the two lists to share the height, and double-click it to split it in half again.

## 0.1.11

- Fixed a crash that could close every shell and agent at once. Once a pane in a split had no room left (after dragging a divider to the edge, or on a small window), a middle click or a drag that started in the sidebar took the server down with it.

## 0.1.10

- See how much of your Claude Code plan you have used without leaving what you are doing: the new `usage` button, under `settings`, opens a dialog with the five-hour session, the week and any per-model weekly limit, each with a bar and when it resets. Extra usage shows too when it is turned on.
- The numbers come from Claude Code itself, asked in the background when you open the dialog: no prompt is sent, no tokens are spent, and cornercase never reads your login.

## 0.1.9

- A Claude Code tab no longer shows `✓` and notifies you that Claude finished while a command it started in the background (a build, a test run) is still running. The tab keeps `◐` until Claude is really done, and you hear about it once.

## 0.1.8

- Find out when Claude Code needs you or finishes in a tab you aren't looking at: a toast says where (`claude needs you in shop › main`), and your terminal shows a desktop notification, so you hear about it from another window too. It works over SSH, because the notification travels through your terminal.
- cornercase asks your terminal its name and sends the notification it understands: Ghostty, iTerm2, kitty, WezTerm, foot, Konsole, Warp, Rio, Contour and VS Code get a real one, other terminals a bell. Choose another kind or turn them off in settings → TUI → desktop notifications.

## 0.1.7

- Starting cornercase from inside Claude Code no longer passes that Claude session's variables to every pane, so a `claude` started in a pane is a session of its own again (it saves its prompt history, for instance) and the other session's messaging token stays out of your shells.

## 0.1.6

- See what Claude Code is doing without opening its tab: a tab running Claude shows `◐` while it works, `!` when it needs you (a permission or a question), `✓` when it finished while you were looking at something else, and `○` while it waits for your next message.
- `!` and `✓` also show at the end of the tab's workspace and project rows, and on the header of a collapsed group, so an agent waiting in another project doesn't go unnoticed. On a small screen, the `≡` button shows them. Opening the tab clears `✓`.
- Nothing to install or configure: cornercase reads the status Claude Code keeps for each of its running sessions.

## 0.1.5

- See what changed without leaving cornercase: in a git workspace, click ` changes ` (next to ` issues `, or ` ± ` on a small screen) to open a panel on the right with the diff of every changed file, new files included. It updates by itself while an agent works.
- Three tabs: uncommitted (what is not in a commit yet), commits (what your branch committed since it left the default branch) and all (both, like the pull request will look). Click `vs main ▾` to compare with another branch; cornercase remembers it for that workspace.
- Changed words stand out inside each line, code keeps its syntax colours, and lockfiles, binary and huge files start folded. Click a file to fold or unfold it, mark it as viewed with ✓, or click "N unchanged lines" to see more of the code around a change.
- Hover a block of changes to open it in your editor at that line, send its file and lines to the agent running in the workspace, or copy it.

## 0.1.4

- Project, workspace, tab and group rows get a subtle background while the mouse is over them, so you can see what a click will hit.

## 0.1.3

- Group your projects: `+ new project` → new group creates a group with a name, an icon and a colour. Right-click a project to move it into a group, and click a group's header to collapse or expand it. Right-click the header to rename it, change its icon and colour, or delete it (its projects stay open).
- Search also finds groups; picking one expands it and opens its first project.
- `+ new project` now opens a small menu: open project or new group.

## 0.1.2

- With several terminals attached, cornercase now takes the size of the one you used last (attached, typed or clicked in) instead of the smallest. Attaching from a computer after a phone whose connection hung no longer leaves the session at the phone's size. A smaller terminal shows the session cut off at its edges.

## 0.1.1

- A workspace whose branch is behind its upstream shows the commits to pull at the end of its row, such as `↓3`. cornercase fetches each project's remotes in the background every 5 minutes, and never pulls for you; change how often, or turn it off, in settings → Worktrees → fetch branches every.

## 0.1.0

- First release with prebuilt binaries for Linux and macOS: install with `curl -fsSL https://usecornercase.dev/install.sh | sh` or `brew install usecornercase/tap/cornercase`.
- cornercase checks for new versions once a day and updates itself from the sidebar; turn it off in settings → TUI.
- `cornercase --version` prints the version.
