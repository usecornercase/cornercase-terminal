use rstest::rstest;

use super::*;
use crate::agents::AgentState;
use crate::agents::launch::Launch;
use crate::app::flow_runs::Wake;
use crate::app::tests::control_requests::refused;
use crate::control::{Command, Request, SendText};
use crate::flows::run::{MERGED_GIVE_UP, MERGED_GRACE, Sent};
use crate::project::split::Dir;

pub(super) fn opted(end: End) -> Repo {
    let mut repo = with_run(end);
    repo.app.runs.first_mut().close_when_merged = true;
    repo
}

pub(super) fn pull(repo: &mut Repo, state: &str) {
    answer(repo, &VIEW.replace("\"OPEN\"", state), 1);
}

pub(super) fn workspace_id(app: &App) -> u64 {
    app.runs.all()[0].workspace
}

fn closes_at(repo: &mut Repo, t0: Instant) -> bool {
    repo.app.close_merged_runs(t0);
    repo.app.close_merged_runs(t0 + MERGED_GRACE);
    repo.app.runs.all().is_empty()
}

#[test]
fn a_merged_run_with_nothing_at_work_closes_its_agents_after_three_minutes() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let (id, t0) = (workspace_id(&repo.app), Instant::now());
    let run = repo.app.runs.all()[0].id;
    let path = repo.app.projects[0].workspaces[1].path.clone();

    let plan = repo.app.agents_close_plan(id).expect("a plan");
    let orchestrator = repo.app.runs.all()[0].pane_of(ORCHESTRATOR).expect("the orchestrator");
    repo.app.clients.events.subscribe(1, Vec::new(), false, true);
    repo.app.clients.events.subscribe(2, vec![orchestrator], false, true);
    repo.app.clients.events.subscribe(3, Vec::new(), false, false);
    let _ = repo.app.take_events();

    repo.app.close_merged_runs(t0);
    assert_eq!(repo.app.runs.all().len(), 1);
    repo.app.close_merged_runs(t0 + MERGED_GRACE);

    let said = repo.app.messages.toast.as_ref().expect("a toast").message.clone();
    let events = repo.app.take_events();
    let ids = crate::control::Ids { project: Some(repo.app.projects[0].id), workspace: Some(id), ..Default::default() };
    let label = repo.app.projects[0].workspaces[1].label();
    let words = format!("pull request merged in {label}: {} agents closed", plan.agents.len());
    assert_eq!(said, format!("{words} · ▶ on the workspace reopens them"));
    let told = vec![("flow-merged".to_string(), words, plan.agents.clone(), ids)];
    assert_eq!((messages(&events, 1), messages(&events, 2)), (told.clone(), told));
    let silent = messages(&events, 3);
    assert!(silent.is_empty(), "{silent:?}");
    assert!(repo.app.runs.all().is_empty() && repo.app.agents.closed.has_run(id));
    let runs = repo.app.flow_runs_state().runs;
    assert_eq!((runs.len(), runs[0].run, runs[0].state.as_deref()), (1, run, Some("closed")));
    assert!(!runs[0].close_when_merged);
    let toast = repo.app.messages.toast.as_ref().expect("a toast");
    assert_eq!(toast.view().button, Some(ui::ToastButton::Reopen));
    pump_until(&mut repo.app, &repo.rx, "the tabs go", |a| a.projects[0].workspaces[1].tabs.is_empty());
    assert!(path.is_dir());
}

#[test]
fn closing_a_run_by_hand_tells_programs_nothing() {
    let mut repo = opted(End::PullRequest);
    repo.app.clients.events.subscribe(1, Vec::new(), false, true);
    let plan = repo.app.agents_close_plan(workspace_id(&repo.app)).expect("a plan");
    let _ = repo.app.take_events();

    repo.app.close_agents_with_toast(&plan);

    let told = messages(&repo.app.take_events(), 1);
    assert!(told.is_empty(), "{told:?}");
    assert!(repo.app.messages.toast.is_some());
}

