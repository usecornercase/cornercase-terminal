#![cfg(unix)]

use std::collections::HashSet;

use super::close_agent::{agent, running, tabs};
use super::*;
use crate::agents::activity::{Activity, Status};
use crate::agents::{AgentState, Known};
use crate::app::agent_sleep::Origin;
use crate::state::TabState;

pub(super) fn resumable(app: &mut App, w: usize, t: usize) -> u64 {
    let pane = agent(app, w, t);
    let state = AgentState { kind: "claude".into(), conversation: "s1".into(), mode: None, account: None };
    app.projects.pane_by_mut(pane).expect("the agent").resume = Some(state);
    pane
}

pub(super) fn off_screen() -> (App, Receiver<AppEvent>, Vec<TempDir>, u64) {
    let (mut app, rx, dirs, pane) = off_screen_without_its_agent();
    agent_in_front(&mut app, pane);
    (app, rx, dirs, pane)
}

fn off_screen_without_its_agent() -> (App, Receiver<AppEvent>, Vec<TempDir>, u64) {
    let (mut app, rx, dirs) = app_with(1);
    app.config.agent_commands.insert("claude".into(), "/nonexistent/claude".into());
    tabs(&mut app, 0, 1);
    let pane = resumable(&mut app, 0, 0);
    app.projects[0].workspaces[0].active = 1;
    (app, rx, dirs, pane)
}

fn agent_in_front(app: &mut App, pane: u64) {
    write_to(app, pane, "/bin/sleep 600\n");
    wait_until("the agent's stand-in is in front", || {
        let term = app.projects.pane_by(pane).expect("the pane");
        term.foreground_pid().is_some_and(|pid| Some(pid) != term.shell_pid())
    });
}

pub(super) fn asleep(app: &App, pane: u64) -> bool {
    app.projects.pane_by(pane).is_some_and(Term::asleep)
}

pub(super) fn put_to_sleep(app: &mut App, rx: &Receiver<AppEvent>, pane: u64) {
    app.ask_sleep(vec![pane], Origin::Window, Instant::now());
    pump_until(app, rx, "the agent sleeps", |app| asleep(app, pane));
}

mod sleeping {
    use super::*;

    #[test]
    fn an_idle_agent_off_screen_sleeps_and_its_shell_ends() {
        let (mut app, rx, _dirs, pane) = off_screen();
        let shell = app.projects.pane_by(pane).and_then(Term::shell_pid).expect("a shell");

        put_to_sleep(&mut app, &rx, pane);

        assert!(!running(&app, pane));
        wait_until("the shell ends", || !process::alive(shell));
        assert!(toast(&app).is_some_and(|text| text.starts_with("claude is asleep")), "{:?}", toast(&app));
    }

    #[test]
    fn what_the_agent_started_ends_with_it() {
        let (mut app, rx, _dirs, pane) = off_screen_without_its_agent();
        write_to(&mut app, pane, "/bin/sh -c '/bin/sleep 301; :'\n");
        wait_until("the agent and its child run", || shell_runs(&app, pane).len() == 2);
        let runs = shell_runs(&app, pane);
        let agent = *runs.iter().find(|&&pid| !process::descendants(pid).is_empty()).expect("the agent");
        let child = *runs.iter().find(|&&pid| pid != agent).expect("its child");
        app.projects.pane_by_mut(pane).expect("the agent").agent_pid = Some(agent);

        put_to_sleep(&mut app, &rx, pane);

        wait_until("the agent's child ends", || !process::running(child, None));
        wait_until("the agent ends", || !process::running(agent, None));
    }

    #[test]
    fn a_sleeping_agent_keeps_its_status_and_its_conversation() {
        let (mut app, rx, _dirs, pane) = off_screen();

        put_to_sleep(&mut app, &rx, pane);

        let term = app.projects.pane_by(pane).expect("the pane");
        assert_eq!(term.agent.status(), Some(Status::Idle));
        assert_eq!(term.resume.as_ref().map(|agent| agent.conversation.as_str()), Some("s1"));
    }

