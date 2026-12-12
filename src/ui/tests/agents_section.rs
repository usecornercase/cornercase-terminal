use super::*;

const TALL: Rect = Rect { x: 0, y: 0, width: W, height: 30 };

fn with_agents(sidebar: Sidebar) -> Areas {
    full_layout(TALL, Widths::default(), Screen { sidebar, agents: true, ..Screen::default() })
}

fn agent(status: Status, agent: &str, project: &str, workspace: Option<&str>, details: Details) -> AgentEntry {
    AgentEntry {
        status: Some(status),
        agent: agent.into(),
        project: project.into(),
        workspace: workspace.map(String::from),
        role: None,
        place: true,
        details,
        active: false,
        depth: 0,
        last: true,
        rails: Vec::new(),
        fold: None,
        hidden: 0,
        attention: None,
        machine: None,
        here: None,
    }
}

fn details(model: &str, percent: Option<u16>) -> Details {
    Details {
        model: Some(model.into()),
        percent,
        subagents: 0,
        memory: None,
        account: None,
        compacted: false,
        by: None,
        asleep: false,
    }
}

fn entries() -> Vec<AgentEntry> {
    vec![
        agent(
            Status::Waiting,
            "claude",
            "cornercase",
            Some("issue-98-remove-in-background"),
            details("Opus 5.5", Some(23)),
        ),
        AgentEntry { active: true, ..agent(Status::Working, "codex", "website", None, details("gpt-5.5", Some(41))) },
        agent(Status::Done, "claude", "api", Some("main"), Details::default()),
    ]
}

fn shown(sidebar: Sidebar, entries: Vec<AgentEntry>) -> View<'static> {
    let folded = ProjectShape { collapsed: true, ..ProjectShape::default() };
    let tree = TreeView {
        shape: TreeShape { groups: Vec::new(), projects: vec![folded; 3], tab_bar: false },
        workspaces: Vec::new(),
    };
    View {
        has_project: true,
        issues: true,
        active: 1,
        active_tab: Some(0),
        sidebar,
        workspaces: vec![WorkspaceEntry {
            shared: 0,
            collapsed: false,
            name: "default".into(),
            tabs: vec!["codex".into()],
            behind: 0,
            pull: None,
            removing: false,
            setting_up: false,
            closed: 0,
            changed: None,
            machine: None,
        }],
        tree: (sidebar == Sidebar::Tree).then_some(tree),
        agents: Some(AgentsView { entries, scroll: 0 }),
        ..view(&["cornercase", "website", "api"])
    }
}

#[rstest]
#[case::side_by_side(Sidebar::SideBySide)]
#[case::projects_on_top(Sidebar::ProjectsOnTop)]
#[case::workspaces_on_top(Sidebar::WorkspacesOnTop)]
#[case::tree(Sidebar::Tree)]
fn sits_below_the_lists_and_above_the_footer(#[case] sidebar: Sidebar) {
    let a = with_agents(sidebar);
    let clear = |r: Rect| !r.intersects(a.agents) && !r.intersects(a.agents_border);
    assert_eq!(
        (clear(a.list), clear(a.workspaces_list), a.agents_title.y, a.agents.bottom()),
        (true, true, a.agents_border.bottom(), a.separator.y)
    );
}

#[rstest]
#[case::side_by_side(Sidebar::SideBySide)]
#[case::projects_on_top(Sidebar::ProjectsOnTop)]
#[case::workspaces_on_top(Sidebar::WorkspacesOnTop)]
#[case::tree(Sidebar::Tree)]
fn leaves_the_pane_as_it_was(#[case] sidebar: Sidebar) {
    assert_eq!(with_agents(sidebar).pane, layout_with(TALL, Widths::default(), false, sidebar).pane);
}

#[test]
fn takes_a_third_of_the_room_by_default() {
    assert_eq!(with_agents(Sidebar::ProjectsOnTop).agents.height, 7);
}

#[rstest]
#[case::too_tall(Some(100), 10)]
#[case::too_short(Some(1), MIN_STACK_SECTION)]
#[case::saved(Some(8), 8)]
fn keeps_its_height_within_both_lists_minimum(#[case] saved: Option<u16>, #[case] rows: u16) {
    let widths = Widths { agents: saved, ..Widths::default() };
    let a = full_layout(TALL, widths, Screen { sidebar: Sidebar::ProjectsOnTop, agents: true, ..Screen::default() });
    assert_eq!((a.agents.height, a.list.height >= 1, a.workspaces_list.height >= 1), (rows, true, true));
}