#[test]
fn without_the_opt_in_a_merged_run_stays_open() {
    let mut repo = with_run(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");

    assert!(!closes_at(&mut repo, Instant::now()));
}

#[rstest]
#[case::open("\"OPEN\"")]
#[case::closed("\"CLOSED\"")]
fn a_pull_request_that_is_open_or_closed_never_closes_it(#[case] state: &str) {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, state);

    assert!(!closes_at(&mut repo, Instant::now()));
}

#[test]
fn an_agent_at_work_during_the_three_minutes_starts_them_over() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let t0 = Instant::now();
    let later = |seconds: u64| t0 + Duration::from_secs(seconds);

    repo.app.close_merged_runs(t0);
    orchestrator(&mut repo.app).agent.update(Some(Activity::Working), true, later(100));
    repo.app.close_merged_runs(later(100));
    repo.app.close_merged_runs(later(180));
    assert_eq!(repo.app.runs.all().len(), 1);

    orchestrator(&mut repo.app).agent.update(Some(Activity::Idle), true, later(200));
    repo.app.close_merged_runs(later(200));
    repo.app.close_merged_runs(later(379));
    assert_eq!(repo.app.runs.all().len(), 1);
    repo.app.close_merged_runs(later(380));
    assert!(repo.app.runs.all().is_empty());
}

#[test]
fn a_shell_in_one_of_the_teams_tabs_keeps_them_open() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let member = repo.app.runs.all()[0].members[1].pane;
    repo.app.split_pane(member, Dir::Right, AREA, false).expect("a split");

    assert!(!closes_at(&mut repo, Instant::now()));
}

#[test]
fn a_launch_in_flight_keeps_them_open() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let member = repo.app.runs.all()[0].members[1].pane;
    let now = Instant::now();
    repo.app.agents.launches.add(Launch::resume(member, "sh".into(), true, now, now + Duration::from_secs(600)));

    assert!(!closes_at(&mut repo, now));
}

#[test]
fn a_flow_that_leaves_the_commits_never_closes() {
    let mut repo = opted(End::Commits);
    pull(&mut repo, "\"MERGED\"");

    assert!(!closes_at(&mut repo, Instant::now()));
}

#[test]
fn a_manual_close_keeps_the_opt_in_and_drops_the_countdown() {
    let mut repo = opted(End::PullRequest);
    repo.app.runs.first_mut().free_builds = true;
    merged_after_open(&mut repo);
    let id = workspace_id(&repo.app);
    repo.app.close_merged_runs(Instant::now());
    assert!(repo.app.runs.all()[0].merged_since.is_some() && repo.app.runs.all()[0].merged_seen.is_some());

    let plan = repo.app.agents_close_plan(id).expect("a plan");
    repo.app.close_agents(&plan);

    let kept = &repo.app.agents.closed.of(id).and_then(|kept| kept.run.as_ref()).expect("a kept run").run;
    assert_eq!(
        (kept.close_when_merged, kept.free_builds, kept.merged_since, kept.merged_seen),
        (true, true, None, None)
    );
}

#[test]
fn status_and_the_feed_say_the_run_closes_when_merged() {
    let mut repo = with_run(End::PullRequest);
    let before = repo.app.refreshed();
    repo.app.runs.first_mut().close_when_merged = true;

    assert_ne!(repo.app.refreshed(), before);
    assert!(repo.app.flow_runs_state().runs[0].close_when_merged);
    let report = repo.app.report(None);
    let run = report.projects[0].workspaces[1].run.as_ref().expect("a run");
    assert!(run.close_when_merged);
}

#[test]
fn typing_in_an_agent_during_the_countdown_starts_it_over() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let (t0, member) = (Instant::now(), repo.app.runs.all()[0].members[1].pane);
    let later = |seconds: u64| t0 + Duration::from_secs(seconds);

    repo.app.close_merged_runs(t0);
    let term = repo.app.projects.pane_by_mut(member).expect("the pane");
    let pid = term.foreground_pid();
    term.typing.text("one more thing", pid, later(170));
    repo.app.close_merged_runs(later(170));
    repo.app.close_merged_runs(later(180));
    repo.app.close_merged_runs(later(229));
    repo.app.close_merged_runs(later(230));
    repo.app.close_merged_runs(later(409));
    assert_eq!(repo.app.runs.all().len(), 1);
    repo.app.close_merged_runs(later(410));
    assert!(repo.app.runs.all().is_empty());
}

