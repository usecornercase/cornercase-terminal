use std::collections::BTreeMap;

use super::{account_line, change_note};
use crate::control::{AccountChange, FlowAccountSet, SkippedPane};

fn to(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(agent, account)| ((*agent).to_string(), (*account).to_string())).collect()
}

fn set(state: &str) -> FlowAccountSet {
    FlowAccountSet {
        workspace: 7,
        accounts: to(&[("claude", "personal")]),
        state: state.into(),
        ..FlowAccountSet::default()
    }
}

#[test]
fn each_state_says_what_happens_to_the_team() {
    assert_eq!(account_line(&set("waiting")), "the team of workspace 7 restarts on claude: personal once it is idle\n");
    assert_eq!(account_line(&set("unchanged")), "the team of workspace 7 already runs on claude: personal\n");
    assert_eq!(account_line(&set("cancelled")), "the account change of workspace 7 was cancelled\n");
}

#[test]
fn a_restart_names_the_agents_the_cut_turns_the_new_conversations_and_the_skipped_panes() {
    let restarted = FlowAccountSet {
        restarted: vec![4, 5, 6],
        cut: vec!["coder".into()],
        fresh: vec!["tester".into()],
        skipped: vec![SkippedPane { pane: 8, why: "its account was not set by cornercase".into() }],
        ..set("restarted")
    };

    assert_eq!(
        account_line(&restarted),
        "restarted 3 agents of workspace 7 on claude: personal; coder's turn was cut; tester started over\n\
         pane 8 skipped: its account was not set by cornercase\n"
    );
}

#[test]
fn the_system_login_and_several_cut_turns_read_well() {
    let restarted = FlowAccountSet {
        accounts: to(&[("claude", ""), ("codex", "work")]),
        restarted: vec![4],
        cut: vec!["coder".into(), "reviewer".into()],
        ..set("restarted")
    };

    assert_eq!(
        account_line(&restarted),
        "restarted 1 agent of workspace 7 on claude: its own login, codex: work; the turns of coder, reviewer were cut\n"
    );
}

#[test]
fn a_pending_change_is_noted_while_it_waits_or_moves() {
    let waiting =
        AccountChange { accounts: to(&[("claude", "personal")]), state: "waiting".into(), since: String::new() };
    let moving = AccountChange { state: "moving".into(), ..waiting.clone() };

    assert_eq!(change_note(Some(&waiting)), "  restarts on claude: personal once its team is idle\n");
    assert_eq!(change_note(Some(&moving)), "  restarts on claude: personal: its conversations are moving\n");
    assert_eq!(change_note(None), "");
}
