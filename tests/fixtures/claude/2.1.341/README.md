# Claude Code 2.1.341 fixtures

Claude Code 2.1.341, macOS, 2026-12-12.

Lines written to the envelope and field names of real 2.1.341 transcripts (`parentUuid`, `isSidechain`, `type`, `uuid`, `timestamp`, `requestId`, `version`, `message.{model,id,type,role,content,stop_reason}`), with invented texts and ids; not cut from one file. They hold only what the sleep rule reads about scheduled tasks (`design/agent-sleep.md`).

- `schedule-wakeup.jsonl`: a `ScheduleWakeup` call of a dynamic `/loop` (`delaySeconds`, `noop`, `prompt`, `reason`).
- `schedule-wakeup-stop.jsonl`: the call that ends the loop (`input.stop` true).