#[test]
fn the_stack_line_cannot_be_dragged_into_it() {
    let widths = Widths::default().stacked_dragged(
        Border::Stack,
        Position::new(5, 28),
        TALL,
        Screen { agents: true, ..Screen::default() },
    );
    let a = full_layout(TALL, widths, Screen { sidebar: Sidebar::ProjectsOnTop, agents: true, ..Screen::default() });
    assert_eq!((widths.stack, a.workspaces_list.bottom() <= a.agents_border.y), (Some(8), true));
}

#[rstest]
#[case::side_by_side(Sidebar::SideBySide)]
#[case::stacked(Sidebar::ProjectsOnTop)]
#[case::tree(Sidebar::Tree)]
fn its_line_is_a_border(#[case] sidebar: Sidebar) {
    let line = with_agents(sidebar).agents_border;
    assert_eq!(with_agents(sidebar).border_hit(Position::new(line.x + 2, line.y)), Some(Border::Agents));
}

#[test]
fn a_double_click_on_its_line_resets_it() {
    assert_eq!(Widths { agents: Some(9), ..Widths::default() }.reset(Border::Agents).agents, None);
}

#[test]
fn a_click_on_the_second_line_of_a_row_hits_that_agent() {
    let list = with_agents(Sidebar::ProjectsOnTop).agents_list;
    let row = agent_row(list, 1, 3, 0, 1);
    assert_eq!(agent_hit(list, 1, 3, 0, Position::new(row.x + 3, row.y + 1)), Some(1));
}

#[test]
fn rows_below_the_section_are_counted() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let t = render_sized(&shown(Sidebar::ProjectsOnTop, [entries(), entries()].concat()), W, TALL.height);
    assert_eq!(row_text(&t, agent_rows(a.agents_list, 1, 6, 0).more_below()).trim(), "↓ 4 more");
}

#[test]
fn the_agent_on_screen_gets_the_rail_and_the_surface() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, 1, 3, 0, 1);
    let t = render_sized(&shown(Sidebar::ProjectsOnTop, entries()), W, TALL.height);
    let cell = &t.backend().buffer()[(row.x, row.y + 1)];
    assert_eq!((cell.symbol(), cell.fg, cell.bg), ("▌", Color::Cyan, DARK_SURFACE));
}

#[test]
fn a_hovered_row_is_filled() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, 1, 3, 0, 0);
    let v = View { hover: Some(Position::new(row.x + 4, row.y)), ..shown(Sidebar::ProjectsOnTop, entries()) };
    let t = render_sized(&v, W, TALL.height);
    assert_eq!(t.backend().buffer()[(row.right() - 2, row.y + 1)].bg, DARK_HOVER);
}

#[rstest]
#[case::wide(30 + CLOSE_BUTTON_WIDTH, "! cornercase › issue-98-re…")]
#[case::without_the_workspace(18, "! cornercase")]
#[case::cut(12, "! corner…")]
fn a_narrow_row_drops_the_workspace_then_cuts_the_project(#[case] width: u16, #[case] expected: &str) {
    let r = Rect::new(0, 0, width, 2);
    let mut t = Terminal::new(TestBackend::new(width, 2)).expect("test backend");
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    t.draw(|f| draw_agent(f, &v, r, 1, &entries()[0])).expect("draw");
    assert_eq!(row_text(&t, Rect { height: 1, ..r }).trim(), expected);
}

#[test]
fn compact_mode_shows_it_as_a_third_menu() {
    let small = full_layout(
        SMALL,
        Widths::default(),
        Screen { sidebar: Sidebar::ProjectsOnTop, agents: true, ..Screen::default() },
    );
    let agents = small.shown(Some(Nav::Agents));
    let projects = small.shown(Some(Nav::Projects));
    assert_eq!(
        (agents.agents_list.is_empty(), agents.list.is_empty(), agents.workspaces_list.is_empty()),
        (false, true, true)
    );
    assert_eq!((agents.back.is_empty(), agents.agents_button.is_empty()), (false, true));
    assert_eq!((projects.agents_list.is_empty(), projects.agents_button.is_empty()), (true, false));
}

#[test]
fn compact_mode_has_no_agents_button_when_it_is_off() {
    assert!(layout(SMALL, Widths::default()).shown(Some(Nav::Projects)).agents_button.is_empty());
}

#[test]
fn renders_side_by_side() {
    insta::assert_snapshot!(render_sized(&shown(Sidebar::SideBySide, entries()), W, TALL.height).backend());
}

