#![cfg(unix)]

use std::collections::BTreeMap;

use rstest::rstest;

use super::*;
use crate::agents::Known;
use crate::control::AccountsInfo;
use crate::queue::Task;
use crate::time;

const REMOVE: &str = "account-remove";

struct Removal {
    app: App,
    rx: Receiver<AppEvent>,
    config: TempDir,
    _folder: TempDir,
}

fn removal() -> Removal {
    removal_in(TempDir::new())
}

fn removal_in(folder: TempDir) -> Removal {
    let config = TempDir::new();
    let (app, rx) = app_in(folder.path(), config.path().join("config.json"));
    let mut s = Removal { app, rx, config, _folder: folder };
    s.add("work");
    s.add("home");
    std::fs::write(s.memory(), "remember").expect("a file of the account");
    s
}

impl Removal {
    fn root(&self) -> PathBuf {
        self.config.path().join("accounts")
    }

    fn memory(&self) -> PathBuf {
        self.root().join("claude").join("work").join("memory.md")
    }

    fn add(&mut self, name: &str) {
        ok(&mut self.app, "account-add", &json!({"provider": "claude", "name": name}));
    }

    fn saved(&self) -> Option<Vec<u8>> {
        std::fs::read(self.config.path().join("config.json")).ok()
    }

    fn listed(&mut self) -> Vec<String> {
        let info: AccountsInfo =
            serde_json::from_value(ok(&mut self.app, "account-list", &json!({}))).expect("the accounts");
        let claude = info.providers.into_iter().find(|p| p.provider == "claude").expect("the provider");
        claude.accounts.into_iter().map(|account| account.name).collect()
    }

    fn remove(&mut self) -> Refused {
        refused(&mut self.app, REMOVE, &json!({"provider": "claude", "name": "work"}))
    }

    fn tab_on_work(&mut self) -> u64 {
        let tab: Done = serde_json::from_value(ok(&mut self.app, "new-tab", &json!({"accounts": {"claude": "work"}})))
            .expect("done");
        tab.ids.pane.expect("a pane")
    }

    fn place(&self, pane: u64) -> String {
        self.app.pane_place(pane).expect("its place")
    }

    fn refused_untouched(&mut self, fragment: &str) {
        let before = self.saved();
        let refusal = self.remove();
        assert_eq!(refusal.code, "conflict");
        let start = "the claude account `work` is in use, so nothing was removed: ";
        assert!(refusal.message.starts_with(start), "{}", refusal.message);
        assert!(refusal.message.contains(fragment), "{fragment}: {}", refusal.message);
        assert_eq!(std::fs::read_to_string(self.memory()).expect("kept"), "remember");
        assert_eq!(self.listed(), ["home", "work"]);
        assert_eq!(self.saved(), before);
    }
}

fn on_a_pane_started_on_it(s: &mut Removal) -> String {
    let pane = s.tab_on_work();
    format!("pane {pane} ({})", s.place(pane))
}

fn on_a_pane_whose_agent_runs_on_it(s: &mut Removal) -> String {
    let tab: Done = serde_json::from_value(ok(&mut s.app, "new-tab", &json!({}))).expect("done");
    let pane = tab.ids.pane.expect("a pane");
    let (root, work) = (s.root(), s.root().join("claude").join("work"));
    let env = move |_| vec![("CLAUDE_CONFIG_DIR".to_string(), work.display().to_string())];
    s.app.projects.pane_by_mut(pane).expect("the pane").see_account(&root, Some((i32::MAX, Known::Claude, &[])), env);
    format!("pane {pane} ({})", s.place(pane))
}

fn on_the_closed_agents_of_a_workspace(s: &mut Removal) -> String {
    let workspace = s.app.projects[0].workspaces[0].id;
    let pane = json!({"cwd": null, "closed": {"kind": "claude", "mode": "default"}, "accounts": {"claude": "work"}});
    let tab = serde_json::from_value(json!({"panes": [pane]})).expect("a tab");
    s.app.agents.closed.keep(workspace, vec![tab], None);
    let at = s.app.projects.workspace_index(workspace).expect("the workspace");
    format!("the closed agents of {} (workspace {workspace}) would reopen on it", s.app.place_name(at))
}

fn on_a_queue_entry(s: &mut Removal) -> String {
    let accounts = BTreeMap::from([("claude".to_string(), "work".to_string())]);
    let task =
        Task { accounts, agent: "claude".into(), label: "nightly".into(), at: time::now() + 3600, ..Task::default() };
    let id = s.app.panels.queued.schedule(None, task).expect("scheduled");
    format!("queue entry {id} (nightly) starts on it")
}

