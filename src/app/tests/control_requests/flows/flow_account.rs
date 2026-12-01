use serde_json::{Value, json};

use super::*;
use crate::accounts;
use crate::agents::Known;
use crate::app::tests::flow_panel::team as lightweight;
use crate::control::{FlowAccountSet, FlowRuns};
use crate::project::Hierarchy;

struct Lightweight {
    app: App,
    _rx: Receiver<AppEvent>,
    dir: TempDir,
}

fn with_accounts() -> Lightweight {
    let (mut app, rx, dir) = lightweight();
    app.set_accounts_dir(&dir.path().join("accounts"));
    app.set_default_homes(&dir.path().join("homes"));
    std::fs::create_dir_all(dir.path().join("homes/claude")).expect("the system login's home");
    for (kind, name) in [(Known::Claude, "work"), (Known::Codex, "work")] {
        accounts::add(&dir.path().join("accounts"), kind, name, None).expect("an account");
    }
    app.relist_accounts();
    let flow = &mut app.runs.first_mut().flow;
    for role in std::iter::once(&mut flow.orchestrator).chain(&mut flow.roles) {
        role.agent = "claude".into();
    }
    Lightweight { app, _rx: rx, dir }
}

impl Lightweight {
    fn workspace(&self) -> u64 {
        self.app.runs.all()[0].workspace
    }

    fn set(&mut self, accounts: &Value, now: bool) -> FlowAccountSet {
        let args = json!({"workspace": self.workspace(), "accounts": accounts, "now": now});
        serde_json::from_value(ok(&mut self.app, "flow-account", &args)).expect("an answer")
    }

    fn refused(&mut self, args: &Value) -> Refused {
        refused(&mut self.app, "flow-account", args)
    }

    fn shells_ready(&self) {
        let panes: Vec<u64> = self.app.runs.all()[0].members.iter().map(|member| member.pane).collect();
        wait_until("the team's shells are at their prompt", || {
            panes.iter().all(|pane| self.app.projects.pane_by(*pane).is_some_and(Term::shell_in_foreground))
        });
    }
}

fn listed(app: &App) -> FlowRuns {
    app.flow_runs_state()
}

#[test]
fn what_cannot_be_changed_is_refused_with_why() {
    let mut team = with_accounts();
    let workspace = team.workspace();
    let cases = [
        (json!({"run": 999, "accounts": {"claude": "work"}}), "not-found", "run 999"),
        (
            json!({"run": 0, "workspace": workspace + 1, "accounts": {"claude": "work"}}),
            "malformed",
            "not in workspace",
        ),
        (json!({"workspace": workspace}), "malformed", "name at least one agent"),
        (json!({"workspace": workspace, "accounts": {"nobody": "work"}}), "malformed", "has no accounts"),
        (json!({"workspace": workspace, "accounts": {"claude": "nope"}}), "not-found", "nope"),
        (json!({"workspace": workspace, "accounts": {"codex": "work"}}), "conflict", "has no codex role"),
    ];
    for (args, code, says) in cases {
        let refused = team.refused(&args);
        assert_eq!(refused.code, code, "{args}: {}", refused.message);
        assert!(refused.message.contains(says), "{args}: {}", refused.message);
    }
    assert!(team.app.agents.restarts.team(0).is_none());
}

#[test]
fn a_workspace_without_a_run_is_refused() {
    let mut team = with_accounts();
    let workspace = team.workspace();
    team.app.runs.clear();

    let refused = team.refused(&json!({"workspace": workspace, "accounts": {"claude": "work"}}));

    assert_eq!(refused.code, "conflict");
    assert!(refused.message.contains("runs no flow"), "{}", refused.message);
}

#[test]
fn an_agent_of_the_team_cannot_change_its_own_team() {
    let mut team = with_accounts();
    let coder = team.app.runs.all()[0].pane_of("coder").expect("the coder");
    let head = json!({"caller": coder, "server": wire::server_token()});

    let refused = call_headed(&mut team.app, &head, "flow-account", &json!({"accounts": {"claude": "work"}}));

    let refused = refused.expect_err("refused");
    assert_eq!(refused.code, "conflict");
    assert!(refused.message.contains(&format!("pane {coder} is the coder of run 0")), "{}", refused.message);
}