#[test]
fn renders_projects_on_top() {
    insta::assert_snapshot!(render_sized(&shown(Sidebar::ProjectsOnTop, entries()), W, TALL.height).backend());
}

#[test]
fn renders_workspaces_on_top() {
    let v = shown(Sidebar::WorkspacesOnTop, entries());
    insta::assert_snapshot!(render_sized(&v, W, TALL.height).backend());
}

#[test]
fn renders_the_tree() {
    insta::assert_snapshot!(render_sized(&shown(Sidebar::Tree, entries()), W, TALL.height).backend());
}

#[test]
fn renders_in_a_narrow_column() {
    let v = View {
        widths: Widths { projects: MIN_COLUMN_WIDTH + 4, ..Widths::default() },
        ..shown(Sidebar::ProjectsOnTop, entries())
    };
    insta::assert_snapshot!(render_sized(&v, W, TALL.height).backend());
}

#[test]
fn renders_no_agents_running() {
    insta::assert_snapshot!(render_sized(&shown(Sidebar::ProjectsOnTop, Vec::new()), W, TALL.height).backend());
}

#[test]
fn renders_the_compact_agents_menu() {
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, entries()) };
    insta::assert_snapshot!(render_sized(&v, SMALL.width, SMALL.height).backend());
}

#[test]
fn renders_the_compact_projects_menu_with_its_button() {
    let v = View { nav: Some(Nav::Projects), ..shown(Sidebar::ProjectsOnTop, entries()) };
    insta::assert_snapshot!(render_sized(&v, SMALL.width, SMALL.height).backend());
}

#[test]
fn short_terminals_do_not_panic() {
    for sidebar in Sidebar::ALL {
        for height in 1..=TALL.height {
            render_sized(&shown(sidebar, entries()), W, height);
        }
    }
}

fn child(entry: AgentEntry, depth: usize, last: bool, rails: &[bool]) -> AgentEntry {
    AgentEntry { depth, last, rails: rails.to_vec(), ..entry }
}

fn family() -> Vec<AgentEntry> {
    let [parent, codex, done] = <[AgentEntry; 3]>::try_from(entries()).expect("three entries");
    vec![
        parent,
        child(codex, 1, false, &[]),
        child(agent(Status::Idle, "gemini", "website", None, Details::default()), 2, true, &[true]),
        child(done, 1, true, &[]),
        agent(Status::Working, "claude", "blog", None, details("Sonnet 5", Some(8))),
    ]
}

fn deep() -> Vec<AgentEntry> {
    let leaf = |depth, rails: &[bool]| {
        child(agent(Status::Idle, "claude", "api", None, Details::default()), depth, false, rails)
    };
    vec![
        agent(Status::Working, "claude", "api", None, Details::default()),
        leaf(1, &[]),
        leaf(2, &[true]),
        leaf(3, &[true, true]),
        child(agent(Status::Done, "codex", "api", None, Details::default()), 3, true, &[true, true]),
        child(agent(Status::Idle, "codex", "api", None, Details::default()), 2, true, &[true]),
        child(agent(Status::Idle, "gemini", "api", None, Details::default()), 1, true, &[]),
    ]
}

const ROOMY: u16 = 50;

fn roomy(projects: u16, entries: Vec<AgentEntry>) -> View<'static> {
    let widths = Widths { projects, agents: Some(ROOMY / 2), ..Widths::default() };
    View { widths, ..shown(Sidebar::ProjectsOnTop, entries) }
}

#[test]
fn renders_children_under_their_parent() {
    let v = roomy(Widths::default().projects, family());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_level_past_the_limit_at_the_limit() {
    let v = roomy(Widths::default().projects, deep());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_children_in_a_narrow_column() {
    let flat = family().into_iter().map(|e| AgentEntry { depth: e.depth.min(1), rails: Vec::new(), ..e }).collect();
    let v = roomy(MIN_COLUMN_WIDTH + 2, flat);
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_children_in_the_compact_agents_menu() {
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, family()) };
    insta::assert_snapshot!(render_sized(&v, SMALL.width, SMALL.height).backend());
}

#[test]
fn the_guides_take_the_line_colour() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, 1, 5, 0, 1);
    let t = render_sized(&shown(Sidebar::ProjectsOnTop, family()), W, TALL.height);
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    let cells = [(row.x + 2, row.y), (row.x + 2, row.y + 1)].map(|(x, y)| {
        let cell = &t.backend().buffer()[(x, y)];
        (cell.symbol().to_string(), cell.fg)
    });
    assert_eq!(cells, [("├".to_string(), v.line()), ("│".to_string(), v.line())]);
}

