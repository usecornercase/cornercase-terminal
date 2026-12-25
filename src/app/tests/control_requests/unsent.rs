use super::*;
use crate::agents::launch::{CONFIRM_EVERY, Launch};
use crate::app::WATCH_AGENTS_EVERY;

pub(super) const GIVES_UP: Duration = Duration::from_millis(100);
pub(super) const RETRIES: Duration = Duration::from_secs(1);

fn start_with_prompt(agent: &mut Agent, wait: bool) {
    let start = wire::Start {
        agent: Some("claude".into()),
        name: Some("fixer".into()),
        prompt: Some("fix the login".into()),
        wait,
        ..wire::Start::default()
    };
    ask(&mut agent.app, None, Command::Start(start));
}

pub(super) fn quicken(agent: &mut Agent, every: Duration) {
    agent.refreshing("the launch exists", |app| !app.agents.launches.list().is_empty());
    let panes: Vec<u64> = agent.app.agents.launches.list().iter().map(|launch| launch.term).collect();
    for pane in panes {
        for launch in agent.app.agents.launches.of_pane_mut(pane) {
            assert_eq!(launch.confirm, Some(CONFIRM_EVERY), "a launch with a prompt confirms by default");
            launch.confirm = Some(every);
        }
    }
}

#[test]
fn a_start_whose_prompt_is_never_taken_answers_unsent_with_a_warning() {
    let mut agent = Agent::new();
    agent.fake.signal("deaf");
    start_with_prompt(&mut agent, false);
    quicken(&mut agent, GIVES_UP);

    let answer = done(agent.answered("the start answers"));

    assert_eq!(answer.unsent, Some(true));
    let pane = answer.ids.pane.expect("its pane");
    let warning = answer.warning.expect("a warning");
    assert!(warning.contains(&format!("cornercase keys --pane {pane} enter")), "{warning}");
}

#[test]
fn a_waiting_start_whose_prompt_is_never_taken_fails_with_that_text() {
    let mut agent = Agent::new();
    agent.fake.signal("deaf");
    start_with_prompt(&mut agent, true);
    quicken(&mut agent, GIVES_UP);

    let message = error(agent.answered("the start fails"));

    assert!(message.contains("did not take its prompt"), "{message}");
}

#[test]
fn a_prompt_waits_until_the_agent_has_been_read_since_it_drew() {
    let mut agent = Agent::new();
    start_with_prompt(&mut agent, false);
    let stage = |app: &App| app.agents.launches.list().first().map(Launch::stage);
    agent.refreshing("the command is typed", |app| stage(app) == Some("agent"));
    let pane = agent.app.agents.launches.list()[0].term;
    agent.app.agents.set_watched(Some(Instant::now()));
    pump_until(&mut agent.app, &agent.rx, "the agent drew its input box", |app| {
        let emulator = &super::pane(app, pane).emulator;
        emulator.bracketed_paste() && emulator.text().is_ok_and(|text| text.contains('❯'))
    });
    let drew = Instant::now();
    agent.app.agents.set_watched(Some(drew.checked_sub(Duration::from_secs(1)).expect("an earlier time")));

    agent.app.refresh(drew + WATCH_AGENTS_EVERY);
    let unread = stage(&agent.app);
    agent.app.refresh(drew + WATCH_AGENTS_EVERY + GIVES_UP);

    assert_eq!((unread, stage(&agent.app)), (Some("agent"), Some("submit")));
}

#[test]
fn a_start_answers_once_its_prompt_is_taken() {
    let mut agent = Agent::new();
    start_with_prompt(&mut agent, false);

    let answer = done(agent.answered("the start answers"));

    assert_eq!(answer.unsent, None);
    let pane = answer.ids.pane.expect("its pane");
    assert!(super::pane(&agent.app, pane).context.prompted().is_some());
}

#[test]
fn a_line_typed_while_the_agent_has_bracketed_paste_on_reaches_it() {
    let mut agent = Agent::new();
    let id = agent.start(None);
    agent.app.show(Item::Pane(id)).expect("the agent's pane shows");
    agent.refreshing("the agent turns bracketed paste on", |app| pane(app, id).emulator.bracketed_paste());

    type_line(&mut agent.app, "also the footer");

    agent.refreshing("the line is taken", |app| pane(app, id).context.prompted().is_some());
    agent.finish();
}
