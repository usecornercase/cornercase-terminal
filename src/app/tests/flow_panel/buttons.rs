use super::*;
use crate::agents::parent::Parent;
use crate::app::overlay::{END_RUN_SUBMIT, PAUSE_SUBMIT};
use crate::project::split::Dir;

fn press(app: &mut App, text: &str) {
    let at = spot(app, text);
    click_in(app, Position::new(at.x + 1, at.y), TALL);
}

fn shown(app: &App) -> ui::Update {
    match overlay_shown(app, TALL) {
        ui::Overlay::Update(update) => update,
        _ => panic!("the stop dialog is shown"),
    }
}

fn dialog_text(app: &App) -> String {
    let update = shown(app);
    let notes: String = update.notes.iter().map(ToString::to_string).collect();
    format!("{}\n{notes}", update.message)
}

fn choose(app: &mut App, label: &str) {
    let update = shown(app);
    let submit = ui::update_buttons(TALL, update.submit, ui::CANCEL_LABEL)[0];
    let extra = update
        .extra
        .map(|extra| ui::update_extra(TALL, update.submit, ui::CANCEL_LABEL, extra))
        .expect("an extra button");
    let rect = if label == update.submit {
        submit
    } else if Some(label) == update.extra {
        extra
    } else {
        panic!("no {label} button");
    };
    click_in(app, Position::new(rect.x + 1, rect.y), TALL);
}

fn run_ends(app: &mut App, rx: &Receiver<AppEvent>) {
    refreshing(app, rx, "the run ends", |app| app.runs.all().is_empty());
}

#[test]
fn the_orchestrator_button_goes_to_its_pane() {
    let (mut app, _rx, _dir) = team();
    app.show_flow();
    let reviewer = pane(&app, "reviewer");
    app.jump_to_pane(reviewer);
    press(&mut app, "orchestrator ");
    assert_eq!(app.term().map(|term| term.id), Some(pane(&app, ORCHESTRATOR)));
}

#[test]
fn stop_offers_pause_and_end_run_with_their_outcomes() {
    let (mut app, _rx, _dir) = team();
    give_agents(&mut app);
    app.show_flow();
    press(&mut app, " stop… ");
    let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("no confirmation") };
    assert_eq!(dialog.plan.pane, pane(&app, ORCHESTRATOR));
    assert!(dialog.plan.run.is_some() && dialog.pause.is_some());
    let update = shown(&app);
    assert_eq!(update.title, "Pause or end run");
    assert_eq!((update.submit, update.extra), (PAUSE_SUBMIT, Some(END_RUN_SUBMIT)));
    assert_eq!(
        update.message,
        "Pausing keeps the run: ▶ on the workspace resumes saved conversations; missing or non-resumable roles \
         start a new one. Ending the run closes its team for good: it cannot be reopened."
    );
    let drawn = screen(&mut app);
    assert!(
        drawn.contains("Pausing keeps the run")
            && drawn.contains("resumes saved")
            && drawn.contains("conversations; missing or non-resumable")
            && drawn.contains("Ending the run closes")
            && drawn.contains("cannot be reopened")
            && drawn.contains(" end run ")
            && drawn.contains(" pause "),
        "{drawn}"
    );
}

#[test]
fn pause_works_before_any_agent_reports_status_and_keeps_the_run() {
    let (mut app, _rx, _dir) = team();
    app.show_flow();
    let workspace = app.runs.all()[0].workspace;
    press(&mut app, " stop… ");
    send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    app.refresh(Instant::now());
    assert!(app.runs.all().is_empty() && app.agents.closed.has_run(workspace));
    assert!(!app.has_run());
}

#[test]
fn pause_confirmed_closes_every_member_and_the_panel_goes() {
    let (mut app, _rx, _dir) = team();
    give_agents(&mut app);
    app.show_flow();
    press(&mut app, " stop… ");
    choose(&mut app, PAUSE_SUBMIT);
    app.refresh(Instant::now());
    assert!(app.runs.all().is_empty());
    assert!(!app.has_run());
    assert!(toast(&app).is_some_and(|toast| toast.contains("5 agents closed")), "{:?}", toast(&app));
}