fn owes_a_wake(repo: &mut Repo, at: Instant) {
    let member = repo.app.runs.all()[0].members[1].pane;
    repo.app.runs.first_mut().sent.push(Sent { pane: member, at, finished: true, failed: false, back: false });
}

#[test]
fn a_wake_of_the_orchestrator_that_is_due_keeps_them_open() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let t0 = Instant::now();
    owes_a_wake(&mut repo, t0);

    assert!(!closes_at(&mut repo, t0));
}

#[test]
fn an_agent_of_another_kind_opened_in_the_workspace_that_cannot_resume_keeps_them_open() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let id = workspace_id(&repo.app);
    let at = workspace_at(&repo.app, 0, 1);
    let tab = repo.app.push_tab(at, AREA, None).expect("a tab").index();
    let pane = repo.app.projects[0].workspaces[1].tabs[tab].panes[0].id;
    let term = repo.app.projects.pane_by_mut(pane).expect("the pane");
    term.agent.follow(Some("opencode"));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
    assert!(repo.app.agents_close_plan(id).expect("a plan").fresh.contains(&pane));

    assert!(!closes_at(&mut repo, Instant::now()));
}

#[test]
fn reopening_after_the_merge_keeps_the_team_open() {
    let mut repo = opted(End::PullRequest);
    repo.app.runs.first_mut().free_builds = true;
    let id = workspace_id(&repo.app);
    let plan = repo.app.agents_close_plan(id).expect("a plan");
    repo.app.close_agents(&plan);
    pump_until(&mut repo.app, &repo.rx, "the tabs go", |a| a.projects[0].workspaces[1].tabs.is_empty());
    pull(&mut repo, "\"MERGED\"");
    for kind in agents::kinds(&repo.app.config) {
        repo.app.config.agent_commands.insert(kind, "/bin/sh".into());
    }

    repo.app.reopen_agents(id, AREA).expect("reopened");

    assert!(!repo.app.runs.all()[0].close_when_merged);
    assert!(!repo.app.runs.all()[0].free_builds);
}

fn merged_after_open(repo: &mut Repo) {
    pull(repo, "\"OPEN\"");
    repo.app.close_merged_runs(Instant::now());
    pull(repo, "\"MERGED\"");
}

fn working_at(repo: &mut Repo, at: Instant) {
    orchestrator(&mut repo.app).agent.update(Some(Activity::Working), true, at);
}

fn stays_open_until_the_bound(repo: &mut Repo, t0: Instant) {
    repo.app.close_merged_runs(t0);
    repo.app.close_merged_runs(t0 + MERGED_GIVE_UP.saturating_sub(Duration::from_secs(1)));
    assert_eq!(repo.app.runs.all().len(), 1);
    repo.app.close_merged_runs(t0 + MERGED_GIVE_UP);
}

#[test]
fn an_agent_still_working_ten_minutes_after_the_merge_is_closed_anyway() {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let (id, t0) = (workspace_id(&repo.app), Instant::now());
    working_at(&mut repo, t0);
    let plan = repo.app.agents_close_plan(id).expect("a plan");
    assert_eq!(plan.cut.len(), 1);
    repo.app.clients.events.subscribe(1, Vec::new(), false, true);
    let _ = repo.app.take_events();

    stays_open_until_the_bound(&mut repo, t0);

    assert!(repo.app.runs.all().is_empty() && repo.app.agents.closed.has_run(id));
    let label = repo.app.projects[0].workspaces[1].label();
    let words = format!("pull request merged in {label}: {} agents closed, 1 turn cut", plan.agents.len());
    let said = repo.app.messages.toast.as_ref().expect("a toast").message.clone();
    assert_eq!(said, format!("{words} · ▶ on the workspace reopens them"));
    let told = messages(&repo.app.take_events(), 1);
    assert_eq!(told.iter().map(|heard| heard.1.as_str()).collect::<Vec<_>>(), vec![words.as_str()]);
    let kept = repo.app.agents.closed.of(id).expect("kept agents");
    let cut: Vec<bool> =
        kept.tabs.iter().flat_map(|tab| &tab.panes).filter_map(|pane| pane.closed.as_ref()).map(|c| c.cut).collect();
    assert_eq!(cut.iter().filter(|cut| **cut).count(), 1, "{cut:?}");
    pump_until(&mut repo.app, &repo.rx, "the tabs go", |a| a.projects[0].workspaces[1].tabs.is_empty());
}