fn member(role: &str, status: Status, agent_name: &str, last: bool) -> AgentEntry {
    AgentEntry {
        role: Some(role.into()),
        place: false,
        ..child(agent(status, agent_name, "web-shop", Some("fix/empty-address"), Details::default()), 1, last, &[])
    }
}

fn orchestrator() -> AgentEntry {
    AgentEntry {
        role: Some("orchestrator".into()),
        ..agent(Status::Working, "claude", "web-shop", Some("fix/empty-address"), details("Opus 5.5", Some(23)))
    }
}

fn run() -> Vec<AgentEntry> {
    vec![
        orchestrator(),
        member("coder", Status::Working, "claude", false),
        member("reviewer", Status::Idle, "codex", false),
        member("security", Status::Idle, "gemini", false),
        member("tester", Status::Done, "claude", true),
    ]
}

#[test]
fn renders_a_run_by_its_roles() {
    let v = roomy(Widths::default().projects, run());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_run_in_a_wide_column() {
    let v = roomy(50, run());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_run_in_the_compact_agents_menu() {
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, run()) };
    insta::assert_snapshot!(render_sized(&v, SMALL.width, SMALL.height).backend());
}

fn first_line(width: u16, entry: &AgentEntry) -> String {
    let width = if width < MIN_MENU_ROW_WIDTH { width } else { width + CLOSE_BUTTON_WIDTH };
    let r = Rect::new(0, 0, width, 2);
    let mut t = Terminal::new(TestBackend::new(width, 2)).expect("test backend");
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    t.draw(|f| draw_agent(f, &v, r, 1, entry)).expect("draw");
    row_text(&t, Rect { height: 1, ..r }).trim().to_string()
}

#[rstest]
#[case::whole(48, "◐ web-shop › fix/empty-address · orchestrator")]
#[case::role_cut(41, "◐ web-shop › fix/empty-address · orch…")]
#[case::role_dropped(39, "◐ web-shop › fix/empty-address")]
#[case::place_cut(30, "◐ web-shop › fix/empty-add…")]
fn the_orchestrator_adds_its_role_to_its_place_when_it_fits(#[case] width: u16, #[case] expected: &str) {
    assert_eq!(first_line(width, &orchestrator()), expected);
}

#[rstest]
#[case::whole(20, "└ ○ reviewer")]
#[case::cut(12, "└ ○ revi…")]
fn a_member_shows_only_its_role_cut_at_the_end(#[case] width: u16, #[case] expected: &str) {
    assert_eq!(first_line(width, &member("reviewer", Status::Idle, "codex", true)), expected);
}

#[test]
fn a_member_without_a_listed_orchestrator_shows_its_place_and_its_role() {
    let root = AgentEntry { depth: 0, place: true, ..member("coder", Status::Working, "claude", true) };
    assert_eq!(first_line(60, &root), "◐ web-shop › fix/empty-address · coder");
}

#[test]
fn the_role_separator_is_muted_and_the_role_takes_the_rows_colour() {
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    let width = 48;
    let r = Rect::new(0, 0, width, 2);
    let mut t = Terminal::new(TestBackend::new(width, 2)).expect("test backend");
    t.draw(|f| draw_agent(f, &v, r, 1, &orchestrator())).expect("draw");
    let buffer = t.backend().buffer();
    let dot = (0..width).find(|x| buffer[(*x, 0)].symbol() == "·").expect("separator");
    assert_eq!((buffer[(dot, 0)].fg, buffer[(dot + 2, 0)].fg), (v.muted, v.soft));
}

fn folding(entry: AgentEntry, fold: bool, hidden: usize, attention: Option<Status>) -> AgentEntry {
    AgentEntry { fold: Some(fold), hidden, attention, ..entry }
}

fn expanded_family() -> Vec<AgentEntry> {
    let mut rows = family();
    rows[0] = folding(rows[0].clone(), false, 0, None);
    rows[1] = folding(rows[1].clone(), false, 0, None);
    rows
}

fn collapsed_family() -> Vec<AgentEntry> {
    let mut rows = family();
    let parent = folding(rows.remove(0), true, 3, Some(Status::Done));
    vec![parent, rows.remove(3)]
}