#[test]
fn a_change_waits_then_asking_the_team_s_account_cancels_it_and_again_changes_nothing() {
    let mut team = with_accounts();

    let waiting = team.set(&json!({"claude": "work"}), false);
    assert_eq!((waiting.state.as_str(), waiting.changed), ("waiting", true));
    assert_eq!(waiting.workspace, team.workspace());
    let change = listed(&team.app).runs[0].account_change.clone().expect("the pending change");
    assert_eq!((change.accounts.get("claude").map(String::as_str), change.state.as_str()), (Some("work"), "waiting"));

    let cancelled = team.set(&json!({"claude": ""}), false);
    assert_eq!((cancelled.state.as_str(), cancelled.changed), ("cancelled", true));
    assert!(listed(&team.app).runs[0].account_change.is_none());

    let unchanged = team.set(&json!({"claude": ""}), false);
    assert_eq!((unchanged.state.as_str(), unchanged.changed), ("unchanged", false));
}

#[test]
fn now_restarts_the_team_s_shells_on_the_account_and_the_feed_names_it() {
    let mut team = with_accounts();
    team.shells_ready();
    assert!(listed(&team.app).runs[0].roles.iter().all(|role| role.account.is_none()));

    let restarted = team.set(&json!({"claude": "work"}), true);

    let run = &team.app.runs.all()[0];
    let claude = |role: &str| run.flow.role(role).is_some_and(|role| role.agent == "claude");
    let mut seats: Vec<u64> = run.members.iter().filter(|m| claude(&m.role)).map(|member| member.pane).collect();
    let mut panes = restarted.restarted.clone();
    seats.sort_unstable();
    panes.sort_unstable();
    assert_eq!((restarted.state.as_str(), &panes), ("restarted", &seats));
    for pane in seats {
        let pane = team.app.projects.pane_by(pane).expect("the same pane");
        assert_eq!((pane.generation(), pane.accounts().name(Known::Claude)), (1, Some("work")));
    }
    let runs = listed(&team.app);
    let claudes = runs.runs[0].roles.iter().filter(|role| claude(&role.role));
    assert!(claudes.clone().count() > 1 && claudes.into_iter().all(|role| role.account.as_deref() == Some("work")));
    assert!(runs.runs[0].account_change.is_none());
}

fn seat_kind(team: &mut Lightweight, role: &str, agent: &str) {
    let run = team.app.runs.first_mut();
    if let Some(found) = run.flow.roles.iter_mut().find(|found| found.name == role) {
        found.agent = agent.into();
    }
}

#[test]
fn one_agent_refused_leaves_the_others_as_they_were() {
    let mut team = with_accounts();
    seat_kind(&mut team, "tester", "codex");
    team.app.runs.first_mut().members.retain(|member| member.role != "tester");
    let workspace = team.workspace();

    let refused = team.refused(&json!({"workspace": workspace, "accounts": {"claude": "work", "codex": "work"}}));

    assert_eq!(refused.code, "conflict");
    assert!(refused.message.contains("no codex agent of run 0 is open"), "{}", refused.message);
    assert!(team.app.agents.restarts.team(0).is_none(), "claude does not wait either");
}

#[test]
fn a_now_that_cannot_start_is_answered_once_with_why() {
    let mut team = with_accounts();
    seat_kind(&mut team, "tester", "codex");
    team.set(&json!({"codex": "work"}), false);
    let gone = team.dir.path().join("accounts/codex/work");
    std::fs::remove_dir_all(&gone).expect("the account goes");
    let workspace = team.workspace();

    let refused = team.refused(&json!({"workspace": workspace, "accounts": {"claude": "work"}, "now": true}));

    assert_eq!(refused.code, "conflict");
    assert!(refused.message.contains("the codex account `work` is gone"), "{}", refused.message);
    assert!(team.app.agents.restarts.team(0).is_none());
}
