use rstest::rstest;

use super::*;

fn resting() -> Facts {
    Facts { status: Some(Status::Idle), resumes: true, ..Facts::default() }
}

mod decide {
    use super::*;

    #[test]
    fn a_resting_agent_may_sleep() {
        assert_eq!(decide(&resting(), Asked::Hand), Ok(()));
        assert_eq!(decide(&resting(), Asked::Idle), Ok(()));
    }

    #[rstest]
    #[case::idle(Status::Idle)]
    #[case::done(Status::Done)]
    #[case::pending(Status::Pending)]
    #[case::failed(Status::Failed)]
    fn an_agent_whose_turn_is_over_may_sleep(#[case] status: Status) {
        assert_eq!(decide(&Facts { status: Some(status), ..resting() }, Asked::Idle), Ok(()));
    }

    #[rstest]
    #[case::asleep(Facts { asleep: true, ..resting() }, Stop::Asleep)]
    #[case::no_agent(Facts { status: None, ..resting() }, Stop::NoAgent)]
    #[case::unread(Facts { status: None, unread: true, ..resting() }, Stop::Unread)]
    #[case::starting(Facts { status: None, starting: true, ..resting() }, Stop::Starting)]
    #[case::starting_with_a_status(Facts { starting: true, ..resting() }, Stop::Starting)]
    #[case::working(Facts { status: Some(Status::Working), ..resting() }, Stop::Working)]
    #[case::compacting(Facts { status: Some(Status::Working), compacting: true, ..resting() }, Stop::Compacting)]
    #[case::waiting(Facts { status: Some(Status::Waiting), ..resting() }, Stop::Waiting)]
    #[case::dialog(Facts { dialog: true, ..resting() }, Stop::Dialog)]
    #[case::on_screen(Facts { on_screen: true, ..resting() }, Stop::OnScreen)]
    #[case::background_shell(
        Facts { status: Some(Status::Working), background_shell: true, ..resting() },
        Stop::BackgroundShell
    )]
    #[case::subagents(Facts { status: Some(Status::Working), subagents: true, ..resting() }, Stop::Subagents)]
    #[case::listening_in_the_pane(
        Facts { listening: Some(Listening::Pane(3000)), ..resting() },
        Stop::Listening(Listening::Pane(3000))
    )]
    #[case::listening_in_the_worktree(
        Facts { listening: Some(Listening::Worktree(5173)), ..resting() },
        Stop::Listening(Listening::Worktree(5173))
    )]
    #[case::something_beside_the_agent(
        Facts { others: Some(Others::Beside), ..resting() },
        Stop::Others(Others::Beside)
    )]
    #[case::a_late_program(Facts { others: Some(Others::Late), ..resting() }, Stop::Others(Others::Late))]
    #[case::unread_processes(Facts { others: Some(Others::Unread), ..resting() }, Stop::Others(Others::Unread))]
    #[case::scheduled(Facts { scheduled: true, ..resting() }, Stop::Scheduled)]
    #[case::draft(Facts { draft: true, ..resting() }, Stop::Draft)]
    #[case::sending(Facts { sending: true, ..resting() }, Stop::Sending)]
    #[case::cannot_resume(Facts { resumes: false, ..resting() }, Stop::CannotResume)]
    fn each_point_of_the_list_stops_a_sleep(#[case] facts: Facts, #[case] stop: Stop) {
        assert_eq!(decide(&facts, Asked::Hand), Err(stop));
        assert_eq!(decide(&facts, Asked::Idle), Err(stop));
    }

    #[test]
    fn the_orchestrator_is_stopped_only_when_idle_asks() {
        let facts = Facts { orchestrator: true, ..resting() };
        assert_eq!(decide(&facts, Asked::Hand), Ok(()));
        assert_eq!(decide(&facts, Asked::Idle), Err(Stop::Orchestrator));
    }

    #[test]
    fn the_first_point_in_the_list_is_the_one_named() {
        let facts = Facts { on_screen: true, draft: true, ..resting() };
        assert_eq!(decide(&facts, Asked::Hand), Err(Stop::OnScreen));
    }
}