#[test]
fn renders_an_expanded_parent() {
    let v = roomy(Widths::default().projects, expanded_family());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_collapsed_parent() {
    let v = roomy(Widths::default().projects, collapsed_family());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_collapsed_parent_in_a_narrow_column() {
    let v = roomy(MIN_COLUMN_WIDTH + 2, collapsed_family());
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_collapsed_parent_in_the_compact_agents_menu() {
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, collapsed_family()) };
    insta::assert_snapshot!(render_sized(&v, SMALL.width, SMALL.height).backend());
}

fn drawn(entry: &AgentEntry, width: u16) -> Terminal<TestBackend> {
    let r = Rect::new(0, 0, width, 2);
    let mut t = Terminal::new(TestBackend::new(width, 2)).expect("test backend");
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    t.draw(|f| draw_agent(f, &v, r, 1, entry)).expect("draw");
    t
}

#[rstest]
#[case::root(0)]
#[case::child(1)]
#[case::grandchild(3)]
fn the_arrow_sits_in_the_blank_cell_before_the_icon(#[case] depth: usize) {
    let entry = AgentEntry {
        depth,
        ..folding(agent(Status::Working, "claude", "api", None, Details::default()), false, 0, None)
    };
    let r = Rect::new(0, 0, 40, 2);
    let t = drawn(&entry, 40);
    let x = agent_fold(r, depth).right() - 1;
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    let cell = &t.backend().buffer()[(x, 0)];
    assert_eq!((cell.symbol(), cell.fg), ("▾", v.muted));
    assert_eq!(t.backend().buffer()[(u16::try_from(2 * depth + 2).expect("small"), 0)].symbol(), "◐");
}

#[test]
fn a_row_without_children_has_no_arrow() {
    let t = drawn(&agent(Status::Working, "claude", "api", None, Details::default()), 40);
    assert!(["▾", "▸"].iter().all(|arrow| !row_text(&t, Rect::new(0, 0, 40, 1)).contains(arrow)));
}

#[rstest]
#[case::whole(30, "▸○ web-shop › fix/empty-… +4")]
#[case::cut_before_the_count(14, "▸○ web-s… +4")]
#[case::count_dropped(8, "▸○ we…")]
fn a_collapsed_row_counts_what_it_hides_after_its_place(#[case] width: u16, #[case] expected: &str) {
    let entry = folding(
        agent(Status::Idle, "claude", "web-shop", Some("fix/empty-address"), Details::default()),
        true,
        4,
        None,
    );
    assert_eq!(first_line(width, &entry), expected);
}

#[test]
fn a_collapsed_row_shows_the_attention_of_what_it_hides() {
    let entry =
        folding(agent(Status::Idle, "claude", "web-shop", None, Details::default()), true, 4, Some(Status::Waiting));
    assert!(first_line(30, &entry).ends_with("! +4"));
}

#[test]
fn an_expanded_row_shows_no_count() {
    let entry =
        folding(agent(Status::Idle, "claude", "web-shop", None, Details::default()), false, 4, Some(Status::Waiting));
    assert!(!first_line(30, &entry).contains("+4"));
}

#[test]
fn the_fold_target_is_the_lead_over_the_whole_row() {
    assert_eq!(agent_fold(Rect::new(0, 5, 30, 3), 1), Rect::new(0, 5, 4, 3));
}

#[test]
fn renders_the_account_on_the_second_line() {
    let mut rows = entries();
    rows[0].details.account = Some("work".into());
    let t = render_sized(&shown(Sidebar::SideBySide, rows), W, TALL.height);
    let text: Vec<String> = (0..TALL.height).map(|y| row_text(&t, Rect::new(0, y, 32, 1))).collect();
    assert!(text.iter().any(|line| line.contains("claude · ") && line.contains("work · 23%")), "{text:#?}");
    insta::assert_snapshot!(t.backend());
}

fn close_symbol(t: &Terminal<TestBackend>, close: Rect) -> (String, Color) {
    let cell = &t.backend().buffer()[(close.x + close.width / 2, close.y + close.height / 2)];
    (cell.symbol().to_string(), cell.fg)
}

fn hovering(row: Rect) -> View<'static> {
    View { hover: Some(Position::new(row.x + 4, row.y)), ..shown(Sidebar::ProjectsOnTop, entries()) }
}

#[test]
fn the_close_button_shows_on_hover_in_wide_mode() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let close = agent_close(row, a.pitch);
    let still = render_sized(&shown(Sidebar::ProjectsOnTop, entries()), W, TALL.height);
    let near = render_sized(&hovering(row), W, TALL.height);
    let muted = shown(Sidebar::ProjectsOnTop, Vec::new()).muted;
    let on = View { hover: Some(close.as_position()), ..shown(Sidebar::ProjectsOnTop, entries()) };
    let lit = render_sized(&on, W, TALL.height);
    assert_eq!(
        (close_symbol(&still, close).0, close_symbol(&near, close), close_symbol(&lit, close)),
        (" ".into(), ("×".into(), muted), ("×".into(), Color::Red))
    );
}

