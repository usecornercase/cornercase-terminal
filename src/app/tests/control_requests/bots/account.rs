use super::*;
use crate::accounts;

#[test]
fn a_bot_answering_on_an_account_keeps_it_from_being_removed() {
    let mut b = bots();
    let root = b.dirs.0.path().join("accounts");
    accounts::add(&root, Known::Claude, "work", None).expect("add the account");
    b.app.set_accounts_dir(&root);
    b.new_prs();
    b.app.panels.bots.live[0].bot.account = Some("work".into());

    let refusal = refused(&mut b.app, "account-remove", &json!({"provider": "claude", "name": "work"}));

    assert_eq!(refusal.code, "conflict");
    let said = "the claude account `work` is in use, so nothing was removed: bot `PRs` answers on it.";
    assert!(refusal.message.starts_with(said), "{}", refusal.message);
    assert!(root.join("claude").join("work").is_dir());
}

#[test]
fn a_turn_still_running_on_the_account_keeps_it_after_the_bot_is_edited() {
    let mut b = bots();
    let root = b.dirs.0.path().join("accounts");
    for name in ["work", "home"] {
        accounts::add(&root, Known::Claude, name, None).expect("add the account");
    }
    b.app.set_accounts_dir(&root);
    b.new_prs();
    b.app.panels.bots.live[0].bot.account = Some("home".into());
    let turn = tests::bots::secrets::turn();
    b.app.panels.bots.live[0].turn = Some(crate::app::bots::Turn { account: Some("work".into()), ..turn });

    let refusal = refused(&mut b.app, "account-remove", &json!({"provider": "claude", "name": "work"}));

    assert_eq!(refusal.code, "conflict");
    assert!(refusal.message.contains("bot `PRs` answers on it"), "{}", refusal.message);
    assert!(
        refusal.message.contains("wait for the turns and routine runs already on it to end"),
        "{}",
        refusal.message
    );
    b.app.panels.bots.live[0].turn = None;
    ok(&mut b.app, "account-remove", &json!({"provider": "claude", "name": "work"}));
    assert!(!root.join("claude").join("work").exists());
}