    #[test]
    fn a_sleeping_agent_is_saved_asleep() {
        let (mut app, rx, _dirs, pane) = off_screen();

        put_to_sleep(&mut app, &rx, pane);

        let saved = TabState::of(&app.projects[0].workspaces[0].tabs[0], &HashSet::new());
        assert!(saved.panes[0].asleep);
    }
}

fn write_to(app: &mut App, pane: u64, line: &str) {
    assert!(app.projects.pane_by_mut(pane).expect("the pane").write(line.as_bytes()));
}

fn shell_runs(app: &App, pane: u64) -> Vec<i32> {
    let shell = app.projects.pane_by(pane).and_then(Term::shell_pid).expect("a shell");
    process::descendants(shell)
}

mod refusing {
    use super::*;
    use crate::app::agent_sleep::{Check, Checked};
    use crate::test_util::{fake_program, free_port};

    fn refused(app: &mut App, rx: &Receiver<AppEvent>, pane: u64) -> String {
        app.ask_sleep(vec![pane], Origin::Window, Instant::now());
        pump_until(app, rx, "the check ends", |app| toast(app).is_some() || asleep(app, pane));
        assert!(!asleep(app, pane));
        toast(app).unwrap_or_default().to_string()
    }

    fn update(app: &mut App, pane: u64, activity: Activity) {
        app.projects.pane_by_mut(pane).expect("the agent").agent.update(Some(activity), true, Instant::now());
    }

    fn checked(pane: u64, generation: u32, scan: bool) -> Checked {
        let check = Check { panes: vec![(pane, generation)], origin: Origin::Window, skipped: Vec::new() };
        Checked { check, scan: scan.then(Default::default) }
    }

    #[test]
    fn an_agent_whose_ports_cannot_be_read_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        app.agents.sleeps.ports = |_, _| Err("cannot read the TCP table".into());

