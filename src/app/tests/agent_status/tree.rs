use super::*;
use crate::app::agent_watch::{Listed, Notice};
use crate::flows::run::{Member, Run};
use crate::flows::{Flow, ORCHESTRATOR};

const TALL: Rect = Rect { x: 0, y: 0, width: 100, height: 30 };

struct Family {
    app: App,
    rx: Receiver<AppEvent>,
    _dirs: Vec<TempDir>,
    parent: u64,
    other: u64,
    child: u64,
}

fn family(activity: Activity) -> Family {
    let (mut app, rx, dirs) = app_with(1);
    app.config.agents_section = true;
    app.push_tab(workspace_at(&app, 0, 0), TALL, None).expect("a second tab");
    app.push_tab(workspace_at(&app, 0, 0), TALL, None).expect("a third tab");
    let mut ids = Vec::new();
    for tab in &mut app.projects[0].workspaces[0].tabs {
        let term = tab.pane_mut().expect("a pane");
        term.agent.follow(Some(agents::Known::Claude.name()));
        term.agent.update(Some(activity), activity != Activity::Waiting, Instant::now());
        ids.push(term.id);
    }
    let (parent, other, child) = (ids[0], ids[1], ids[2]);
    app.projects[0].workspaces[0].tabs[2].pane_mut().expect("the child").parent = Some(Parent::pane(parent));
    render(&mut app, TALL);
    Family { app, rx, _dirs: dirs, parent, other, child }
}

fn listed(app: &App) -> Vec<u64> {
    app.agent_places().into_iter().map(|place| app.placed(place).id).collect()
}

fn shape(app: &App) -> Vec<(usize, bool, Vec<bool>)> {
    app.agents_view().entries.into_iter().map(|e| (e.depth, e.last, e.rails)).collect()
}

fn row_pos(app: &App, i: usize) -> Position {
    let a = app.layout(TALL).shown(app.screen.nav);
    let r = ui::agent_row(a.agents_list, a.pitch, app.agent_places().len(), app.scroll.of(List::Agents), i);
    Position::new(r.x + 4, r.y + r.height / 2)
}

fn pane_status(app: &App, pane: u64) -> Option<Status> {
    app.projects.pane_by(pane).and_then(|term| term.agent.status())
}

#[test]
fn a_child_is_listed_right_under_its_parent() {
    let f = family(Activity::Idle);

    assert_eq!(
        (listed(&f.app), shape(&f.app)),
        (vec![f.parent, f.child, f.other], vec![(0, false, vec![]), (1, true, vec![]), (0, true, vec![])])
    );
}

#[test]
fn a_click_on_a_child_shows_its_pane() {
    let mut f = family(Activity::Idle);
    let at = row_pos(&f.app, 1);

    click_in(&mut f.app, at, TALL);

    assert_eq!(f.app.term().map(|t| t.id), Some(f.child));
}

#[test]
fn a_right_click_on_a_child_offers_marking_its_pane() {
    let mut f = family(Activity::Idle);
    let at = row_pos(&f.app, 1);

    mouse_in(&mut f.app, MouseEventKind::Down(MouseButton::Right), at, TALL);
    mouse_in(&mut f.app, MouseEventKind::Up(MouseButton::Right), at, TALL);
    assert_eq!(menu_labels(&f.app), ["mark as pending review", "view context", "sleep", "close agent"]);
    pick(&mut f.app, "mark as pending review");

    assert_eq!(
        (pane_status(&f.app, f.child), pane_status(&f.app, f.parent)),
        (Some(Status::Pending), Some(Status::Idle))
    );
}

#[test]
fn closing_the_parent_puts_the_child_back_in_its_place() {
    let mut f = family(Activity::Idle);

    f.app.close_tab(tab_at(&f.app, 0, 0, 0));
    wait_until("the parent's tab closes", || {
        drain(&mut f.app, &f.rx);
        f.app.projects[0].workspaces[0].tabs.len() == 2
    });
    let kept = f.app.projects.pane_by(f.child).and_then(|term| term.parent.as_ref().map(|p| p.pane));

    assert_eq!(
        (listed(&f.app), shape(&f.app), kept),
        (vec![f.other, f.child], vec![(0, false, vec![]), (0, true, vec![])], Some(f.parent))
    );
}