#[test]
fn the_close_button_always_shows_dimmed_in_compact_mode() {
    let small = full_layout(
        SMALL,
        Widths::default(),
        Screen { sidebar: Sidebar::ProjectsOnTop, agents: true, ..Screen::default() },
    );
    let a = small.shown(Some(Nav::Agents));
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, entries()) };
    let t = render_sized(&v, SMALL.width, SMALL.height);
    assert_eq!(
        (a.pitch, agent_close(row, a.pitch).width, close_symbol(&t, agent_close(row, a.pitch))),
        (3, COMPACT_CLOSE_WIDTH, ("×".into(), shown(Sidebar::ProjectsOnTop, Vec::new()).muted))
    );
}

#[test]
fn a_narrow_row_has_no_close_button() {
    let r = Rect::new(0, 0, MIN_MENU_ROW_WIDTH - 1, 2);
    let mut t = Terminal::new(TestBackend::new(r.width, 2)).expect("test backend");
    let v = View { hover: Some(Position::new(2, 0)), ..shown(Sidebar::ProjectsOnTop, Vec::new()) };
    t.draw(|f| draw_agent(f, &v, r, 1, &entries()[0])).expect("draw");
    assert_eq!((agent_close(r, 1), row_text(&t, r).contains('×')), (Rect::default(), false));
}

#[test]
fn hover_does_not_move_the_row_text() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let close = agent_close(row, a.pitch);
    let still = render_sized(&shown(Sidebar::ProjectsOnTop, entries()), W, TALL.height);
    let near = render_sized(&hovering(row), W, TALL.height);
    let text = |t: &Terminal<TestBackend>| -> Vec<String> {
        (row.y..row.bottom())
            .map(|y| {
                (row.x..row.right())
                    .filter(|x| !(close.contains(Position::new(*x, y))))
                    .map(|x| t.backend().buffer()[(x, y)].symbol().to_string())
                    .collect()
            })
            .collect()
    };
    assert_eq!(text(&still), text(&near));
}

#[test]
fn tags_fit_in_what_the_close_button_leaves() {
    let mut e = agent(Status::Working, "claude", "web-shop", Some("fix"), Details::default());
    e.fold = Some(true);
    e.hidden = 3;
    let r = Rect::new(0, 0, 24, 2);
    let mut t = Terminal::new(TestBackend::new(r.width, 2)).expect("test backend");
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    t.draw(|f| draw_agent(f, &v, r, 1, &e)).expect("draw");
    let close = agent_close(r, 1);
    let line = row_text(&t, Rect { height: 1, ..r });
    let end = line.contains("+3").then(|| line.split("+3").next().map_or(0, |before| before.chars().count()) + 2);
    assert!(end.is_some_and(|end| end < usize::from(close.x)), "{line:?} {close:?}");
}

fn vps(dim: bool, seen: Option<&str>) -> MachineTag {
    MachineTag { icon: "☁".into(), name: "vps".into(), dim, seen: seen.map(String::from) }
}

fn there(entry: AgentEntry, machine: MachineTag) -> AgentEntry {
    AgentEntry { machine: Some(machine), ..entry }
}

fn machine_family(machine: &MachineTag) -> Vec<AgentEntry> {
    let local = agent(Status::Idle, "claude", "cornercase", Some("main"), details("Opus 5.5", Some(12)));
    let parent = agent(Status::Waiting, "claude", "web-shop", Some("fix/empty-address"), details("Opus 5.5", Some(23)));
    let kid = child(agent(Status::Working, "codex", "web-shop", None, details("gpt-5.5", Some(41))), 1, true, &[]);
    vec![local, there(folding(parent, false, 0, None), machine.clone()), there(kid, machine.clone())]
}