mod rest {
    use super::*;

    const AFTER: Duration = Duration::from_secs(60);

    #[test]
    fn it_counts_while_the_agent_rests() {
        let mut rest = Rest::default();
        for _ in 0..6 {
            rest.tick(true, Duration::from_secs(10));
        }
        assert!(rest.past(AFTER));
    }

    #[test]
    fn it_starts_again_when_the_agent_stops_resting() {
        let mut rest = Rest::default();
        for _ in 0..5 {
            rest.tick(true, Duration::from_secs(10));
        }
        rest.tick(false, Duration::from_secs(10));
        rest.tick(true, Duration::from_secs(10));
        assert!(!rest.past(Duration::from_secs(11)));
        assert!(rest.past(Duration::from_secs(10)));
    }

    #[test]
    fn a_tick_longer_than_the_gap_adds_nothing() {
        let mut rest = Rest::default();
        rest.tick(true, Duration::from_secs(600));
        assert!(!rest.past(Duration::from_secs(1)));
        rest.tick(true, GAP);
        assert!(rest.past(GAP));
    }

    #[test]
    fn it_is_past_at_the_time_and_not_under_it() {
        let mut rest = Rest::default();
        rest.tick(true, Duration::from_secs(10));
        assert!(rest.past(Duration::from_secs(10)));
        assert!(!rest.past(Duration::from_secs(11)));
    }
}

mod why {
    use super::*;

    #[rstest]
    #[case::asleep(Stop::Asleep, "is already asleep")]
    #[case::no_agent(Stop::NoAgent, "runs no agent")]
    #[case::unread(Stop::Unread, "cornercase cannot read its status")]
    #[case::starting(Stop::Starting, "its agent is being started or resumed")]
    #[case::working(Stop::Working, "is working")]
    #[case::compacting(Stop::Compacting, "is compacting its conversation")]
    #[case::waiting(Stop::Waiting, "waits for an answer")]
    #[case::dialog(Stop::Dialog, "shows a dialog")]
    #[case::on_screen(Stop::OnScreen, "is on screen: go to another tab first")]
    #[case::background_shell(Stop::BackgroundShell, "has a command running in the background")]
    #[case::subagents(Stop::Subagents, "has subagents at work")]
    #[case::pane_port(Stop::Listening(Listening::Pane(3000)), "a program it started listens on port 3000")]
    #[case::worktree_port(Stop::Listening(Listening::Worktree(80)), "a program in its worktree listens on port 80")]
    #[case::beside(Stop::Others(Others::Beside), "its shell runs something besides the agent")]
    #[case::late(Stop::Others(Others::Late), "runs a program it started after it began")]
    #[case::processes_unread(Stop::Others(Others::Unread), "cornercase cannot read its processes")]
    #[case::unchecked(Stop::Unchecked, "cornercase could not check its ports and processes")]
    #[case::gone(Stop::Gone, "is gone")]
    #[case::changed(Stop::Changed, "changed while it was checked")]
    #[case::scheduled(Stop::Scheduled, "has a scheduled task that would not run")]
    #[case::draft(Stop::Draft, "holds a draft")]
    #[case::sending(Stop::Sending, "a message is on its way to it")]
    #[case::cannot_resume(Stop::CannotResume, "its conversation cannot be resumed")]
    #[case::orchestrator(Stop::Orchestrator, "is the orchestrator of a run that has not ended")]
    fn every_point_has_its_words(#[case] stop: Stop, #[case] words: &str) {
        assert_eq!(stop.why("claude"), words);
    }

    #[test]
    fn opencode_says_it_cannot_resume() {
        assert_eq!(Stop::CannotResume.why("opencode"), "opencode cannot resume a conversation");
    }
}

#[rstest]
#[case::claude("claude", true)]
#[case::copilot("copilot", true)]
#[case::codex("codex", false)]
#[case::opencode("opencode", false)]
#[case::gemini("gemini", false)]
fn only_agents_that_report_their_background_work_skip_the_late_check(#[case] agent: &str, #[case] sees: bool) {
    assert_eq!(sees_background(agent), sees);
}
