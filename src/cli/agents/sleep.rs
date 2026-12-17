use std::fmt::Write as _;

use super::place;
use crate::cli::args::agents::Sleepers;
use crate::cli::{print_json, print_out};
use crate::client::{self, answer, ask};
use crate::control::{AgentsSlept, AgentsWoken, Command, SkippedPane, SleepTargets};
use crate::error::Result;

pub(super) fn sleep(sleepers: &Sleepers) -> Result<()> {
    client::use_agent_sleep()?;
    let targets = targets("agents sleep", sleepers)?;
    let value = ask("agents-sleep", Command::AgentsSleep(targets))?;
    if sleepers.print.json {
        return print_json(&value);
    }
    let slept: AgentsSlept = answer(value)?;
    print_out(&panes_text(&slept.asleep, "asleep", &slept.skipped))
}

pub(super) fn wake(sleepers: &Sleepers) -> Result<()> {
    client::use_agent_sleep()?;
    let targets = targets("agents wake", sleepers)?;
    let value = ask("agents-wake", Command::AgentsWake(targets))?;
    if sleepers.print.json {
        return print_json(&value);
    }
    let woken: AgentsWoken = answer(value)?;
    print_out(&panes_text(&woken.waking, "waking", &woken.skipped))
}

fn targets(command: &'static str, sleepers: &Sleepers) -> Result<SleepTargets> {
    let workspace =
        if sleepers.panes.is_empty() && sleepers.tab.is_none() { place(command, &sleepers.place)? } else { None };
    Ok(SleepTargets { workspace, tab: sleepers.tab, panes: sleepers.panes.clone() })
}

pub(super) fn panes_text(done: &[u64], state: &str, skipped: &[SkippedPane]) -> String {
    let mut text = String::new();
    for pane in done {
        let _ = writeln!(text, "pane {pane}: {state}");
    }
    for skipped in skipped {
        let _ = writeln!(text, "pane {}: {}", skipped.pane, skipped.why);
    }
    if text.is_empty() {
        text.push_str("no agent here to change\n");
    }
    text
}
