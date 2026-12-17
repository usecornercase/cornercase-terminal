use std::io::Write;
use std::time::{Duration, SystemTime};

use crate::agents::claude::transcript::Transcript;
use crate::test_util::{TempDir, fixture};
use crate::time::Stamp;

const WAKEUP: &str = fixture!("claude/2.1.341/schedule-wakeup.jsonl");
const STOP: &str = fixture!("claude/2.1.341/schedule-wakeup-stop.jsonl");
const OPENED: &str = r#"{"isSidechain":false,"type":"user","message":{"role":"user","content":"hello"},"uuid":"u"}"#;

fn at(stamp: &str) -> SystemTime {
    Stamp::parse(stamp).expect("a timestamp")
}

fn call(name: &str, sidechain: bool) -> String {
    format!(
        r#"{{"isSidechain":{sidechain},"type":"assistant","timestamp":"2026-12-12T10:00:00.000Z","message":{{"role":"assistant","content":[{{"type":"tool_use","id":"t","name":"{name}","input":{{"cron":"*/5 * * * *","prompt":"p"}}}}]}},"uuid":"u"}}"#
    )
}

struct Written {
    dir: TempDir,
    transcript: Transcript,
}

impl Written {
    fn new() -> Self {
        let dir = TempDir::new();
        let transcript = Transcript::new(dir.path().join("session.jsonl"));
        Self { dir, transcript }
    }

    fn opened() -> Self {
        let mut written = Self::new();
        written.append(&format!("{OPENED}\n"));
        written
    }

    fn append(&mut self, text: &str) {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.path().join("session.jsonl"))
            .expect("open the transcript");
        file.write_all(text.as_bytes()).expect("write the transcript");
        self.transcript.update();
    }

    fn holds(&self, now: SystemTime) -> bool {
        self.transcript.scheduled.holds(now)
    }
}

mod wakeup {
    use super::*;

    #[test]
    fn a_wakeup_holds_until_its_time_and_a_minute_more() {
        let mut written = Written::opened();
        written.append(WAKEUP);
        let called = at("2026-12-12T10:00:00.000Z");
        assert!(written.holds(called + Duration::from_secs(359)));
        assert!(!written.holds(called + Duration::from_secs(361)));
    }

    #[test]
    fn a_stopped_loop_holds_nothing() {
        let mut written = Written::opened();
        written.append(WAKEUP);
        written.append(STOP);
        assert!(!written.holds(at("2026-12-12T10:01:00.000Z")));
    }

    #[test]
    fn a_wakeup_in_the_history_still_holds_until_its_time() {
        let mut written = Written::new();
        written.append(WAKEUP);
        assert!(written.holds(at("2026-12-12T10:02:00.000Z")));
    }

    #[test]
    fn a_sidechain_wakeup_does_not_count() {
        let mut written = Written::opened();
        written.append(&format!("{}\n", call("ScheduleWakeup", true)));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")));
    }
}

mod crons {
    use super::*;

    fn started_at(stamp: &str) -> Written {
        let mut written = Written::new();
        written.transcript.started = Some(at(stamp));
        written
    }

    #[test]
    fn a_created_cron_holds_until_it_is_deleted() {
        let mut written = Written::opened();
        written.append(&format!("{}\n", call("CronCreate", false)));
        assert!(written.holds(at("2030-01-01T00:00:00.000Z")));
        written.append(&format!("{}\n", call("CronDelete", false)));
        assert!(!written.holds(at("2030-01-01T00:00:00.000Z")));
    }

    #[test]
    fn a_cron_from_before_the_agent_started_does_not_count() {
        let mut written = started_at("2026-12-12T11:00:00.000Z");
        written.append(&format!("{OPENED}\n{}\n", call("CronCreate", false)));
        assert!(!written.holds(at("2026-12-12T11:00:30.000Z")));
    }

    #[test]
    fn a_cron_in_the_first_read_after_the_agent_started_counts() {
        let mut written = started_at("2026-12-12T09:00:00.000Z");
        written.append(&format!("{OPENED}\n{}\n", call("CronCreate", false)));
        assert!(written.holds(at("2026-12-12T10:00:30.000Z")));
    }

    #[test]
    fn a_read_error_does_not_forget_a_counted_cron() {
        let mut written = started_at("2026-12-12T09:00:00.000Z");
        let cron = format!("{}\n", call("CronCreate", false));
        written.append(&cron);
        std::fs::remove_file(written.dir.path().join("session.jsonl")).expect("remove the transcript");
        written.transcript.update();
        assert!(written.holds(at("2026-12-12T10:00:30.000Z")));

        written.append(&cron);
        written.append(&format!("{}\n", call("CronDelete", false)));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")), "counted once when read again");
    }

    #[test]
    fn a_sidechain_cron_does_not_count() {
        let mut written = Written::opened();
        written.append(&format!("{}\n", call("CronCreate", true)));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")));
    }
}

mod unread_head {
    use super::*;

    fn filler(stamp: &str) -> String {
        let line = format!(
            r#"{{"isSidechain":false,"type":"assistant","timestamp":"{stamp}","message":{{"role":"assistant","content":[{{"type":"text","text":"{}"}}],"usage":{{}}}},"uuid":"u"}}"#,
            "x".repeat(4000)
        );
        format!("{line}\n").repeat(300)
    }

    #[test]
    fn a_long_transcript_read_from_its_middle_holds_while_its_tail_is_all_after_the_start() {
        let mut written = Written::new();
        written.transcript.started = Some(at("2026-12-12T09:00:00.000Z"));
        written.append(&filler("2026-12-12T10:00:00.000Z"));
        assert!(written.holds(at("2026-12-12T10:00:30.000Z")));
    }

    #[test]
    fn a_short_transcript_whose_last_line_is_unfinished_does_not_hold() {
        let mut written = Written::new();
        written.transcript.started = Some(at("2026-12-12T09:00:00.000Z"));
        written.append(&format!("{OPENED}\n{}", &call("Read", false)[..40]));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")));
    }

    #[test]
    fn a_long_transcript_whose_tail_reaches_before_the_start_does_not_hold() {
        let mut written = Written::new();
        written.transcript.started = Some(at("2026-12-12T11:00:00.000Z"));
        written.append(&filler("2026-12-12T10:00:00.000Z"));
        assert!(!written.holds(at("2026-12-12T11:00:30.000Z")));
    }
}