        assert_eq!(refused(&mut app, &rx, pane), "claude: cornercase could not check its ports and processes");
    }

    #[test]
    fn a_waiting_agent_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        update(&mut app, pane, Activity::Waiting);

        assert_eq!(refused(&mut app, &rx, pane), "claude: waits for an answer");
    }

    #[test]
    fn an_agent_being_resumed_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        app.projects.pane_by_mut(pane).expect("the agent").resuming = Some(Instant::now() + Duration::from_secs(60));

        assert_eq!(refused(&mut app, &rx, pane), "claude: its agent is being started or resumed");
    }

    #[test]
    fn an_agent_with_subagents_at_work_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        update(&mut app, pane, Activity::Subagents);

        assert_eq!(refused(&mut app, &rx, pane), "claude: has subagents at work");
    }

    #[test]
    fn a_command_in_the_background_keeps_it_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        update(&mut app, pane, Activity::Shell);

        assert_eq!(refused(&mut app, &rx, pane), "claude: has a command running in the background");
    }

    #[test]
    fn opencode_never_sleeps() {
        let (mut app, rx, _dirs, pane) = off_screen();
        let term = app.projects.pane_by_mut(pane).expect("the agent");
        term.agent.follow(Some("opencode"));
        term.agent.update(Some(Activity::Idle), true, Instant::now());
        term.resume.as_mut().expect("a conversation").kind = "opencode".into();

        assert_eq!(refused(&mut app, &rx, pane), "opencode: opencode cannot resume a conversation");
    }

    #[test]
    fn a_draft_keeps_it_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        app.projects.pane_by_mut(pane).expect("the agent").typed_text("half a thought");

        assert_eq!(refused(&mut app, &rx, pane), "claude: holds a draft");
    }

    #[test]
    fn a_job_the_shell_runs_beside_the_agent_keeps_it_awake() {
        let (mut app, rx, _dirs, pane) = off_screen_without_its_agent();
        write_to(&mut app, pane, "/bin/sleep 300 &\n");
        wait_until("the job runs", || !shell_runs(&app, pane).is_empty());
        agent_in_front(&mut app, pane);

        assert_eq!(refused(&mut app, &rx, pane), "claude: its shell runs something besides the agent");
        assert_ne!(shell_runs(&app, pane), Vec::<i32>::new(), "the job still runs");
    }

    #[test]
    fn a_port_a_program_of_the_pane_listens_on_keeps_it_awake() {
        let bin = TempDir::new();
        let server = fake_program(bin.path(), "server");
        std::fs::write(server.with_extension("forward"), "").expect("forward");
        std::fs::write(server.with_extension("hold"), "").expect("hold");
        let port = free_port();
        let (mut app, rx, _dirs, pane) = off_screen_without_its_agent();
        write_to(&mut app, pane, &format!("{} -L 127.0.0.1:{port}:x:1 &\n", server.display()));
        wait_until("it listens", || std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
        agent_in_front(&mut app, pane);

        assert_eq!(refused(&mut app, &rx, pane), format!("claude: a program it started listens on port {port}"));
        let _ = std::fs::remove_file(server.with_extension("hold"));
    }

    #[test]
    fn a_check_that_fails_puts_nothing_to_sleep() {
        let (mut app, _rx, _dirs, pane) = off_screen();
        let generation = app.projects.pane_by(pane).expect("the agent").generation();

        app.sleep_checked(checked(pane, generation, false), Instant::now());

        assert!(!asleep(&app, pane));
        assert_eq!(toast(&app), Some("claude: cornercase could not check its ports and processes"));
    }

    #[test]
    fn a_pane_that_changed_while_it_was_checked_says_so() {
        let (mut app, _rx, _dirs, pane) = off_screen();
        let generation = app.projects.pane_by(pane).expect("the agent").generation();

        app.sleep_checked(checked(pane, generation.wrapping_add(1), true), Instant::now());

        assert!(!asleep(&app, pane));
        assert_eq!(toast(&app), Some("claude: changed while it was checked"));
    }

    #[test]
    fn an_agent_on_screen_stays_awake_and_says_why() {
        let (mut app, rx, _dirs) = app_with(1);
        let pane = resumable(&mut app, 0, 0);

        assert_eq!(refused(&mut app, &rx, pane), "claude: is on screen: go to another tab first");
        assert!(running(&app, pane));
    }

    #[test]
    fn a_working_agent_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        let term = app.projects.pane_by_mut(pane).expect("the agent");
        term.agent.update(Some(Activity::Working), true, Instant::now());

        assert_eq!(refused(&mut app, &rx, pane), "claude: is working");
    }

    #[test]
    fn an_agent_with_no_conversation_to_resume_stays_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        app.projects.pane_by_mut(pane).expect("the agent").resume = None;

        assert_eq!(refused(&mut app, &rx, pane), "claude: its conversation cannot be resumed");
    }

    #[test]
    fn a_shell_never_sleeps() {
        let (mut app, rx, _dirs) = app_with(1);
        tabs(&mut app, 0, 1);
        let pane = app.projects[0].workspaces[0].tabs[0].panes[0].id;
        app.projects[0].workspaces[0].active = 1;

        refused(&mut app, &rx, pane);

        assert!(running(&app, pane));
    }
}

mod waking {
    use super::*;

    #[test]
    fn waking_starts_a_shell_in_the_same_pane() {
        let (mut app, rx, _dirs, pane) = off_screen();
        put_to_sleep(&mut app, &rx, pane);

        app.wake_pane(pane, Instant::now()).expect("it wakes");

        assert!(!asleep(&app, pane));
        assert!(running(&app, pane));
        assert!(app.agents.sleeps.waking(pane));
    }

    #[test]
    fn an_awake_agent_cannot_be_woken() {
        let (mut app, _rx, _dirs, pane) = off_screen();

        assert_eq!(app.wake_pane(pane, Instant::now()), Err("is not asleep".into()));
    }

    #[test]
    fn an_agent_that_does_not_come_back_says_so() {
        let (mut app, rx, _dirs, pane) = off_screen();
        put_to_sleep(&mut app, &rx, pane);
        app.wake_pane(pane, Instant::now()).expect("it wakes");
        app.agents.launches = launches::Launches::default();

        app.sleep_round(Instant::now() + Duration::from_secs(600));

        assert!(app.agents.sleeps.not_resumed().contains(&pane));
        assert!(!app.agents.sleeps.waking(pane));
        assert!(toast(&app).is_some_and(|text| text.contains("did not resume")), "{:?}", toast(&app));
    }
}