#[test]
fn the_key_for_the_next_agent_follows_the_tree() {
    let mut f = family(Activity::Waiting);
    f.app.config.prefix_key = "ctrl+]".into();
    let mut visited = Vec::new();

    for _ in 0..3 {
        send_key(&mut f.app, KeyCode::Char(']'), KeyModifiers::CONTROL);
        send_key(&mut f.app, KeyCode::Char('a'), KeyModifiers::NONE);
        visited.extend(f.app.term().map(|t| t.id));
    }

    assert_eq!(visited, [f.child, f.other, f.parent]);
}

fn depths(app: &App) -> Vec<usize> {
    shape(app).iter().map(|row| row.0).collect()
}

#[test]
fn a_new_conversation_in_the_parent_pane_gives_back_its_children() {
    let mut f = family(Activity::Idle);
    f.app.projects.pane_by_mut(f.child).expect("the child").parent = Some(by_conversation(f.parent, "c1"));
    converse(&mut f.app, f.parent, Some("c1"));
    let together = (listed(&f.app), depths(&f.app));

    converse(&mut f.app, f.parent, Some("c2"));
    let apart = (listed(&f.app), depths(&f.app));

    assert_eq!(together, (vec![f.parent, f.child, f.other], vec![0, 1, 0]));
    assert_eq!(apart, (vec![f.parent, f.other, f.child], vec![0, 0, 0]));
}

#[test]
fn a_run_started_by_an_agent_that_ended_stays_out_of_the_next_one() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);
    f.app.projects.pane_by_mut(f.parent).expect("the orchestrator").parent = Some(by_conversation(f.other, "c1"));
    converse(&mut f.app, f.other, Some("c1"));
    let before = (listed(&f.app), depths(&f.app));

    converse(&mut f.app, f.other, Some("c2"));

    assert_eq!(before, (vec![f.other, f.parent, f.child], vec![0, 1, 2]));
    assert_eq!((listed(&f.app), depths(&f.app)), (vec![f.parent, f.child, f.other], vec![0, 1, 0]));
    assert_eq!(labels(&f.app), [named(ORCHESTRATOR, true), named("coder", false), (None, true)]);
}

fn in_a_run(f: &mut Family) {
    let workspace = f.app.projects[0].workspaces[0].id;
    let mut run = Run::new(workspace, Flow::default(), "fix it".into());
    run.members.push(Member { role: ORCHESTRATOR.into(), pane: f.parent });
    run.members.push(Member { role: "coder".into(), pane: f.child });
    f.app.runs.push(run);
}

fn labels(app: &App) -> Vec<(Option<String>, bool)> {
    app.agents_view().entries.into_iter().map(|e| (e.role, e.place)).collect()
}

fn named(role: &str, place: bool) -> (Option<String>, bool) {
    (Some(role.to_string()), place)
}

#[test]
fn members_are_named_by_their_role_and_the_orchestrator_keeps_its_place() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);

    assert_eq!(labels(&f.app), [named(ORCHESTRATOR, true), named("coder", false), (None, true)]);
}

#[rstest]
#[case::its_agent_exited(false)]
#[case::its_tab_closed(true)]
fn a_member_whose_orchestrator_is_not_listed_shows_its_place_and_its_role(#[case] close: bool) {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);

    if close {
        f.app.close_tab(tab_at(&f.app, 0, 0, 0));
        wait_until("the parent's tab closes", || {
            drain(&mut f.app, &f.rx);
            f.app.projects[0].workspaces[0].tabs.len() == 2
        });
    } else {
        f.app.projects.pane_by_mut(f.parent).expect("the orchestrator").agent.follow(None);
    }

    let coder = f.app.agents_view().entries.into_iter().map(|e| (e.role, e.place)).find(|(role, _)| role.is_some());
    assert_eq!(coder, Some(named("coder", true)));
}

#[test]
fn a_renamed_tab_does_not_change_the_role() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);
    f.app.projects[0].workspaces[0].tabs[2].name = Some("tester".into());
    f.app.projects[0].workspaces[0].tabs[1].name = Some("coder".into());

    assert_eq!(labels(&f.app), [named(ORCHESTRATOR, true), named("coder", false), (None, true)]);
}

