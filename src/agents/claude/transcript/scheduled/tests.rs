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

    #[test]
    fn a_created_cron_holds_until_it_is_deleted() {
        let mut written = Written::opened();
        written.append(&format!("{}\n", call("CronCreate", false)));
        assert!(written.holds(at("2030-01-01T00:00:00.000Z")));
        written.append(&format!("{}\n", call("CronDelete", false)));
        assert!(!written.holds(at("2030-01-01T00:00:00.000Z")));
    }

    #[test]
    fn a_cron_in_the_history_does_not_count() {
        let mut written = Written::new();
        written.append(&format!("{OPENED}\n{}\n", call("CronCreate", false)));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")));
    }

    #[test]
    fn a_sidechain_cron_does_not_count() {
        let mut written = Written::opened();
        written.append(&format!("{}\n", call("CronCreate", true)));
        assert!(!written.holds(at("2026-12-12T10:00:30.000Z")));
    }
}
