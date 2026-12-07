#![cfg(unix)]

use super::agents::in_status;
use super::*;
use crate::agents::activity::Activity;
use crate::agents::parent::By;

const TALL: Rect = Rect { x: 0, y: 0, width: 100, height: 40 };

fn start(folded: bool, placed: bool) -> wire::Start {
    wire::Start { agent: Some("claude".into()), name: Some("lead".into()), placed, folded, ..wire::Start::default() }
}

fn started(agent: &mut Agent, folded: bool) -> u64 {
    started_with(agent, start(folded, false))
}

fn started_with(agent: &mut Agent, start: wire::Start) -> u64 {
    ask(&mut agent.app, None, Command::Start(start));
    done(agent.answered("the agent is ready")).ids.pane.expect("the agent's pane")
}

fn seen(agent: &mut Agent, pane: u64) {
    agent.refreshing("the agent is seen", |app| super::pane(app, pane).agent_pid.is_some());
}

fn listed(agent: &mut Agent, pane: u64) {
    let term = agent.app.projects.pane_by_mut(pane).expect("the pane");
    term.agent.follow(Some(crate::agents::Known::Claude.name()));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
}

fn child_of(agent: &mut Agent, parent: u64) -> u64 {
    let child = done(now(&mut agent.app, Some(parent), new_tab(None))).ids.pane.expect("the child's pane");
    listed(agent, child);
    child
}

fn rows(agent: &mut Agent) -> Vec<(Option<bool>, usize)> {
    render(&mut agent.app, TALL);
    agent.app.agents_view().entries.into_iter().map(|entry| (entry.fold, entry.hidden)).collect()
}

#[test]
fn an_agent_started_folded_says_so_from_its_first_status() {
    let mut agent = Agent::new();

    let pane = done(now(&mut agent.app, None, Command::Start(start(true, true)))).ids.pane.expect("the pane");

    assert_eq!(super::pane(&agent.app, pane).fold, Some(By::Start));
    assert!(in_status(&mut agent.app, pane).collapsed);
}

#[test]
fn the_fold_becomes_the_agents_own_once_it_is_seen() {
    let mut agent = Agent::new();
    let pane = started_with(&mut agent, wire::Start { prompt: Some("fix the login".into()), ..start(true, false) });

    seen(&mut agent, pane);

    let term = super::pane(&agent.app, pane);
    assert!(matches!(term.fold, Some(By::Agent(_) | By::Conversation(_))), "{:?}", term.fold);
    assert!(term.collapsed());
    agent.refreshing("the fold is kept with its conversation", |app| super::pane(app, pane).kept_fold());
}

#[test]
fn the_agents_it_starts_are_hidden_under_it_until_it_is_expanded() {
    let mut agent = Agent::new();
    agent.app.config.agents_section = true;
    let parent = started(&mut agent, true);
    seen(&mut agent, parent);
    listed(&mut agent, parent);

    child_of(&mut agent, parent);
    assert_eq!(rows(&mut agent), [(Some(true), 1)]);

    ok(&mut agent.app, "expand", &json!({"item": {"pane": parent}}));
    assert!(!pane(&agent.app, parent).collapsed());
    assert_eq!(rows(&mut agent), [(Some(false), 0), (None, 0)]);
}

#[test]
fn a_start_without_it_is_expanded() {
    let mut agent = Agent::new();

    let pane = started(&mut agent, false);

    assert_eq!(super::pane(&agent.app, pane).fold, None);
    let info = serde_json::to_value(in_status(&mut agent.app, pane)).expect("the pane's JSON");
    assert!(info.get("collapsed").is_none(), "{info}");
}

#[rstest::rstest]
#[case::that_never_starts("true", &[])]
#[case::it_does_not_recognise("command", &["sh", "-c", "printf ready; exec sleep 30"])]
fn an_agent_leaves_no_fold_waiting_once_its_launch_ends(#[case] command: &str, #[case] args: &[&str]) {
    let mut agent = Agent::new();
    agent.app.config.agent_commands.insert("claude".into(), command.into());
    agent.app.config.agent_args.insert("claude".into(), args.iter().map(ToString::to_string).collect());

    let pane = done(now(&mut agent.app, None, Command::Start(start(true, true)))).ids.pane.expect("the pane");
    agent.refreshing("the launch ends", |app| app.agents.launches.list().iter().all(|launch| launch.term != pane));

    assert_eq!(super::pane(&agent.app, pane).fold, None);
}
