use serde_json::{Value, json};

use super::*;
use crate::control::contract::unknown_fields;
use crate::control::{Command, Request};
use crate::test_util::fixture;

fn skipped(pane: u64, why: &str) -> Vec<SkippedPane> {
    vec![SkippedPane { pane, why: why.into() }]
}

#[test]
fn every_documented_request_reads_with_no_stray_field() {
    let requests: Vec<Value> =
        serde_json::from_str(fixture!("control/agent-sleep/v1/requests.json")).expect("requests");

    for raw in requests {
        let parsed: Request = serde_json::from_value(raw.clone()).expect("a request");
        assert_eq!(unknown_fields(&raw, &parsed), None, "{raw}");
    }
}

#[test]
fn the_requests_write_every_field() {
    let sleep = Command::AgentsSleep(SleepTargets::default());
    let wake = Command::AgentsWake(SleepTargets { panes: vec![31], ..SleepTargets::default() });

    assert_eq!(
        serde_json::to_value(&sleep).expect("json")["args"],
        json!({"workspace": null, "tab": null, "panes": []})
    );
    assert_eq!(
        serde_json::to_value(&wake).expect("json")["args"],
        json!({"workspace": null, "tab": null, "panes": [31]})
    );
}

#[test]
fn the_requests_log_their_fields() {
    let sleep = Command::AgentsSleep(SleepTargets { workspace: Some(2), tab: Some(5), panes: vec![31, 32] });

    assert_eq!(sleep.name(), "agents-sleep");
    assert!(sleep.fields().contains(&("workspace", "2".into())));
    assert!(sleep.fields().contains(&("tab", "5".into())));
    assert!(sleep.fields().contains(&("panes", "2".into())));
    assert_eq!(Command::AgentsWake(SleepTargets::default()).name(), "agents-wake");
}

#[test]
fn the_slept_answer_is_written_as_its_fixture_and_reads_back() {
    let slept = AgentsSlept { asleep: vec![31], skipped: skipped(32, "is working") };

    let written = serde_json::to_string_pretty(&slept).expect("json");
    let read: AgentsSlept = serde_json::from_str(fixture!("control/agent-sleep/v1/slept.json")).expect("answer");

    assert_eq!(written, fixture!("control/agent-sleep/v1/slept.json").trim_end());
    assert_eq!(read, slept);
}

#[test]
fn the_woken_answer_is_written_as_its_fixture_and_reads_back() {
    let woken = AgentsWoken { waking: vec![31], skipped: skipped(32, "is not asleep") };

    let written = serde_json::to_string_pretty(&woken).expect("json");
    let read: AgentsWoken = serde_json::from_str(fixture!("control/agent-sleep/v1/woken.json")).expect("answer");

    assert_eq!(written, fixture!("control/agent-sleep/v1/woken.json").trim_end());
    assert_eq!(read, woken);
}
