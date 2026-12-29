#![cfg(unix)]

use rstest::rstest;

use super::super::close_agent::{agent, child, running, tabs, team};
use super::super::worktrees_dialog::{Setup, alive, commit_in, path_of, with};
use super::*;
use crate::control::arrange::AgentClosing;
use crate::project::split::Dir;

fn close_agent(pane: u64, check: bool) -> Command {
    Command::CloseAgent(wire::CloseAgent { pane, check, ..wire::CloseAgent::default() })
}

fn closing(response: Response) -> AgentClosing {
    match response {
        Response::Ok(value) => serde_json::from_value(value).expect("an agent closing"),
        Response::Error(message) => panic!("close-agent was refused: {message}"),
    }
}

fn in_worktree() -> (Setup, u64, PathBuf) {
    let mut s = with(&["wt"]);
    let pane = agent(&mut s.app, 1, 0);
    let path = path_of(&s, "wt");
    (s, pane, path)
}

fn untouched(s: &Setup, path: &Path) -> bool {
    alive(&s.app, path) && path.exists()
}

#[test]
fn check_stops_nothing() {
    let (mut s, pane, path) = in_worktree();
    tabs(&mut s.app, 1, 1);
    std::fs::write(path.join("notes.txt"), "draft").expect("write file");

    let found = closing(now(&mut s.app, None, close_agent(pane, true)));

    assert_eq!((found.pane, found.agent.as_deref(), found.closed), (pane, Some("claude"), false));
    assert_eq!((found.removes, found.branches.len(), found.tabs.len(), found.stops.len()), (None, 0, 1, 1));
    assert!(untouched(&s, &path));
}

#[rstest]
#[case::a_shell(false, "conflict")]
#[case::a_pane_that_is_not_there(true, "not-found")]
fn a_shell_pane_is_refused(#[case] missing: bool, #[case] code: &str) {
    let (mut app, _rx, _dirs) = app_with(1);
    let pane = if missing { 999 } else { app.projects[0].workspaces[0].tabs[0].panes[0].id };

    let refused = refused(&mut app, "close-agent", &json!({"pane": pane}));

    assert_eq!(refused.code, code, "{}", refused.message);
    assert_eq!(app.projects[0].workspaces[0].tabs.len(), 1);
}

#[test]
fn a_pane_without_a_worktree_closes_its_tab_and_keeps_the_others() {
    let (mut app, rx, _dirs) = app_with(1);
    tabs(&mut app, 0, 1);
    let pane = agent(&mut app, 0, 1);
    let other = app.projects[0].workspaces[0].tabs[0].id;

    let closed = closing(now(&mut app, None, close_agent(pane, false)));

    assert_eq!((closed.removes, closed.closed, closed.stops.len()), (None, true, 1));
    pump_until(&mut app, &rx, "the agent's tab goes", |a| a.projects[0].workspaces[0].tabs.len() == 1);
    assert_eq!(app.projects[0].workspaces[0].tabs[0].id, other);
}

#[test]
fn an_agent_in_its_own_worktree_closes_its_tabs_and_keeps_the_worktree() {
    let (mut s, pane, path) = in_worktree();
    tabs(&mut s.app, 1, 1);
    std::fs::write(path.join("notes.txt"), "draft").expect("write file");
    commit_in(&path);
    let everything =
        wire::CloseAgent { pane, force: true, unlock: true, delete_branch: true, ..wire::CloseAgent::default() };

    let closed = closing(now(&mut s.app, None, Command::CloseAgent(everything)));

    assert_eq!((closed.closed, closed.removes, closed.branches.len()), (true, None, 0));
    pump_until(&mut s.app, &s.rx, "the tabs go", |a| a.projects[0].workspaces[1].tabs.len() == 1);
    assert_eq!(s.app.projects[0].workspaces.len(), 2);
    assert!(path.join("notes.txt").exists() && branch_exists(s.repo.path(), "wt"));
}

#[test]
fn a_run_member_closes_its_team_and_names_the_run() {
    let mut s = with(&["wt", "coder"]);
    let (lead, coder, kid) = team(&mut s);
    let run = s.app.runs.all()[0].id;

    let closed = closing(now(&mut s.app, None, close_agent(coder, false)));

    let panes = |refs: &[crate::control::arrange::PaneRef]| refs.iter().map(|r| r.pane).collect::<Vec<_>>();
    assert_eq!((closed.run, closed.closed, closed.removes), (Some(run), true, None));
    let stops = panes(&closed.stops);
    assert!(stops.contains(&lead) && stops.contains(&coder) && !stops.contains(&kid), "{stops:?}");
    assert_eq!(panes(&closed.keeps), [kid]);
    let warning =
        format!("the flow run ended; use agents close --workspace {} or --keep to keep it to reopen", closed.workspace);
    assert_eq!(closed.warning.as_deref(), Some(warning.as_str()));
    assert!(path_of(&s, "coder").exists());
}

