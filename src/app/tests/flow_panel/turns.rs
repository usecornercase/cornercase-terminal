use super::*;
use crate::control::heavy::{HeavyRequest, HeavyTake, HeavyTurn};
use crate::os::memory::Memory;
use crate::text::GB;
use crate::ui::flow::State;

const ELSEWHERE: u64 = 31;
const TESTER: u64 = 32;
const BY_HAND: u64 = 33;

fn heavy(app: &mut App, client: u64, caller: Option<u64>, request: HeavyRequest) {
    let text = serde_json::to_string(&wire::Request {
        caller,
        server: Some(wire::server_token().to_string()),
        contract: Some(1),
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: Command::Heavy(request),
    })
    .expect("json");
    app.request(client, &text, Some(AREA), Instant::now());
    app.take_answers();
}

fn take(app: &mut App, client: u64, caller: Option<u64>) {
    let command = vec!["sh".into(), "-c".into(), "./test".into()];
    heavy(app, client, caller, HeavyRequest::Take(HeavyTake { command, pid: 4242, ..HeavyTake::default() }));
}

fn waiting_tester() -> (App, Receiver<AppEvent>, TempDir) {
    let (mut app, rx, dir) = team();
    app.machines.memory.read = || Ok(Memory { total: 64 * GB, available: 48 * GB });
    app.machines.heavy.measure = |roots| roots.iter().map(|(turn, _)| (*turn, Some(GB))).collect();
    take(&mut app, ELSEWHERE, None);
    let tester = pane(&app, "tester");
    take(&mut app, TESTER, Some(tester));
    (app, rx, dir)
}

fn tester_state(app: &App) -> State {
    let view = app.flow_view(Instant::now(), None).expect("a view");
    view.team.iter().find(|member| member.role == "tester").expect("the tester").state
}

fn turns(app: &App) -> Vec<(String, Option<wire::RoleTurn>)> {
    let runs = app.flow_runs_state().runs;
    runs[0].roles.iter().map(|role| (role.role.clone(), role.turn.clone())).collect()
}

fn tester_turn(app: &App) -> Option<wire::RoleTurn> {
    turns(app).into_iter().find(|(role, _)| role == "tester").and_then(|(_, turn)| turn)
}

#[test]
fn a_role_whose_command_waits_for_a_turn_says_so() {
    let (mut app, _rx, _dir) = waiting_tester();

    assert!(matches!(tester_state(&app), State::Waits(_)), "{:?}", tester_state(&app));
    assert_eq!(tester_turn(&app), Some(wire::RoleTurn { turn: 2, state: "waiting".into() }));
    app.show_flow();
    spot(&mut app, "waiting");
}

#[test]
fn a_turn_started_by_hand_is_running_and_shows_the_agent_again() {
    let (mut app, _rx, _dir) = waiting_tester();

    heavy(&mut app, BY_HAND, None, HeavyRequest::Start(HeavyTurn { turn: 2 }));

    assert!(matches!(tester_state(&app), State::Agent(_)), "{:?}", tester_state(&app));
    assert_eq!(tester_turn(&app), Some(wire::RoleTurn { turn: 2, state: "running".into() }));
    app.show_flow();
    assert_eq!(spots(&mut app, "waiting"), Vec::<Position>::new());
}

#[test]
fn a_turn_whose_connection_closed_leaves_the_role_without_one() {
    let (mut app, _rx, _dir) = waiting_tester();

    app.forget(TESTER);

    assert!(matches!(tester_state(&app), State::Agent(_)), "{:?}", tester_state(&app));
    let left: Vec<String> = turns(&app).into_iter().filter(|(_, turn)| turn.is_some()).map(|(role, _)| role).collect();
    assert!(left.is_empty(), "{left:?}");
}
