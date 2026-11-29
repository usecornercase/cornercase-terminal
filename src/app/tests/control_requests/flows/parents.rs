use super::*;

fn pair() -> wire::FlowRun {
    wire::FlowRun { name: "Pair".into(), prompt: "Fix the login form".into(), ..wire::FlowRun::default() }
}

fn run_from(team: &mut Team, caller: Option<u64>) -> RunInfo {
    run_with(team, caller, pair())
}

fn run_with(team: &mut Team, caller: Option<u64>, run: wire::FlowRun) -> RunInfo {
    ask(&mut team.app, caller, Command::FlowRun(run));
    match answered(&mut team.app, &team.rx, "the flow's tabs are open") {
        Response::Ok(value) => serde_json::from_value(value).expect("the run"),
        Response::Error(message) => panic!("the flow did not start: {message}"),
    }
}

fn folds(app: &App, run: &RunInfo) -> Vec<bool> {
    run.members.iter().map(|m| pane(app, m.pane).collapsed()).collect()
}

fn parents(app: &App, run: &RunInfo) -> Vec<(String, Option<u64>)> {
    run.members.iter().map(|m| (m.role.clone(), pane(app, m.pane).parent.as_ref().map(|p| p.pane))).collect()
}

#[test]
fn every_member_of_a_run_started_from_outside_hangs_from_the_orchestrator() {
    let mut team = Team::new();

    let run = run_from(&mut team, None);

    let own = run.members[0].pane;
    let expected =
        [(ORCHESTRATOR.to_string(), None), ("coder".to_string(), Some(own)), ("reviewer".to_string(), Some(own))];
    assert_eq!(parents(&team.app, &run), expected);
}

#[test]
fn a_run_started_from_a_pane_hangs_its_orchestrator_from_that_pane() {
    let mut team = Team::new();
    let caller = first(&team.app);

    let run = run_from(&mut team, Some(caller));

    let own = run.members[0].pane;
    let expected = [
        (ORCHESTRATOR.to_string(), Some(caller)),
        ("coder".to_string(), Some(own)),
        ("reviewer".to_string(), Some(own)),
    ];
    assert_eq!(parents(&team.app, &run), expected);
}

#[test]
fn a_folded_run_folds_its_orchestrator_and_no_member() {
    let mut team = Team::new();

    let run = run_with(&mut team, None, wire::FlowRun { folded: true, ..pair() });

    assert_eq!(folds(&team.app, &run), [true, false, false]);
}

#[test]
fn a_folded_run_on_an_issue_folds_its_orchestrator() {
    let (mut team, _gh) = on_an_issue();

    let run = run_with(&mut team, None, wire::FlowRun { issue: Some("#7".into()), folded: true, ..pair() });

    assert_eq!(folds(&team.app, &run), [true, false, false]);
}

#[test]
fn restored_members_hang_from_the_restored_orchestrator() {
    let mut team = Team::new();
    run_from(&mut team, None);
    let saved = team.app.state();
    let (mut again, _rx) = new_app(team.config.path().join("config.json"));

    assert!(again.restore(&saved, AREA));

    let own = again.runs.all()[0].pane_of(ORCHESTRATOR).expect("the orchestrator");
    let members: Vec<(String, Option<u64>)> = again.runs.all()[0]
        .members
        .iter()
        .map(|m| (m.role.clone(), pane(&again, m.pane).parent.as_ref().map(|p| p.pane)))
        .collect();
    let expected =
        [(ORCHESTRATOR.to_string(), None), ("coder".to_string(), Some(own)), ("reviewer".to_string(), Some(own))];
    assert_eq!(members, expected);
}