#[test]
fn an_agent_a_member_starts_keeps_its_line() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);
    f.app.push_tab(workspace_at(&f.app, 0, 0), TALL, None).expect("a fourth tab");
    let term = f.app.projects[0].workspaces[0].tabs[3].pane_mut().expect("a pane");
    term.agent.follow(Some(agents::Known::Claude.name()));
    term.agent.update(Some(Activity::Idle), true, Instant::now());
    term.parent = Some(Parent::pane(f.child));

    let view = f.app.agents_view().entries;

    assert_eq!(
        view.iter().map(|e| (e.depth, e.role.clone(), e.place)).collect::<Vec<_>>(),
        [(0, Some(ORCHESTRATOR.to_string()), true), (1, Some("coder".into()), false), (2, None, true), (0, None, true)]
    );
}

#[test]
fn a_pane_keeps_its_seat_when_another_agent_runs_in_it() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);

    let term = f.app.projects.pane_by_mut(f.child).expect("the coder");
    term.agent.follow(Some(agents::Known::Codex.name()));
    term.agent.update(Some(Activity::Idle), true, Instant::now());

    assert_eq!(labels(&f.app)[1], named("coder", false));
}

#[test]
fn status_gives_each_member_its_role() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);

    let rows = f.app.report(None).panes();
    let role = |pane: u64| rows.iter().find(|row| row.pane == pane).map(|row| row.role.clone());

    assert_eq!(
        (role(f.parent), role(f.child), role(f.other)),
        (Some(Some(ORCHESTRATOR.to_string())), Some(Some("coder".to_string())), Some(None))
    );
}

#[test]
fn a_role_that_goes_changes_what_watchers_see() {
    let mut f = family(Activity::Idle);
    in_a_run(&mut f);
    let before = f.app.refreshed();

    f.app.runs.first_mut().members.retain(|member| member.role != "coder");

    assert_ne!(f.app.refreshed(), before);
}

mod folds {
    use super::*;

    fn shown_ids(app: &App) -> Vec<u64> {
        let (listed, nodes) = app.shown_agents(false);
        let id = |listed: &Listed| match listed {
            Listed::Here(place) => app.placed(*place).id,
            Listed::There(there) => there.pane.id,
        };
        nodes.into_iter().map(|node| id(&listed[node.index])).collect()
    }

    fn row_at(app: &App, i: usize, on_arrow: bool) -> Position {
        let a = app.layout(TALL).shown(app.screen.nav);
        let r = ui::agent_row(a.agents_list, a.pitch, app.shown_agents(false).1.len(), app.scroll.of(List::Agents), i);
        let depth = app.agents_view().entries[i].depth;
        let x = if on_arrow { ui::agent_fold(r, depth).right() - 1 } else { r.x + 4 };
        Position::new(x, r.y + r.height / 2)
    }

    fn collapsed(app: &App, pane: u64) -> bool {
        app.projects.pane_by(pane).is_some_and(Term::collapsed)
    }

    fn fourth(f: &mut Family, parent: u64, activity: Activity) -> u64 {
        f.app.push_tab(workspace_at(&f.app, 0, 0), TALL, None).expect("a fourth tab");
        let term = f.app.projects[0].workspaces[0].tabs.last_mut().and_then(Tab::pane_mut).expect("a pane");
        term.agent.follow(Some(agents::Known::Claude.name()));
        term.agent.update(Some(activity), activity != Activity::Waiting, Instant::now());
        term.parent = Some(Parent::pane(parent));
        term.id
    }

    #[test]
    fn a_click_on_the_arrow_folds_and_does_not_jump() {
        let mut f = family(Activity::Idle);
        f.app.jump_to_pane(f.other);

        let at = row_at(&f.app, 0, true);
        click_in(&mut f.app, at, TALL);
        let after = (shown_ids(&f.app), collapsed(&f.app, f.parent), f.app.term().map(|t| t.id));
        let at = row_at(&f.app, 0, true);
        click_in(&mut f.app, at, TALL);

        assert_eq!(after, (vec![f.parent, f.other], true, Some(f.other)));
        assert_eq!((shown_ids(&f.app), collapsed(&f.app, f.parent)), (vec![f.parent, f.child, f.other], false));
    }