fn spinning(v: View<'static>) -> View<'static> {
    View { spin: Some(3), ..v }
}

#[test]
fn renders_a_linked_machine_s_agents() {
    let v = spinning(roomy(Widths::default().projects, machine_family(&vps(false, Some("2 min")))));
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_fallen_machine_s_agents() {
    let v = spinning(roomy(Widths::default().projects, machine_family(&vps(true, Some("2 min")))));
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_machine_s_agents_in_a_narrow_column() {
    let v = roomy(MIN_COLUMN_WIDTH + 2, machine_family(&vps(false, None)));
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[test]
fn renders_a_collapsed_machine_row() {
    let parent = agent(Status::Idle, "claude", "web-shop", Some("fix/empty-address"), Details::default());
    let rows = vec![there(folding(parent, true, 3, Some(Status::Waiting)), vps(false, None))];
    insta::assert_snapshot!(render_sized(&roomy(Widths::default().projects, rows), W, ROOMY).backend());
}

fn second_line(width: u16, entry: &AgentEntry) -> String {
    row_text(&drawn(entry, width), Rect::new(0, 1, width, 1)).trim().to_string()
}

#[rstest]
#[case::linked(vps(false, Some("2 min")), "claude · Opus 5.5 · 23%")]
#[case::seen(vps(true, Some("2 min")), "waiting · seen 2 min ago")]
#[case::never_seen(vps(true, None), "waiting")]
fn a_fallen_machine_s_row_says_when_it_was_seen(#[case] machine: MachineTag, #[case] expected: &str) {
    let entry = agent(Status::Waiting, "claude", "web-shop", None, details("Opus 5.5", Some(23)));
    assert_eq!(second_line(40, &there(entry, machine)), expected);
}

#[rstest]
#[case::local(None, false)]
#[case::linked(Some(vps(false, None)), false)]
#[case::fallen(Some(vps(true, None)), true)]
fn only_a_fallen_machine_s_row_is_dimmed(#[case] machine: Option<MachineTag>, #[case] dimmed: bool) {
    let entry = AgentEntry { machine, ..agent(Status::Working, "claude", "api", None, Details::default()) };
    let t = drawn(&entry, 40);
    let cells = [(2, 0), (20, 1)].map(|at| t.backend().buffer()[at].modifier.contains(Modifier::DIM));
    assert_eq!(cells, [dimmed; 2]);
}

#[rstest]
#[case::linked(false, "⠸")]
#[case::fallen(true, "⠋")]
fn a_fallen_machine_s_spinner_stands_still(#[case] dim: bool, #[case] glyph: &str) {
    let entry = there(agent(Status::Working, "claude", "api", None, Details::default()), vps(dim, None));
    let r = Rect::new(0, 0, 40, 2);
    let mut t = Terminal::new(TestBackend::new(r.width, 2)).expect("test backend");
    let v = spinning(shown(Sidebar::ProjectsOnTop, Vec::new()));
    t.draw(|f| draw_agent(f, &v, r, 1, &entry)).expect("draw");
    assert_eq!(t.backend().buffer()[(2, 0)].symbol(), glyph);
}

#[rstest]
#[case::whole(40, "◐ web-shop › fix/empty-address  ☁ vps")]
#[case::workspace_dropped(22, "◐ web-shop    ☁ vps")]
#[case::place_cut(17, "◐ web-s… ☁ vps")]
#[case::label_cut(14, "◐ web… ☁ v…")]
fn a_narrow_machine_row_cuts_its_place_before_its_label(#[case] width: u16, #[case] expected: &str) {
    let entry = agent(Status::Working, "claude", "web-shop", Some("fix/empty-address"), Details::default());
    assert_eq!(first_line(width, &there(entry, vps(false, None))), expected);
}

#[rstest]
#[case::whole(36, "▸○ web-shop › fix/empt… ! +4 ☁ vps")]
#[case::count_dropped(17, "▸○ web… ! ☁ vps")]
#[case::label_dropped(12, "▸○ web-… !")]
fn a_collapsed_machine_row_drops_its_count_then_its_label(#[case] width: u16, #[case] expected: &str) {
    let parent = agent(Status::Idle, "claude", "web-shop", Some("fix/empty-address"), Details::default());
    let entry = there(folding(parent, true, 4, Some(Status::Waiting)), vps(false, None));
    assert_eq!(first_line(width, &entry), expected);
}

fn machine_rows() -> Vec<AgentEntry> {
    entries().into_iter().map(|entry| there(entry, vps(false, None))).collect()
}

#[test]
fn a_hovered_machine_row_has_no_close_button() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let close = agent_close(row, a.pitch);
    let on = View { hover: Some(close.as_position()), ..shown(Sidebar::ProjectsOnTop, machine_rows()) };
    let t = render_sized(&on, W, TALL.height);
    assert_eq!((close.is_empty(), close_symbol(&t, close).0), (false, " ".to_string()));
}

#[test]
fn a_machine_row_has_no_close_button_in_compact_mode() {
    let small = full_layout(
        SMALL,
        Widths::default(),
        Screen { sidebar: Sidebar::ProjectsOnTop, agents: true, ..Screen::default() },
    );
    let a = small.shown(Some(Nav::Agents));
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let v = View { nav: Some(Nav::Agents), ..shown(Sidebar::ProjectsOnTop, machine_rows()) };
    let t = render_sized(&v, SMALL.width, SMALL.height);
    assert_eq!(close_symbol(&t, agent_close(row, a.pitch)).0, " ");
}

fn mac() -> MachineTag {
    MachineTag { icon: "▭".into(), name: "mac".into(), dim: false, seen: None }
}

fn here(entry: AgentEntry) -> AgentEntry {
    AgentEntry { here: Some(mac()), ..entry }
}

#[test]
fn renders_this_computer_s_agents_beside_a_machine_s() {
    let mut rows = machine_family(&vps(false, None));
    rows[0] = here(rows[0].clone());
    let v = spinning(roomy(Widths::default().projects, rows));
    insta::assert_snapshot!(render_sized(&v, W, ROOMY).backend());
}

#[rstest]
#[case::whole(40, "◐ web-shop › fix/empty-address  ▭ mac")]
#[case::workspace_dropped(22, "◐ web-shop    ▭ mac")]
#[case::label_cut(14, "◐ web… ▭ m…")]
fn this_computer_s_tag_drops_like_a_machine_s(#[case] width: u16, #[case] expected: &str) {
    let entry = agent(Status::Working, "claude", "web-shop", Some("fix/empty-address"), Details::default());
    assert_eq!(first_line(width, &here(entry)), expected);
}

#[test]
fn this_computer_s_collapsed_row_drops_its_count_before_its_tag() {
    let parent = agent(Status::Idle, "claude", "web-shop", Some("fix/empty-address"), Details::default());
    let entry = here(folding(parent, true, 4, Some(Status::Waiting)));
    assert_eq!(first_line(36, &entry), "▸○ web-shop › fix/empt… ! +4 ▭ mac");
    assert_eq!(first_line(17, &entry), "▸○ web… ! ▭ mac");
    assert_eq!(first_line(12, &entry), "▸○ web-… !");
}

#[test]
fn this_computer_s_tag_keeps_the_close_button_and_the_colours() {
    let a = with_agents(Sidebar::ProjectsOnTop);
    let row = agent_row(a.agents_list, a.pitch, 3, 0, 0);
    let close = agent_close(row, a.pitch);
    let rows: Vec<AgentEntry> = entries().into_iter().map(here).collect();
    let on = View { hover: Some(Position::new(row.x + 4, row.y)), ..shown(Sidebar::ProjectsOnTop, rows) };
    let t = render_sized(&on, W, TALL.height);
    assert_eq!(close_symbol(&t, close).0, "×");
    assert!(row_text(&t, row).contains("▭ mac"), "{}", row_text(&t, row));
    let dimmed = (0..row.width).any(|x| t.backend().buffer()[(row.x + x, row.y)].modifier.contains(Modifier::DIM));
    assert!(!dimmed);
}

#[rstest]
#[case::wide(40, "claude · by prs · Opus 5.5 · 23%")]
#[case::the_model_goes_first(30, "claude · by prs · 23%")]
fn an_agent_started_by_a_bot_says_by_its_name(#[case] width: u16, #[case] expected: &str) {
    let r = Rect::new(0, 0, width, 2);
    let mut t = Terminal::new(TestBackend::new(width, 2)).expect("test backend");
    let v = shown(Sidebar::ProjectsOnTop, Vec::new());
    let entry = agent(
        Status::Working,
        "claude",
        "cornercase",
        None,
        Details { by: Some("prs".into()), ..details("Opus 5.5", Some(23)) },
    );
    t.draw(|f| draw_agent(f, &v, r, 1, &entry)).expect("draw");
    assert_eq!(row_text(&t, Rect { y: 1, height: 1, ..r }).trim(), expected);
}

#[test]
fn a_sleeping_agents_row_shows_the_moon() {
    let asleep = Details { asleep: true, ..details("Opus 5.5", Some(23)) };
    let v = shown(Sidebar::ProjectsOnTop, vec![agent(Status::Idle, "claude", "cornercase", None, asleep)]);
    let t = render_sized(&v, W, TALL.height);
    let text: String = t.backend().buffer().content().iter().map(ratatui::buffer::Cell::symbol).collect();

    assert!(text.contains("☾"));
}