#[test]
fn keeping_the_run_closes_the_team_without_the_warning() {
    let mut s = with(&["wt", "coder"]);
    let (_, coder, _) = team(&mut s);
    let request = wire::CloseAgent { pane: coder, keep: true, ..wire::CloseAgent::default() };

    let closed = closing(now(&mut s.app, None, Command::CloseAgent(request)));

    assert!(closed.closed && closed.run.is_some());
    assert_eq!(closed.warning, None);
}

mod bounded {
    use super::*;

    fn checked(app: &mut App, pane: u64) -> (Vec<u64>, Vec<u64>) {
        let found = closing(now(app, None, close_agent(pane, true)));
        (found.tabs, found.stops.iter().map(|stop| stop.pane).collect())
    }

    fn bounded(pane: u64, tabs: Option<Vec<u64>>, stops: Option<Vec<u64>>) -> Command {
        Command::CloseAgent(wire::CloseAgent { pane, tabs, stops, ..wire::CloseAgent::default() })
    }

    fn two_tabs() -> (App, Receiver<AppEvent>, Vec<TempDir>, u64) {
        let (mut app, rx, dirs) = app_with(1);
        tabs(&mut app, 0, 1);
        let pane = agent(&mut app, 0, 1);
        (app, rx, dirs, pane)
    }

    #[test]
    fn with_the_checked_plan_it_closes() {
        let (mut app, rx, _dirs, pane) = two_tabs();
        let (tabs, stops) = checked(&mut app, pane);

        let closed = closing(now(&mut app, None, bounded(pane, Some(tabs), Some(stops))));

        assert!(closed.closed);
        pump_until(&mut app, &rx, "the agent's tab goes", |a| a.projects[0].workspaces[0].tabs.len() == 1);
    }

    #[test]
    fn a_child_started_after_the_check_refuses_it_and_closes_nothing() {
        let (mut app, _rx, _dirs, pane) = two_tabs();
        let (tabs, _) = checked(&mut app, pane);
        let kid = child(&mut app, (0, 0), pane);
        let new = app.projects[0].workspaces[0].tabs[0].id;

        let refused = refused(&mut app, "close-agent", &json!({"pane": pane, "keep": true, "tabs": tabs}));

        assert_eq!(refused.code, "conflict");
        assert!(refused.message.contains(&format!("close tab {new}, which was not confirmed")), "{}", refused.message);
        assert!(refused.message.contains("nothing was closed"), "{}", refused.message);
        assert!(running(&app, pane) && running(&app, kid));
        assert_eq!(app.agents.closed.count(app.projects[0].workspaces[0].id), 0);
        assert!(!app.agents.closed.closing(pane) && !app.agents.closed.closing(kid));
    }

    #[rstest]
    #[case::bounded_by_its_tabs("tabs", true)]
    #[case::bounded_by_its_stops("stops", false)]
    fn a_pane_split_into_a_confirmed_tab_is_caught_by_the_stops(#[case] bound: &str, #[case] closes: bool) {
        let (mut app, rx, _dirs, pane) = two_tabs();
        let (tabs, stops) = checked(&mut app, pane);
        let split = app.split_pane(pane, Dir::Right, AREA, false).expect("split").expect("a new pane");
        let confirmed = if bound == "tabs" { tabs } else { stops };

        let answer = call(&mut app, "close-agent", &json!({"pane": pane, bound: confirmed}));

        assert_eq!(answer.is_ok(), closes);
        match answer {
            Ok(_) => refreshing(&mut app, &rx, "the split pane closes", |app| !running(app, split)),
            Err(refusal) => {
                assert!(running(&app, split));
                assert!(refusal.message.contains(&format!("stop pane {split}")), "{}", refusal.message);
            }
        }
    }

    #[test]
    fn a_plan_that_shrank_closes_what_is_left() {
        let (mut app, rx, _dirs, pane) = two_tabs();
        let kid = child(&mut app, (0, 0), pane);
        let (tabs, stops) = checked(&mut app, pane);
        app.projects.pane_by_mut(kid).expect("the child").kill();
        pump_until(&mut app, &rx, "the child goes", |a| a.projects.pane_by(kid).is_none());

        let closed = closing(now(&mut app, None, bounded(pane, Some(tabs), Some(stops))));

        assert_eq!((closed.closed, closed.tabs.len()), (true, 1));
    }

    #[test]
    fn a_check_ignores_its_bound() {
        let (mut app, _rx, _dirs, pane) = two_tabs();

        let found = closing(now(
            &mut app,
            None,
            Command::CloseAgent(wire::CloseAgent {
                pane,
                check: true,
                keep: true,
                tabs: Some(Vec::new()),
                ..wire::CloseAgent::default()
            }),
        ));

        assert_eq!((found.closed, found.closed_agents), (false, 0));
        assert!(running(&app, pane));
        assert_eq!(app.agents.closed.count(found.workspace), 0);
    }
}