fn on_a_profile(s: &mut Removal) -> String {
    ok(&mut s.app, "profile-new", &json!({"name": "Work", "accounts": {"claude": "work"}}));
    "the profile `Work` names it".into()
}

fn on_the_default(s: &mut Removal) -> String {
    ok(&mut s.app, "account-use", &json!({"provider": "claude", "account": "work"}));
    "it is the default".into()
}

fn on_the_recap(s: &mut Removal) -> String {
    s.app.change_config(|config| config.recap_account = "work".into()).expect("a config change");
    "the recap writes with it".into()
}

#[rstest]
#[case::a_pane_started_on_it(on_a_pane_started_on_it)]
#[case::a_pane_whose_agent_runs_on_it(on_a_pane_whose_agent_runs_on_it)]
#[case::the_closed_agents_of_a_workspace(on_the_closed_agents_of_a_workspace)]
#[case::a_queue_entry(on_a_queue_entry)]
#[case::a_profile(on_a_profile)]
#[case::the_default(on_the_default)]
#[case::the_recap(on_the_recap)]
fn an_account_in_use_is_refused_and_its_folder_is_untouched(#[case] uses: fn(&mut Removal) -> String) {
    let mut s = removal();
    let fragment = uses(&mut s);

    s.refused_untouched(&fragment);
}

#[test]
fn the_refusal_says_how_to_free_the_account() {
    let mut s = removal();
    let pane = s.tab_on_work();
    on_the_default(&mut s);

    let message = s.remove().message;

    let restart =
        format!("move the panes to another account (`cornercase account restart claude OTHER --pane {pane}`)");
    let default =
        "pick another default (`cornercase account use claude OTHER`, or `--system` for the agent's own login";
    assert!(message.contains(&restart) && message.contains(default), "{message}");
}

#[test]
fn the_advice_names_the_agent_of_the_account() {
    let mut s = removal();
    ok(&mut s.app, "account-add", &json!({"provider": "codex", "name": "cx"}));
    let tab: Done =
        serde_json::from_value(ok(&mut s.app, "new-tab", &json!({"accounts": {"codex": "cx"}}))).expect("done");
    let pane = tab.ids.pane.expect("a pane");
    ok(&mut s.app, "profile-new", &json!({"name": "Work", "accounts": {"codex": "cx"}}));
    ok(&mut s.app, "account-use", &json!({"provider": "codex", "account": "cx"}));

    let message = refused(&mut s.app, REMOVE, &json!({"provider": "codex", "name": "cx"})).message;

    assert!(message.starts_with("the codex account `cx` is in use, so nothing was removed: "), "{message}");
    for command in [
        format!("cornercase account restart codex OTHER --pane {pane}"),
        "cornercase profile set --provider codex -- Work".to_string(),
        "cornercase account use codex OTHER".to_string(),
    ] {
        assert!(message.contains(&command), "{command}: {message}");
    }
    assert!(!message.contains("claude"), "{message}");
}

#[test]
fn a_flow_role_is_moved_with_its_team() {
    let mut s = removal();
    let pane = s.tab_on_work();
    let workspace = s.app.projects[0].workspaces[0].id;
    let mut run = crate::flows::run::Run::new(workspace, crate::flows::Flow::default(), "fix it".into());
    run.members.push(crate::flows::run::Member { role: "coder".into(), pane });
    run.id = 7;
    s.app.runs.put(run);

    let message = s.remove().message;

    assert!(!message.contains("account restart"), "{message}");
    assert!(message.contains("cornercase flow account --run 7 --account claude=OTHER"), "{message}");
}

#[test]
fn the_active_profile_is_marked() {
    let mut s = removal();
    ok(&mut s.app, "profile-new", &json!({"name": "Work", "accounts": {"claude": "work"}}));
    ok(&mut s.app, "profile-new", &json!({"name": "ci", "accounts": {"claude": "work"}}));
    ok(&mut s.app, "profile-use", &json!({"name": "Work"}));

    s.refused_untouched("the profiles `Work` (active) and `ci` name it");
}

#[test]
fn many_panes_are_counted_after_the_first_three() {
    let mut s = removal();
    let panes: Vec<u64> = (0..5).map(|_| s.tab_on_work()).collect();
    let shown: Vec<String> = panes[..3].iter().map(|pane| format!("{pane} ({})", s.place(*pane))).collect();

    s.refused_untouched(&format!("panes {}, {}, {} and 2 more use it", shown[0], shown[1], shown[2]));
}