mod menus {
    use super::*;

    #[test]
    fn the_row_menu_offers_sleep_to_an_awake_agent_and_wake_to_a_sleeping_one() {
        let (mut app, rx, _dirs, pane) = off_screen();

        right_click_first_agent(&mut app);
        let awake = menu_labels(&app);
        app.overlay = None;
        put_to_sleep(&mut app, &rx, pane);
        right_click_first_agent(&mut app);
        let sleeping = menu_labels(&app);

        assert!(awake.contains(&"sleep".to_string()), "{awake:?}");
        assert!(sleeping.contains(&"wake".to_string()), "{sleeping:?}");
    }

    #[test]
    fn wake_in_the_row_menu_wakes_the_agent() {
        let (mut app, rx, _dirs, pane) = off_screen();
        put_to_sleep(&mut app, &rx, pane);

        right_click_first_agent(&mut app);
        pick(&mut app, "wake");

        assert!(running(&app, pane));
    }
}

mod on_its_own {
    use super::*;

    fn steps(app: &mut App, from: Instant, every: Duration, count: u32) {
        for i in 0..=count {
            app.sleep_round(from + every * i);
        }
    }

    #[test]
    fn an_idle_agent_off_screen_sleeps_after_the_set_time() {
        let (mut app, rx, _dirs, pane) = off_screen();
        app.config.sleep_idle_minutes = 1;

        steps(&mut app, Instant::now(), Duration::from_secs(10), 7);

        pump_until(&mut app, &rx, "the agent sleeps on its own", |app| asleep(app, pane));
        assert_eq!(toast(&app), None);
    }

    #[test]
    fn no_agent_sleeps_while_the_setting_is_off() {
        let (mut app, rx, _dirs, pane) = off_screen();

        steps(&mut app, Instant::now(), Duration::from_secs(10), 12);
        drain(&mut app, &rx);

        assert!(!asleep(&app, pane));
    }

    #[test]
    fn a_long_gap_such_as_a_suspension_counts_for_nothing() {
        let (mut app, _rx, _dirs, pane) = off_screen();
        app.config.sleep_idle_minutes = 1;

        steps(&mut app, Instant::now(), Duration::from_secs(300), 3);

        assert!(!app.projects.pane_by(pane).expect("the pane").rested.past(Duration::from_secs(1)));
    }

    #[test]
    fn an_agent_on_screen_does_not_count_its_rest() {
        let (mut app, _rx, _dirs) = app_with(1);
        let pane = resumable(&mut app, 0, 0);
        app.config.sleep_idle_minutes = 1;

        steps(&mut app, Instant::now(), Duration::from_secs(10), 12);

        assert!(!app.projects.pane_by(pane).expect("the pane").rested.past(Duration::from_secs(1)));
    }
}

mod idle_count {
    use super::*;

    fn rested(app: &App, pane: u64) -> bool {
        app.projects.pane_by(pane).expect("the pane").rested.past(Duration::from_secs(30))
    }

    #[test]
    fn typing_in_the_pane_starts_the_count_again() {
        let (mut app, _rx, _dirs, pane) = off_screen();
        let start = Instant::now();
        for i in 0..=4 {
            app.sleep_round(start + Duration::from_secs(10) * i);
        }
        assert!(rested(&app, pane));

        app.projects.pane_by_mut(pane).expect("the pane").input_at = Some(start + Duration::from_secs(45));
        app.sleep_round(start + Duration::from_secs(50));

        assert!(!rested(&app, pane));
    }

    #[test]
    fn a_new_turn_starts_the_count_again() {
        let (mut app, _rx, _dirs, pane) = off_screen();
        let start = Instant::now();
        for i in 0..=4 {
            app.sleep_round(start + Duration::from_secs(10) * i);
        }
        let term = app.projects.pane_by_mut(pane).expect("the pane");
        term.agent.update(Some(Activity::Working), true, Instant::now());
        app.sleep_round(start + Duration::from_secs(50));

        assert!(!rested(&app, pane));
    }