#[test]
fn past_the_bound_a_wake_owed_to_the_busy_orchestrator_does_not_hold_them() {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let t0 = Instant::now();
    working_at(&mut repo, t0);
    owes_a_wake(&mut repo, t0);

    stays_open_until_the_bound(&mut repo, t0);

    assert!(repo.app.runs.all().is_empty());
}

#[test]
fn a_wake_being_sent_holds_the_quiet_minutes_but_not_the_bound() {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let (run, workspace) = (repo.app.runs.all()[0].id, workspace_id(&repo.app));
    repo.app.runs.start_wake(Wake { client: 1, run, workspace, roles: Vec::new() });
    let t0 = Instant::now();
    assert!(!closes_at(&mut repo, t0));

    working_at(&mut repo, t0);
    stays_open_until_the_bound(&mut repo, t0);

    assert!(repo.app.runs.all().is_empty());
}

#[derive(Debug, Clone, Copy)]
enum Keeps {
    Shell,
    Launch,
    Outsider,
    Asking,
    Prompted,
}

fn keep_them(repo: &mut Repo, keeps: Keeps, t0: Instant) {
    let member = repo.app.runs.all()[0].members[1].pane;
    let just_before = t0 + MERGED_GIVE_UP.saturating_sub(Duration::from_secs(1));
    match keeps {
        Keeps::Shell => {
            repo.app.split_pane(member, Dir::Right, AREA, false).expect("a split");
        }
        Keeps::Launch => {
            let until = t0 + MERGED_GIVE_UP + Duration::from_secs(600);
            repo.app.agents.launches.add(Launch::resume(member, "sh".into(), true, t0, until));
        }
        Keeps::Outsider => {
            let pane = outsider(repo, Activity::Working, t0);
            let plan = repo.app.agents_close_plan(workspace_id(&repo.app)).expect("a plan");
            assert!(plan.cut.contains(&pane) && !plan.fresh.contains(&pane), "{plan:?}");
        }
        Keeps::Asking => {
            let pane = outsider(repo, Activity::Waiting, t0);
            let plan = repo.app.agents_close_plan(workspace_id(&repo.app)).expect("a plan");
            assert!(plan.cut.contains(&pane), "{plan:?}");
        }
        Keeps::Prompted => {
            let pane = outsider(repo, Activity::Idle, t0);
            repo.app.projects.pane_by_mut(pane).expect("the pane").submitted = Some(just_before);
            let plan = repo.app.agents_close_plan(workspace_id(&repo.app)).expect("a plan");
            assert!(!plan.cut.contains(&pane) && !plan.fresh.contains(&pane), "{plan:?}");
        }
    }
}

fn outsider(repo: &mut Repo, activity: Activity, at: Instant) -> u64 {
    let place = workspace_at(&repo.app, 0, 1);
    let tab = repo.app.push_tab(place, AREA, None).expect("a tab").index();
    let pane = repo.app.projects[0].workspaces[1].tabs[tab].panes[0].id;
    let term = repo.app.projects.pane_by_mut(pane).expect("the pane");
    term.resume = Some(AgentState { kind: "claude".into(), conversation: "c-1".into(), mode: None, account: None });
    term.agent.follow(Some("claude"));
    term.agent.update(Some(activity), true, at);
    pane
}

#[rstest]
#[case::shell(Keeps::Shell)]
#[case::launch(Keeps::Launch)]
#[case::an_agent_of_your_own_at_work(Keeps::Outsider)]
#[case::an_agent_of_your_own_asking(Keeps::Asking)]
#[case::an_agent_of_your_own_just_prompted(Keeps::Prompted)]
fn past_the_bound_these_still_keep_them_open(#[case] keeps: Keeps) {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let t0 = Instant::now();
    working_at(&mut repo, t0);
    keep_them(&mut repo, keeps, t0);

    stays_open_until_the_bound(&mut repo, t0);

    assert_eq!(repo.app.runs.all().len(), 1);
}