    #[test]
    fn a_click_elsewhere_on_the_parent_still_jumps() {
        let mut f = family(Activity::Idle);

        let at = row_at(&f.app, 0, false);
        click_in(&mut f.app, at, TALL);

        assert_eq!((f.app.term().map(|t| t.id), collapsed(&f.app, f.parent)), (Some(f.parent), false));
    }

    #[test]
    fn the_menu_offers_to_collapse_and_then_to_expand() {
        let mut f = family(Activity::Idle);
        let at = row_at(&f.app, 0, false);

        mouse_in(&mut f.app, MouseEventKind::Down(MouseButton::Right), at, TALL);
        mouse_in(&mut f.app, MouseEventKind::Up(MouseButton::Right), at, TALL);
        assert_eq!(menu_labels(&f.app), ["mark as pending review", "collapse", "view context", "sleep", "close agent"]);
        pick(&mut f.app, "collapse");
        render(&mut f.app, TALL);
        let at = row_at(&f.app, 0, false);
        mouse_in(&mut f.app, MouseEventKind::Down(MouseButton::Right), at, TALL);
        mouse_in(&mut f.app, MouseEventKind::Up(MouseButton::Right), at, TALL);

        assert_eq!(menu_labels(&f.app), ["mark as pending review", "expand", "view context", "sleep", "close agent"]);
        assert!(collapsed(&f.app, f.parent));
    }

    #[test]
    fn a_row_without_children_offers_no_fold() {
        let mut f = family(Activity::Idle);
        let at = row_at(&f.app, 1, false);

        mouse_in(&mut f.app, MouseEventKind::Down(MouseButton::Right), at, TALL);
        mouse_in(&mut f.app, MouseEventKind::Up(MouseButton::Right), at, TALL);

        assert_eq!(menu_labels(&f.app), ["mark as pending review", "view context", "sleep", "close agent"]);
    }

    #[rstest]
    #[case::a_waiting_child(Activity::Waiting, Some(Status::Waiting))]
    #[case::working_ones_say_nothing(Activity::Working, None)]
    fn a_collapsed_row_counts_every_level_and_shows_what_needs_you(
        #[case] activity: Activity,
        #[case] attention: Option<Status>,
    ) {
        let mut f = family(activity);
        let under = f.child;
        fourth(&mut f, under, Activity::Working);
        f.app.set_agent_fold(f.parent, true);

        let entry = f.app.agents_view().entries.remove(0);

        assert_eq!((entry.fold, entry.hidden, entry.attention), (Some(true), 2, attention));
    }

    #[test]
    fn collapsing_the_parent_of_the_focused_pane_moves_the_rail_up() {
        let mut f = family(Activity::Idle);
        f.app.jump_to_pane(f.child);
        render(&mut f.app, TALL);

        f.app.set_agent_fold(f.parent, true);
        render(&mut f.app, TALL);
        let view = f.app.agents_view().entries;

        assert_eq!((view.len(), view[0].active, view[1].active), (2, true, false));
        assert!(collapsed(&f.app, f.parent));
    }

    #[test]
    fn the_key_for_the_next_agent_reaches_a_hidden_agent_and_opens_the_way() {
        let mut f = family(Activity::Waiting);
        f.app.config.prefix_key = "ctrl+]".into();
        f.app.jump_to_pane(f.other);
        render(&mut f.app, TALL);
        f.app.set_agent_fold(f.parent, true);

        send_key(&mut f.app, KeyCode::Char(']'), KeyModifiers::CONTROL);
        send_key(&mut f.app, KeyCode::Char('a'), KeyModifiers::NONE);
        render(&mut f.app, TALL);

        assert_eq!(f.app.term().map(|t| t.id), Some(f.parent));
        send_key(&mut f.app, KeyCode::Char(']'), KeyModifiers::CONTROL);
        send_key(&mut f.app, KeyCode::Char('a'), KeyModifiers::NONE);
        render(&mut f.app, TALL);
        assert_eq!((f.app.term().map(|t| t.id), collapsed(&f.app, f.parent)), (Some(f.child), false));
        assert_eq!(shown_ids(&f.app), vec![f.parent, f.child, f.other]);
    }

