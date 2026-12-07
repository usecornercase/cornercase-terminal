use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::answered;
use crate::cli::accounts::account_choices;
use crate::cli::args::FlowAccountArgs;
use crate::cli::workspace;
use crate::client;
use crate::control::{self, AccountChange, FlowAccountSet};
use crate::error::Result;
use crate::flows::share;

pub(super) fn run(args: FlowAccountArgs) -> Result<()> {
    client::use_flow_account()?;
    let accounts = account_choices(args.accounts)?;
    let workspace = match args.run {
        Some(_) => None,
        None => workspace("flow account", args.place.workspace, args.place.worktree.as_deref())?,
    };
    let request = control::FlowAccount { run: args.run, workspace, accounts, now: args.now };
    answered("flow account", control::Command::FlowAccount(request), args.print.json, account_line)
}

fn on(accounts: &BTreeMap<String, String>) -> String {
    let named = accounts.iter().map(|(agent, account)| {
        let account = if account.is_empty() { "its own login".to_string() } else { share::visible(account) };
        format!("{}: {account}", share::visible(agent))
    });
    named.collect::<Vec<_>>().join(", ")
}

fn agents(n: usize) -> String {
    if n == 1 { "1 agent".to_string() } else { format!("{n} agents") }
}

fn restarted_line(set: &FlowAccountSet) -> String {
    let mut out =
        format!("restarted {} of workspace {} on {}", agents(set.restarted.len()), set.workspace, on(&set.accounts));
    match set.cut.as_slice() {
        [] => {}
        [one] => {
            let _ = write!(out, "; {}'s turn was cut", share::visible(one));
        }
        many => {
            let _ = write!(out, "; the turns of {} were cut", share::visible(&many.join(", ")));
        }
    }
    if !set.fresh.is_empty() {
        let verb = if set.fresh.len() == 1 { "started" } else { "all started" };
        let _ = write!(out, "; {} {verb} over", share::visible(&set.fresh.join(", ")));
    }
    out.push('\n');
    out
}

pub(super) fn account_line(set: &FlowAccountSet) -> String {
    let (id, to) = (set.workspace, on(&set.accounts));
    let mut out = match set.state.as_str() {
        "restarted" => restarted_line(set),
        "waiting" => format!("the team of workspace {id} restarts on {to} once it is idle\n"),
        "cancelled" => format!("the account change of workspace {id} was cancelled\n"),
        _ => format!("the team of workspace {id} already runs on {to}\n"),
    };
    for skipped in &set.skipped {
        let _ = writeln!(out, "pane {} skipped: {}", skipped.pane, share::visible(&skipped.why));
    }
    out
}

pub(super) fn change_note(change: Option<&AccountChange>) -> String {
    let Some(change) = change else { return String::new() };
    let to = on(&change.accounts);
    if change.state == "moving" {
        format!("  restarts on {to}: its conversations are moving\n")
    } else {
        format!("  restarts on {to} once its team is idle\n")
    }
}

#[cfg(test)]
mod tests;