#[test]
fn end_run_closes_every_member_for_good() {
    let (mut app, rx, _dir) = team();
    give_agents(&mut app);
    app.show_flow();
    let workspace = app.runs.all()[0].workspace;
    press(&mut app, " stop… ");
    choose(&mut app, END_RUN_SUBMIT);
    run_ends(&mut app, &rx);
    assert!(!app.has_run());
    assert!(app.agents.closed.of(workspace).is_none());
}

#[test]
fn end_run_works_before_any_agent_reports_status() {
    let (mut app, rx, _dir) = team();
    app.show_flow();
    let workspace = app.runs.all()[0].workspace;
    press(&mut app, " stop… ");
    choose(&mut app, END_RUN_SUBMIT);
    run_ends(&mut app, &rx);
    assert!(app.agents.closed.of(workspace).is_none());
}

#[test]
fn stop_picks_the_first_member_whose_pane_is_still_there() {
    let (mut app, rx, _dir) = team();
    give_agents(&mut app);
    let orchestrator = pane(&app, ORCHESTRATOR);
    let at = app.projects.tab_of_pane(orchestrator).expect("its tab");
    app.close_tab(at);
    wait_until_within("the tab is gone", Duration::from_secs(10), || {
        drain(&mut app, &rx);
        app.refresh(Instant::now());
        app.projects.pane_by(orchestrator).is_none()
    });
    app.show_flow();
    press(&mut app, " stop… ");
    let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("no confirmation") };
    assert_eq!(dialog.plan.pane, pane(&app, "coder"));
}

#[test]
fn pause_names_another_agent_tab_it_would_close() {
    let (mut app, rx, _dir) = team();
    give_agents(&mut app);
    let extra = app.push_tab(workspace_at(&app, 0, 0), AREA, Some("other".into())).expect("another tab");
    let tab = &app.projects[0].workspaces[0].tabs[extra.index()];
    let (tab_id, id) = (tab.id, tab.panes[0].id);
    let term = app.projects.pane_by_mut(id).expect("the agent");
    term.agent.follow(Some("claude"));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
    app.show_flow();
    press(&mut app, " stop… ");
    let text = dialog_text(&app);
    assert!(text.contains("Also stops:") && text.contains("claude, in the tab other (pausing only)"), "{text}");
    choose(&mut app, PAUSE_SUBMIT);
    pump_until(&mut app, &rx, "the other tab goes", |a| {
        a.projects[0].workspaces[0].tabs.iter().all(|tab| tab.id != tab_id)
    });
}

#[test]
fn end_run_and_pause_disclose_their_collateral_panes() {
    let (mut app, _rx, _dir) = team();
    give_agents(&mut app);
    let orchestrator = pane(&app, ORCHESTRATOR);
    let split = app.split_pane(orchestrator, Dir::Right, AREA, false).expect("split").expect("a pane");
    let term = app.projects.pane_by_mut(split).expect("the split pane");
    term.agent.follow(Some("claude"));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
    term.resume = Some(AgentState { kind: "claude".into(), conversation: "c-other".into(), mode: None, account: None });
    let child = app.push_tab(workspace_at(&app, 0, 0), AREA, Some("child".into())).expect("a child tab");
    let child_pane = app.projects[0].workspaces[0].tabs[child.index()].panes[0].id;
    app.projects.pane_by_mut(child_pane).expect("the child pane").parent = Some(Parent::pane(orchestrator));
    app.show_flow();
    press(&mut app, " stop… ");
    let text = dialog_text(&app);
    assert!(
        text.contains("claude, in the same tab")
            && text.contains("a shell at its prompt, in the tab child (end run only)"),
        "{text}"
    );
}

#[test]
fn pause_asks_again_when_another_agent_joined_the_workspace() {
    let (mut app, _rx, _dir) = team();
    give_agents(&mut app);
    app.show_flow();
    press(&mut app, " stop… ");
    let extra = app.push_tab(workspace_at(&app, 0, 0), AREA, Some("late".into())).expect("another tab");
    let id = app.projects[0].workspaces[0].tabs[extra.index()].panes[0].id;
    let term = app.projects.pane_by_mut(id).expect("the agent");
    term.agent.follow(Some("claude"));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
    app.confirm_close_agent();
    let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("asked again") };
    assert!(dialog.pause.as_ref().is_some_and(|pause| pause.agents.contains(&id)));
}
