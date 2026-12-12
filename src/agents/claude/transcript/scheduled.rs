use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::agents::context::counting;

pub(super) const MARKERS: [&str; 3] = [WAKEUP, CRON_CREATE, CRON_DELETE];
const WAKEUP: &str = r#""name":"ScheduleWakeup""#;
const CRON_CREATE: &str = r#""name":"CronCreate""#;
const CRON_DELETE: &str = r#""name":"CronDelete""#;
const LEAST_DELAY: u64 = 60;
const MOST_DELAY: u64 = 3600;
const LATE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::agents) struct Scheduled {
    wake_until: Option<SystemTime>,
    crons: u32,
    unseen: bool,
}

impl Scheduled {
    pub(super) fn unseen(head_unread: bool) -> Self {
        Self { unseen: head_unread, ..Self::default() }
    }

    pub(in crate::agents) fn holds(&self, now: SystemTime) -> bool {
        self.unseen || self.crons > 0 || self.wake_until.is_some_and(|until| until > now)
    }

    pub(super) fn note(&mut self, entry: &Value, started: Option<SystemTime>, read_at: SystemTime) {
        let at = counting::timestamp(entry).unwrap_or(read_at);
        let history = started.is_some_and(|started| at < started);
        if history {
            self.unseen = false;
        }
        if entry["type"] != "assistant" || entry["isSidechain"] == true {
            return;
        }
        let Some(content) = entry["message"]["content"].as_array() else { return };
        for call in content.iter().filter(|item| item["type"] == "tool_use") {
            self.call(call, at, history);
        }
    }

    fn call(&mut self, call: &Value, at: SystemTime, history: bool) {
        match call["name"].as_str() {
            Some("ScheduleWakeup") if call["input"]["stop"] == true => self.wake_until = None,
            Some("ScheduleWakeup") => {
                let delay = call["input"]["delaySeconds"].as_u64().unwrap_or(MOST_DELAY).clamp(LEAST_DELAY, MOST_DELAY);
                let until = at + Duration::from_secs(delay) + LATE;
                self.wake_until = self.wake_until.max(Some(until));
            }
            Some("CronCreate") if !history => self.crons += 1,
            Some("CronDelete") if !history => self.crons = self.crons.saturating_sub(1),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
