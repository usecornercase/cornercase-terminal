#![cfg(unix)]

use std::collections::HashSet;

use super::close_agent::{agent, running, tabs};
use super::*;
use crate::agents::AgentState;
use crate::agents::activity::{Activity, Status};
use crate::app::agent_sleep::Origin;
use crate::state::TabState;

pub(super) fn resumable(app: &mut App, w: usize, t: usize) -> u64 {
    let pane = agent(app, w, t);
    let state = AgentState { kind: "claude".into(), conversation: "s1".into(), mode: None, account: None };
    app.projects.pane_by_mut(pane).expect("the agent").resume = Some(state);
    pane
}

pub(super) fn off_screen() -> (App, Receiver<AppEvent>, Vec<TempDir>, u64) {
    let (mut app, rx, dirs) = app_with(1);
    tabs(&mut app, 0, 1);
    let pane = resumable(&mut app, 0, 0);
    app.projects[0].workspaces[0].active = 1;
    (app, rx, dirs, pane)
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

mod refusing {
    use super::*;

    fn refused(app: &mut App, rx: &Receiver<AppEvent>, pane: u64) -> String {
        app.ask_sleep(vec![pane], Origin::Window, Instant::now());
        drain(app, rx);
        assert!(!asleep(app, pane));
        toast(app).unwrap_or_default().to_string()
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