#[test]
fn a_request_for_another_account_is_not_stopped_by_this_one() {
    let mut s = removal();
    s.tab_on_work();

    ok(&mut s.app, REMOVE, &json!({"provider": "claude", "name": "home"}));

    assert_eq!(s.listed(), ["work"]);
}

#[test]
fn once_nothing_uses_it_it_is_removed_and_its_label_forgotten() {
    let mut s = removal();
    let pane = s.tab_on_work();
    on_a_profile(&mut s);
    on_the_default(&mut s);
    ok(&mut s.app, "account-rename", &json!({"provider": "claude", "account": "work", "label": "Work"}));
    s.refused_untouched("panes");

    ok(&mut s.app, "profile-set", &json!({"name": "Work", "provider": "claude"}));
    ok(&mut s.app, "account-use", &json!({"provider": "claude", "account": ""}));
    ok(&mut s.app, "close", &json!({"item": {"pane": pane}}));
    wait_until("the pane is gone", || {
        s.app.refresh(Instant::now());
        drain(&mut s.app, &s.rx);
        s.app.projects.pane_by(pane).is_none()
    });
    ok(&mut s.app, REMOVE, &json!({"provider": "claude", "name": "work"}));

    assert!(!s.memory().exists());
    assert_eq!(s.listed(), ["home"]);
    assert!(s.app.config.active_accounts.is_empty() && s.app.config.account_names.is_empty());
    let saved: Value = serde_json::from_slice(&s.saved().expect("config.json")).expect("json");
    assert_eq!((saved.get("active_accounts"), saved.get("account_names")), (None, None));
}

#[test]
fn a_queue_entry_for_another_machine_does_not_hold_this_one() {
    let mut s = removal();
    let accounts = BTreeMap::from([("claude".to_string(), "work".to_string())]);
    let task = Task {
        accounts,
        agent: "claude".into(),
        label: "there".into(),
        machine: Some("vps".into()),
        at: time::now() + 3600,
        ..Task::default()
    };
    s.app.panels.queued.schedule(None, task).expect("scheduled");

    ok(&mut s.app, REMOVE, &json!({"provider": "claude", "name": "work"}));

    assert_eq!(s.listed(), ["home"]);
}

#[test]
fn a_recap_running_on_it_holds_it_until_it_ends() {
    let mut s = removal();
    let run = s.app.panels.recap.run_mut(crate::recap::Choice::Now);
    run.running = true;
    run.options.agent = "claude".into();
    run.options.account = Some("work".into());
    s.refused_untouched("the recap writes with it");
    let message = s.remove().message;
    assert!(message.ends_with("first wait for the recap now running to end."), "{message}");

    s.app.panels.recap.run_mut(crate::recap::Choice::Now).running = false;

    ok(&mut s.app, REMOVE, &json!({"provider": "claude", "name": "work"}));
    assert_eq!(s.listed(), ["home"]);
}

#[test]
fn a_queue_entry_already_starting_is_told_to_wait_for_its_pane() {
    let mut s = removal();
    on_a_queue_entry(&mut s);
    let id = s.app.panels.queued.queue().entries[0].id;
    s.app.panels.queued.set_state(id, crate::queue::State::Starting);

    let message = s.remove().message;

    assert!(message.contains("wait for the entries already starting to finish"), "{message}");
    assert!(!message.contains("queue remove ") || message.contains("(`queue remove` refuses them)"), "{message}");
}

#[test]
fn an_agent_still_opening_its_worktree_holds_the_account_until_it_has_a_pane() {
    let (repo, bin) = (git_repo(&[("README", "hi")]), TempDir::new());
    let fake = bin.path().join("agent");
    write_executable(&fake, "#!/bin/sh\nprintf 'ready> '\nread line\n");
    let mut s = removal_in(repo);
    let agent = fake.display().to_string();
    s.app.change_config(|config| drop(config.agent_commands.insert("claude".into(), agent))).expect("a config change");
    let args = json!({"agent": "claude", "prompt": "go", "worktree": "feat/x", "accounts": {"claude": "work"}});
    request_json(&mut s.app, "start", &args);

    s.refused_untouched("an agent is still starting with it");
    let started = reply_later(&mut s.app, &s.rx).expect("the start");

    assert!(started["pane"].is_u64(), "{started}");
    s.refused_untouched("pane ");
}