    #[test]
    fn a_focus_that_lands_after_none_was_open_still_opens_the_way() {
        let mut f = family(Activity::Idle);
        f.app.set_agent_fold(f.parent, true);
        f.app.scroll.forget_followed_pane();

        f.app.jump_to_pane(f.child);
        render(&mut f.app, TALL);

        assert_eq!((f.app.term().map(|t| t.id), collapsed(&f.app, f.parent)), (Some(f.child), false));
    }

    #[test]
    fn the_first_follow_unfolds_nothing() {
        let mut f = family(Activity::Idle);
        f.app.set_agent_fold(f.parent, true);
        f.app.scroll.before_first_follow();

        render(&mut f.app, TALL);

        assert!(collapsed(&f.app, f.parent));
    }

    #[test]
    fn a_notification_click_reaches_a_hidden_agent_and_opens_the_way() {
        let mut f = family(Activity::Waiting);
        f.app.jump_to_pane(f.other);
        render(&mut f.app, TALL);
        f.app.set_agent_fold(f.parent, true);
        let (project, workspace) = (f.app.projects[0].id, f.app.projects[0].workspaces[0].id);
        f.app.notify(Notice {
            agent: "claude",
            status: Status::Waiting,
            at: (project, workspace),
            panes: vec![f.child],
            principal: true,
        });
        let token = f.app.messages.toast.as_ref().and_then(|toast| toast.go.clone()).expect("a go");

        f.app.notification_clicked(&token);
        render(&mut f.app, TALL);

        assert_eq!((f.app.term().map(|t| t.id), collapsed(&f.app, f.parent)), (Some(f.child), false));
        assert_eq!(shown_ids(&f.app), vec![f.parent, f.child, f.other]);
    }

    #[test]
    fn a_child_that_starts_under_a_collapsed_parent_stays_hidden() {
        let mut f = family(Activity::Idle);
        f.app.jump_to_pane(f.other);
        render(&mut f.app, TALL);
        f.app.set_agent_fold(f.parent, true);

        let under = f.parent;
        fourth(&mut f, under, Activity::Idle);
        f.app.jump_to_pane(f.other);
        render(&mut f.app, TALL);
        let entry = f.app.agents_view().entries.remove(0);

        assert_eq!((shown_ids(&f.app), entry.hidden, collapsed(&f.app, f.parent)), (vec![f.parent, f.other], 2, true));
    }

    #[test]
    fn folds_keep_the_order_every_agent_uses() {
        let mut f = family(Activity::Idle);
        let before = listed(&f.app);

        f.app.set_agent_fold(f.parent, true);

        assert_eq!((listed(&f.app), shown_ids(&f.app)), (before, vec![f.parent, f.other]));
    }

    #[test]
    fn the_scroll_is_clamped_when_a_fold_removes_rows() {
        let mut f = family(Activity::Idle);
        let under = f.parent;
        for _ in 0..5 {
            fourth(&mut f, under, Activity::Idle);
        }
        f.app.screen.widths.agents = Some(6);
        render(&mut f.app, TALL);
        let areas = f.app.layout(TALL);
        f.app.scroll.set(List::Agents, f.app.agent_layout(&areas).scrolled(100));
        let high = f.app.scroll.of(List::Agents);

        f.app.set_agent_fold(f.parent, true);

        assert!(high > 0);
        assert_eq!(f.app.scroll.of(List::Agents), f.app.agent_layout(&f.app.screen.drawn).scrolled(0));
        assert!(f.app.scroll.of(List::Agents) < high);
    }

    fn fold_of(f: &Family) -> Option<By> {
        f.app.projects.pane_by(f.parent).and_then(|term| term.fold.clone())
    }

    fn folded_c1(f: &mut Family) {
        agent_in_front(&mut f.app, f.parent, Some(4242), Some("c1"));
        f.app.projects.pane_by_mut(f.child).expect("the child").parent = Some(by_conversation(f.parent, "c1"));
        f.app.set_agent_fold(f.parent, true);
    }