fn hold_a_send(repo: &mut Repo, pane: u64, at: Instant) {
    let term = repo.app.projects.pane_by_mut(pane).expect("the pane");
    let pid = term.foreground_pid();
    term.agent.follow(Some("claude"));
    term.agent.update(Some(Activity::Idle), true, at);
    term.typing.text("mine", pid, at);
    let send = Command::Send(SendText { pane: Some(pane), text: Some("theirs".into()), ..SendText::default() });
    let request = Request {
        caller: None,
        server: None,
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: send,
    };
    repo.app.request(9, &serde_json::to_string(&request).expect("json"), Some(AREA), at);
    let answered = repo.app.take_answers();
    assert_eq!(repo.app.held_sends(pane), 1, "{answered:?}");
}

#[test]
fn past_the_bound_a_held_send_does_not_hold_them() {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let (t0, member) = (Instant::now(), repo.app.runs.all()[0].members[1].pane);
    working_at(&mut repo, t0);
    hold_a_send(&mut repo, member, t0);

    stays_open_until_the_bound(&mut repo, t0);

    assert!(repo.app.runs.all().is_empty());
}

#[test]
fn past_the_bound_keys_typed_in_a_member_start_the_ten_minutes_over() {
    let mut repo = opted(End::PullRequest);
    merged_after_open(&mut repo);
    let (t0, member) = (Instant::now(), repo.app.runs.all()[0].members[1].pane);
    let (typed, over) = (t0 + MERGED_GIVE_UP + Duration::from_secs(30), Duration::from_secs(3));
    working_at(&mut repo, t0);
    repo.app.close_merged_runs(t0);

    let term = repo.app.projects.pane_by_mut(member).expect("the pane");
    let pid = term.foreground_pid();
    term.typing.paste("one more thing\n", pid, typed);
    repo.app.close_merged_runs(typed + over);
    repo.app.close_merged_runs(typed + MERGED_GIVE_UP.saturating_sub(Duration::from_secs(1)));
    assert_eq!(repo.app.runs.all().len(), 1);
    repo.app.close_merged_runs(typed + MERGED_GIVE_UP);

    assert!(repo.app.runs.all().is_empty());
}

#[test]
fn a_pull_request_merged_before_the_run_looked_is_closed_by_the_quiet_minutes_only() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"MERGED\"");
    let t0 = Instant::now();
    working_at(&mut repo, t0);

    stays_open_until_the_bound(&mut repo, t0);
    assert_eq!(repo.app.runs.all().len(), 1);

    orchestrator(&mut repo.app).agent.update(Some(Activity::Idle), true, t0 + MERGED_GIVE_UP);
    repo.app.close_merged_runs(t0 + MERGED_GIVE_UP);
    repo.app.close_merged_runs(t0 + MERGED_GIVE_UP + MERGED_GRACE);
    assert!(repo.app.runs.all().is_empty());
}

#[test]
fn the_feed_says_once_the_runs_pull_request_merged() {
    let mut repo = opted(End::PullRequest);
    pull(&mut repo, "\"OPEN\"");
    assert!(!repo.app.flow_runs_state().runs[0].merged);

    pull(&mut repo, "\"MERGED\"");
    assert!(repo.app.flow_runs_state().runs[0].merged);

    let plan = repo.app.agents_close_plan(workspace_id(&repo.app)).expect("a plan");
    repo.app.close_agents(&plan);
    let runs = repo.app.flow_runs_state().runs;
    assert_eq!((runs[0].merged, runs[0].state.as_deref()), (true, Some("closed")));
}

#[test]
fn agents_close_without_force_on_a_merged_run_says_its_pull_request_merged() {
    let mut repo = opted(End::PullRequest);
    let id = workspace_id(&repo.app);
    working_at(&mut repo, Instant::now());
    let args = serde_json::json!({"workspace": id});

    pull(&mut repo, "\"OPEN\"");
    let open = refused(&mut repo.app, "agents-close", &args);
    assert!(open.message.ends_with("; pass force to close them anyway") && !open.message.contains("merged"));

    pull(&mut repo, "\"MERGED\"");
    let merged = refused(&mut repo.app, "agents-close", &args);
    assert_eq!(merged.code, "conflict");
    let end = "; the run's pull request is merged, so pass force to close them anyway";
    assert!(merged.message.ends_with(end), "{}", merged.message);
}
