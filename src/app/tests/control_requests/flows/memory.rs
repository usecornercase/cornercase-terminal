use serde_json::Value;

use super::*;
use crate::control::Machines;
use crate::text::GB;

fn heavy() -> Flow {
    Flow { name: "Heavy".into(), memory: Some("3GB".into()), ..pair() }
}

fn here_memory(team: &mut Team) -> Value {
    let listed = value(&mut team.app, None, Command::Machines(Machines::List));
    listed["here"]["memory"].clone()
}

fn save_heavy(team: &mut Team) {
    let flows = paths::flows(team.app.config_file.path());
    store::save(&flows, &heavy(), None).expect("save the flow");
    team.app.refresh_flows();
}

fn counted(memory: &Value) -> (Option<u64>, Option<u64>) {
    (memory["reserved"].as_u64(), memory["growing"].as_u64())
}

fn started_heavy(team: &mut Team) {
    save_heavy(team);
    match team.run("Heavy", None) {
        Response::Ok(_) => {}
        Response::Error(message) => panic!("the flow did not start: {message}"),
    }
}

#[test]
fn a_run_of_this_computer_counts_what_its_flow_reserved_until_it_ends() {
    let mut team = Team::new();
    assert_eq!(
        (here_memory(&mut team)["reserved"].as_u64(), here_memory(&mut team)["growing"].as_u64()),
        (Some(0), Some(0))
    );

    started_heavy(&mut team);

    let memory = here_memory(&mut team);
    assert_eq!((memory["reserved"].as_u64(), memory["growing"].as_u64()), (Some(3 * GB), Some(3 * GB)));

    team.app.runs.first_mut().ended = Some("fix-login".into());

    let memory = here_memory(&mut team);
    assert_eq!((memory["reserved"].as_u64(), memory["growing"].as_u64()), (Some(0), Some(0)));
}

#[test]
fn a_run_without_a_memory_of_its_own_counts_the_default() {
    let mut team = Team::new();
    team.app.config.default_memory = "2GB".into();
    team.started();

    let memory = here_memory(&mut team);

    assert_eq!(memory["reserved"].as_u64(), Some(2 * GB));
}

fn counted_before_it_opens(team: &mut Team, run: wire::FlowRun) {
    ask(&mut team.app, None, Command::FlowRun(run));

    assert!(team.app.runs.all().is_empty());
    assert_eq!(counted(&here_memory(team)), (Some(3 * GB), Some(3 * GB)));
    answered(&mut team.app, &team.rx, "the flow's tabs are open");
}

#[test]
fn a_run_whose_worktrees_are_still_being_made_counts_as_growing() {
    let mut team = Team::new();
    save_heavy(&mut team);

    counted_before_it_opens(
        &mut team,
        wire::FlowRun { name: "Heavy".into(), prompt: "x".into(), ..Default::default() },
    );

    assert_eq!(counted(&here_memory(&mut team)), (Some(3 * GB), Some(3 * GB)));
}

#[test]
fn a_run_whose_issue_is_still_being_read_counts_as_growing() {
    let (mut team, _gh) = on_an_issue();
    save_heavy(&mut team);

    counted_before_it_opens(
        &mut team,
        wire::FlowRun { name: "Heavy".into(), issue: Some("#7".into()), ..Default::default() },
    );
}

fn auto_run(team: &mut Team) -> Response {
    let run =
        wire::FlowRun { name: "Heavy".into(), prompt: "x".into(), machine: Some("auto".into()), ..Default::default() };
    ask(&mut team.app, None, Command::FlowRun(run));
    answered(&mut team.app, &team.rx, "the auto run is answered")
}

#[test]
fn the_runs_of_this_computer_make_its_room_smaller_for_auto() {
    let mut team = Team::new();
    started_heavy(&mut team);

    assert!(matches!(auto_run(&mut team), Response::Ok(_)));
    let refused = error(auto_run(&mut team));

    assert_eq!(refused, "no machine has 3 GB free (best: this computer, 0 KB)");
    assert_eq!(team.app.runs.all().len(), 2);
}