    #[test]
    fn the_orchestrator_of_a_live_run_never_sleeps_on_its_own_but_does_by_hand() {
        let (mut app, rx, _dirs, pane) = off_screen();
        lead(&mut app, pane);
        app.config.sleep_idle_minutes = 1;
        let start = Instant::now();
        for i in 0..=12 {
            app.sleep_round(start + Duration::from_secs(10) * i);
        }
        drain(&mut app, &rx);
        assert!(!asleep(&app, pane));

        put_to_sleep(&mut app, &rx, pane);
    }
}

fn lead(app: &mut App, pane: u64) {
    let flow = crate::flows::builtin::flows(&Known::ALL, Some(Known::Claude)).remove(0);
    let mut run = crate::flows::run::Run::new(app.projects[0].workspaces[0].id, flow, "task".into());
    run.members = vec![crate::flows::run::Member { role: crate::flows::ORCHESTRATOR.into(), pane }];
    app.runs.push(run);
}

mod restoring {
    use super::*;

    fn restored(app: &App, resume: bool) -> (App, Receiver<AppEvent>) {
        let state = app.state();
        let (mut back, rx) = empty_app();
        back.config.agent_commands.insert("claude".into(), "/nonexistent/claude".into());
        back.config.resume_agents = resume;
        assert!(back.restore(&state, AREA), "every tab comes back");
        (back, rx)
    }

    fn first(app: &App) -> u64 {
        app.projects[0].workspaces[0].tabs[0].panes[0].id
    }

    #[rstest::rstest]
    #[case::resuming_on(true)]
    #[case::resuming_off(false)]
    fn a_sleeping_agent_comes_back_asleep_without_a_shell_and_wakes(#[case] resume: bool) {
        let (mut app, rx, _dirs, pane) = off_screen();
        put_to_sleep(&mut app, &rx, pane);

        let (mut back, _rx) = restored(&app, resume);

        let pane = first(&back);
        assert!(asleep(&back, pane));
        assert!(!running(&back, pane));
        assert_eq!(
            back.projects.pane_by(pane).and_then(|t| t.resume.as_ref()).map(|a| a.conversation.as_str()),
            Some("s1")
        );
        back.wake_pane(pane, Instant::now()).expect("it wakes");
        assert!(running(&back, pane));
    }

    #[test]
    fn an_agent_whose_account_is_gone_comes_back_awake() {
        let (mut app, rx, _dirs, pane) = off_screen();
        put_to_sleep(&mut app, &rx, pane);
        let mut state = app.state();
        let saved = &mut state.projects[0].workspaces[0].tabs[0].panes[0];
        saved.agent.as_mut().expect("its conversation").account = Some("work".into());

        let (mut back, _rx) = empty_app();
        back.config.agent_commands.insert("claude".into(), "/nonexistent/claude".into());
        assert!(back.restore(&state, AREA));

        let pane = first(&back);
        assert!(!asleep(&back, pane));
        assert!(running(&back, pane));
    }
}

mod flows {
    use super::*;

    #[test]
    fn a_sleeping_role_is_not_an_exited_one() {
        let (mut app, rx, _dirs, pane) = off_screen();
        lead(&mut app, pane);
        let coder = resumable(&mut app, 0, 1);
        let run = app.runs.all()[0].id;
        app.runs.run_mut(run).expect("the run").members[0].pane = coder;
        let role = app.runs.all()[0].flow.roles[0].name.clone();
        let member = crate::flows::run::Member { role: role.clone(), pane };
        app.runs.run_mut(run).expect("the run").members.push(member);
        put_to_sleep(&mut app, &rx, pane);

        for i in 0..5 {
            app.refresh(Instant::now() + Duration::from_secs(i));
        }

        let run = &app.runs.all()[0];
        assert!(!run.exited.contains(&pane), "{:?}", run.exited);
        assert!(toast(&app).is_none_or(|text| !text.contains(&role)), "{:?}", toast(&app));
        assert!(asleep(&app, pane));
    }
}