    #[test]
    fn a_new_conversation_in_the_folded_pane_shows_its_own_team() {
        let mut f = family(Activity::Idle);
        folded_c1(&mut f);
        assert_eq!((shown_ids(&f.app), collapsed(&f.app, f.parent)), (vec![f.parent, f.other], true));

        agent_in_front(&mut f.app, f.parent, Some(4343), Some("c2"));
        let under = f.parent;
        let new = fourth(&mut f, under, Activity::Idle);
        f.app.projects.pane_by_mut(new).expect("the new pane").parent = Some(by_conversation(f.parent, "c2"));
        let entry = f.app.agents_view().entries.remove(0);

        assert_eq!(shown_ids(&f.app), vec![f.parent, new, f.other, f.child]);
        assert_eq!((entry.fold, collapsed(&f.app, f.parent)), (Some(false), false));
        assert!(f.app.report(None).projects.iter().all(|p| {
            p.workspaces.iter().all(|w| w.tabs.iter().all(|t| t.panes.iter().all(|pane| !pane.collapsed)))
        }));
    }

    #[test]
    fn a_fold_comes_back_with_its_conversation() {
        let mut f = family(Activity::Idle);
        folded_c1(&mut f);

        let seen: Vec<(bool, Vec<u64>)> = [(Some(4343), Some("c2")), (None, None), (Some(4444), Some("c1"))]
            .into_iter()
            .map(|(pid, id)| {
                agent_in_front(&mut f.app, f.parent, pid, id);
                (collapsed(&f.app, f.parent), shown_ids(&f.app))
            })
            .collect();

        assert_eq!(seen.iter().map(|(held, _)| *held).collect::<Vec<_>>(), [false, false, true]);
        assert_eq!(seen[2].1, vec![f.parent, f.other]);
    }

    #[rstest]
    #[case::another_process(Some(4343))]
    #[case::the_agent_exits(None)]
    fn an_agent_whose_conversation_is_not_read_keeps_its_fold_while_its_process_runs(#[case] later: Option<i32>) {
        let mut f = family(Activity::Idle);
        agent_in_front(&mut f.app, f.parent, Some(4242), None);

        f.app.set_agent_fold(f.parent, true);
        assert_eq!((fold_of(&f), collapsed(&f.app, f.parent)), (Some(By::Agent(4242)), true));
        agent_in_front(&mut f.app, f.parent, later, None);

        assert!(!collapsed(&f.app, f.parent));
    }

    #[test]
    fn a_fold_made_at_the_shell_ends_when_an_agent_starts_there() {
        let mut f = family(Activity::Idle);
        f.app.set_agent_fold(f.parent, true);
        assert!(matches!(fold_of(&f), Some(By::Shell(_))));

        agent_in_front(&mut f.app, f.parent, Some(4242), None);

        assert_eq!((collapsed(&f.app, f.parent), shown_ids(&f.app)), (false, vec![f.parent, f.child, f.other]));
    }

    #[test]
    fn a_fold_by_process_takes_the_conversation_once_read() {
        let mut f = family(Activity::Idle);
        agent_in_front(&mut f.app, f.parent, Some(4242), None);
        f.app.set_agent_fold(f.parent, true);

        converse(&mut f.app, f.parent, Some("c1"));
        f.app.learn_conversations();

        let c1 = Conversation { kind: "claude".into(), conversation: "c1".into() };
        assert_eq!(fold_of(&f), Some(By::Conversation(c1)));
    }

    #[rstest]
    #[case::resumed("c1", true)]
    #[case::started_over("c2", false)]
    fn an_agent_restarted_on_another_account_keeps_its_fold_when_it_resumes(
        #[case] conversation: &str,
        #[case] holds: bool,
    ) {
        let mut f = family(Activity::Idle);
        folded_c1(&mut f);
        let cwd = f.app.projects.pane_by(f.parent).and_then(Term::cwd).expect("a folder");

        assert!(f.app.respawn_in(f.parent, cwd, crate::accounts::Accounts::default()).expect("respawned"));
        assert!(!collapsed(&f.app, f.parent));
        converse(&mut f.app, f.parent, Some(conversation));

        assert_eq!(collapsed(&f.app, f.parent), holds);
    }

    #[test]
    fn an_unknown_pane_cannot_be_folded() {
        let mut f = family(Activity::Idle);

        assert!(!f.app.set_agent_fold(9999, true));
    }
}
