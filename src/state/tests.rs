use std::time::Instant;

use super::*;
use crate::persist::{self, SETTLE, Saver};
use crate::test_util::TempDir;

fn project(dir: &str) -> ProjectState {
    let workspace = WorkspaceState::plain(PathBuf::from(dir), vec![Some(PathBuf::from(dir))], 0);
    ProjectState {
        path: PathBuf::from(dir),
        name: None,
        group: None,
        workspaces: vec![workspace],
        active: 0,
        collapsed: false,
    }
}

fn folded(mut state: State) -> State {
    let active = state.active;
    state.projects.iter_mut().enumerate().for_each(|(i, p)| p.collapsed = i != active);
    state
}

fn state(dirs: &[&str]) -> State {
    State {
        version: VERSION,
        groups: Vec::new(),
        projects: dirs.iter().map(|d| project(d)).collect(),
        active: 0,
        widths: None,
        issues: None,
        changes: None,
        todo: false,
        files: false,
        flow: false,
        collapsed_sections: Vec::new(),
    }
}

mod file {
    use super::*;
    use crate::issues::Who;
    use crate::project::split::Dir;

    fn bare_pane() -> PaneState {
        PaneState {
            cwd: None,
            parent_conversation: None,
            right_clicks: false,
            agent: None,
            done: false,
            pending: false,
            id: None,
            parent: None,
            collapsed: false,
            accounts: BTreeMap::new(),
            closed: None,
            exited_agent: None,
            bot: None,
            asleep: false,
            conversation_files: Vec::new(),
        }
    }

    fn agent_pane(cwd: &str, right_clicks: bool, agent: AgentState, done: bool) -> PaneState {
        PaneState { cwd: Some(cwd.into()), right_clicks, agent: Some(agent), done, pending: !done, ..bare_pane() }
    }

    fn loose_project() -> ProjectState {
        ProjectState {
            path: "projects/loose".into(),
            name: Some("Notes".into()),
            group: None,
            workspaces: vec![WorkspaceState {
                path: "projects/loose".into(),
                name: Some("planning".into()),
                worktree: false,
                tabs: vec![TabState { name: Some("notes".into()), panes: vec![bare_pane()], active: 0, layout: None }],
                active: 0,
                base: Some("main".into()),
                collapsed: true,
                run: None,
                role_worktrees: Vec::new(),
                run_dirs: Vec::new(),
                closed: None,
                discord_post: None,
            }],
            active: 0,
            collapsed: false,
        }
    }

    fn shop_tab() -> TabState {
        let plan = AgentState {
            kind: "claude".into(),
            conversation: "conversation-plan".into(),
            mode: Some("plan".into()),
            account: None,
        };
        let default =
            AgentState { kind: "codex".into(), conversation: "conversation-default".into(), mode: None, account: None };
        TabState {
            name: Some("agent and shell".into()),
            panes: vec![
                agent_pane("worktrees/returns", true, plan, false),
                agent_pane("worktrees/returns/src", false, default, true),
            ],
            active: 1,
            layout: Some(Node::Split {
                dir: Dir::Right,
                ratio: 0.375,
                first: Box::new(Node::Leaf(0)),
                second: Box::new(Node::Leaf(1)),
            }),
        }
    }

    fn shop_project() -> ProjectState {
        ProjectState {
            path: "projects/shop".into(),
            name: Some("Shop".into()),
            group: Some(0),
            workspaces: vec![WorkspaceState {
                path: "worktrees/returns".into(),
                name: Some("returns".into()),
                worktree: true,
                tabs: vec![shop_tab()],
                active: 0,
                base: None,
                collapsed: false,
                run: None,
                role_worktrees: Vec::new(),
                run_dirs: Vec::new(),
                closed: None,
                discord_post: None,
            }],
            active: 0,
            collapsed: true,
        }
    }

    fn people() -> People {
        People {
            github: [Who::Me, Who::Person("ana".into())],
            gitlab: [Who::Person("luis".into()), Who::Me],
            shortcut: [Who::User { id: "u-1".into(), name: "Bo".into() }, Who::Anyone],
            linear: [Who::Anyone, Who::Me],
            jira: [Who::Person("zoe".into()), Who::Anyone],
            plane: [Who::Anyone, Who::User { id: "u-2".into(), name: "Kai".into() }],
            asana: [Who::Anyone, Who::Anyone],
        }
    }

    #[test]
    fn version_five_matches_the_saved_format() {
        let expected = State {
            version: 5,
            groups: vec![
                GroupEntry { name: "work".into(), icon: '●', colour: 99, collapsed: false },
                GroupEntry { name: "archive".into(), icon: '◆', colour: 33, collapsed: true },
            ],
            projects: vec![loose_project(), shop_project()],
            active: 1,
            widths: Some(Widths { projects: 35, workspaces: 24, changes: Some(42), stack: Some(11), agents: Some(7) }),
            issues: Some(IssuesState { tab: Some("shortcut".into()), closed: true, people: people() }),
            changes: Some(ChangesState { open: true, mode: Mode::All, scope: Some(Scope::Every) }),
            todo: true,
            files: true,
            flow: false,
            collapsed_sections: Vec::new(),
        };
        let fixture = crate::test_util::fixture!("session/v5.json");
        round_trip(fixture, &expected);
    }

    fn round_trip(fixture: &str, expected: &State) {
        let dir = TempDir::new();
        let path = dir.path().join("session.json");
        std::fs::write(&path, fixture).expect("write the session fixture");

        assert_eq!(load(&path).as_ref(), Some(expected));

        persist::save(&path, expected).expect("save the session");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read the saved session"),
            fixture.strip_suffix('\n').expect("fixture newline")
        );
    }

    #[test]
    fn parents_and_folds_round_trip_through_their_own_fixture() {
        let mut saved = state(&["projects/team"]);
        let pane = |id, parent| PaneState {
            id,
            parent,
            collapsed: id == Some(4),
            ..PaneState::at(Some("projects/team".into()))
        };
        saved.projects[0].workspaces[0].tabs = [pane(Some(4), None), pane(Some(7), Some(4)), pane(None, Some(7))]
            .into_iter()
            .map(|pane| TabState { name: None, panes: vec![pane], active: 0, layout: None })
            .collect();
        let fixture = crate::test_util::fixture!("session/parents.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn a_parent_saved_with_its_conversation_round_trips_through_its_own_fixture() {
        let mut saved = state(&["projects/team"]);
        let agent = AgentState { kind: "claude".into(), conversation: "s1".into(), mode: None, account: None };
        let parent = PaneState { id: Some(4), agent: Some(agent), ..PaneState::at(Some("projects/team".into())) };
        let child = PaneState {
            parent: Some(4),
            parent_conversation: Some(Conversation { kind: "claude".into(), conversation: "s1".into() }),
            ..PaneState::at(Some("projects/team".into()))
        };
        saved.projects[0].workspaces[0].tabs = [parent, child]
            .into_iter()
            .map(|pane| TabState { name: None, panes: vec![pane], active: 0, layout: None })
            .collect();
        let fixture = crate::test_util::fixture!("session/parent_conversation.json");
        round_trip(fixture, &saved);
    }

    fn closed_state() -> State {
        let mut saved = state(&["projects/team"]);
        let agent =
            AgentState { kind: "claude".into(), conversation: "s1".into(), mode: Some("plan".into()), account: None };
        let pane = |id: u64, parent: Option<u64>| PaneState {
            id: Some(id),
            parent,
            ..PaneState::at(Some("projects/team".into()))
        };
        let coder = PaneState {
            agent: Some(agent),
            closed: Some(ClosedAgent { kind: "claude".into(), mode: Some("plan".into()), cut: true }),
            ..pane(4, Some(3))
        };
        let fresh = PaneState {
            closed: Some(ClosedAgent { kind: "opencode".into(), mode: None, cut: false }),
            ..pane(5, None)
        };
        let tab = |panes| TabState { name: None, panes, active: 0, layout: None };
        saved.projects[0].workspaces[0].closed = Some(ClosedState {
            tabs: vec![tab(vec![coder]), tab(vec![fresh, pane(6, Some(5))])],
            run: Some(RunState {
                flow: Flow::default(),
                task: "fix the login".into(),
                members: vec![SeatState { role: "coder".into(), tab: 0, pane: 0 }],
                stage: Some(0),
                rounds: vec![1],
                dir: Some("2026-10-21-fix".into()),
                ended: None,
                close_when_merged: false,
                free_builds: false,
                exits_told: Vec::new(),
                personas: BTreeMap::new(),
            }),
        });
        saved
    }

    #[test]
    fn closed_agents_round_trip_through_their_own_fixture() {
        let fixture = crate::test_util::fixture!("session/closed.json");
        round_trip(fixture, &closed_state());
    }

    #[test]
    fn a_run_that_closes_when_merged_round_trips_and_others_write_no_key() {
        let mut saved = closed_state();
        let text = serde_json::to_string(&saved).expect("json");
        assert!(!text.contains("close_when_merged"));
        assert!(!text.contains("free_builds"));
        if let Some(run) = saved.projects[0].workspaces[0].closed.as_mut().and_then(|closed| closed.run.as_mut()) {
            run.close_when_merged = true;
            run.free_builds = true;
        }
        let text = serde_json::to_string(&saved).expect("json");
        assert!(text.contains("\"close_when_merged\":true"));
        assert!(text.contains("\"free_builds\":true"));
        assert_eq!(serde_json::from_str::<State>(&text).expect("a session"), saved);
    }

    #[test]
    fn a_run_keeps_the_exits_it_told_in_the_session() {
        let mut saved = closed_state();
        assert!(!serde_json::to_string(&saved).expect("json").contains("exits_told"));
        if let Some(run) = saved.projects[0].workspaces[0].closed.as_mut().and_then(|closed| closed.run.as_mut()) {
            run.exits_told = vec!["coder".into()];
        }
        let text = serde_json::to_string(&saved).expect("json");
        assert!(text.contains("\"exits_told\":[\"coder\"]"));
        assert_eq!(serde_json::from_str::<State>(&text).expect("a session"), saved);
        let mut run = Run::new(1, Flow::default(), "fix".into());
        run.exits_told = vec!["coder".into()];
        assert_eq!(RunState::seated(&run, Vec::new()).exits_told, ["coder"]);
    }

    #[test]
    fn a_saved_run_copies_the_opt_in_from_its_run() {
        let mut run = Run::new(1, Flow::default(), "fix".into());
        assert!(!RunState::seated(&run, Vec::new()).close_when_merged);
        run.close_when_merged = true;
        assert!(RunState::seated(&run, Vec::new()).close_when_merged);
        assert!(!RunState::seated(&run, Vec::new()).free_builds);
        run.free_builds = true;
        assert!(RunState::seated(&run, Vec::new()).free_builds);
    }

    #[test]
    fn a_session_without_closed_agents_writes_no_closed_key() {
        let text = serde_json::to_string(&state(&["projects/team"])).expect("json");

        assert!(!text.contains("closed"));
    }

    #[test]
    fn a_workspaces_discord_post_round_trips_through_its_own_fixture() {
        let mut saved = state(&["projects/team"]);
        saved.projects[0].workspaces[0].discord_post = Some(DiscordPost { channel: 800, thread: 900, archived: false });
        let fixture = crate::test_util::fixture!("session/discord_post.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn a_workspace_without_a_discord_post_writes_no_key() {
        let text = serde_json::to_string(&state(&["projects/team"])).expect("json");

        assert!(!text.contains("discord_post"));
    }

    #[test]
    fn an_exited_agent_round_trips_through_its_own_fixture() {
        let mut saved = state(&["projects/team"]);
        let agent = AgentState { kind: "claude".into(), conversation: "s1".into(), mode: None, account: None };
        saved.projects[0].workspaces[0].tabs[0].panes =
            vec![PaneState { exited_agent: Some(agent), ..PaneState::at(Some("projects/team".into())) }];
        let fixture = crate::test_util::fixture!("session/exited_agent.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn a_pane_bot_is_saved_and_read_back() {
        let mut saved = state(&["projects/team"]);
        saved.projects[0].workspaces[0].tabs[0].panes =
            vec![PaneState { bot: Some("prs".into()), ..PaneState::at(Some("projects/team".into())) }];
        let fixture = crate::test_util::fixture!("session/bot.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn a_session_without_bots_writes_the_same_bytes() {
        let text = serde_json::to_string(&state(&["projects/team"])).expect("json");

        assert!(!text.contains("\"bot\""));
    }

    #[test]
    fn a_pane_without_an_exited_agent_writes_no_key() {
        let text = serde_json::to_string(&state(&["projects/team"])).expect("json");

        assert!(!text.contains("exited_agent"));
    }

    #[test]
    fn accounts_round_trip_through_their_own_fixture() {
        let mut saved = state(&["projects/team"]);
        let agent =
            AgentState { kind: "claude".into(), conversation: "s1".into(), mode: None, account: Some("work".into()) };
        let accounts = [("claude".to_string(), "work".to_string()), ("codex".to_string(), "home".to_string())];
        saved.projects[0].workspaces[0].tabs[0].panes = vec![PaneState {
            agent: Some(agent),
            accounts: accounts.into_iter().collect(),
            ..PaneState::at(Some("projects/team".into()))
        }];
        let fixture = crate::test_util::fixture!("session/accounts.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn collapsed_sections_round_trip_through_their_own_fixture() {
        let saved = State { collapsed_sections: vec![Section::Projects, Section::Agents], ..state(&["projects/team"]) };
        let fixture = crate::test_util::fixture!("session/sections.json");
        round_trip(fixture, &saved);
    }

    #[test]
    fn a_session_without_folded_sections_writes_no_key() {
        let text = serde_json::to_string(&state(&["projects/team"])).expect("json");

        assert!(!text.contains("collapsed_sections"));
    }

    #[test]
    fn round_trips() {
        let tmp = TempDir::new();
        let path = tmp.path().join("nested").join("session.json");

        persist::save(&path, &state(&["/a", "/b"])).expect("save");

        assert_eq!(load(&path), Some(state(&["/a", "/b"])));
    }

    #[rstest::rstest]
    #[case::column_widths(Widths { projects: 40, workspaces: 20, ..Widths::default() })]
    #[case::stacked_line(Widths { stack: Some(12), ..Widths::default() })]
    fn round_trips_the_widths(#[case] widths: Widths) {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let saved = State { widths: Some(widths), ..state(&["/a"]) };

        persist::save(&path, &saved).expect("save");

        assert_eq!(load(&path), Some(saved));
    }

    #[test]
    fn files_without_widths_load_with_none() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        std::fs::write(&path, r#"{"version":3,"projects":[],"active":0}"#).expect("write");

        assert_eq!(load(&path).expect("load").widths, None);
    }

    #[test]
    fn a_session_saved_with_the_fold_of_the_old_bots_section_still_loads() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let text = r#"{"version":5,"projects":[],"active":0,"todo":true,"bots_collapsed":true}"#;
        std::fs::write(&path, text).expect("write");

        assert!(load(&path).expect("load").todo);
    }

    #[test]
    fn widths_saved_before_the_line_load_without_it() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let text = r#"{"version":4,"projects":[],"active":0,"widths":{"projects":40,"workspaces":20}}"#;
        std::fs::write(&path, text).expect("write");

        let widths = load(&path).expect("load").widths;

        assert_eq!(widths, Some(Widths { projects: 40, workspaces: 20, ..Widths::default() }));
    }

    #[test]
    fn round_trips_names_worktrees_and_tabs() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let mut saved = state(&["/a"]);
        saved.projects[0].name = Some("api".into());
        let mut workspace = WorkspaceState::plain("/wt".into(), vec![Some("/wt".into()), None], 1);
        workspace.name = Some("login".into());
        workspace.worktree = true;
        workspace.tabs[0].name = Some("server".into());
        saved.projects[0].workspaces.push(workspace);

        persist::save(&path, &saved).expect("save");

        assert_eq!(load(&path), Some(saved));
    }

    #[test]
    fn round_trips_the_conversation_of_an_agent_pane() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let mut saved = state(&["/a"]);
        let agent = AgentState {
            kind: "claude".into(),
            conversation: "4f2c-91".into(),
            mode: Some("plan".into()),
            account: None,
        };
        saved.projects[0].workspaces[0].tabs[0].panes[0].agent = Some(agent);

        persist::save(&path, &saved).expect("save");

        assert_eq!(load(&path), Some(saved));
    }

    #[test]
    fn round_trips_groups() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let mut saved = state(&["/a", "/b"]);
        saved.groups = vec![
            GroupEntry { name: "work".into(), icon: '●', colour: 4, collapsed: false },
            GroupEntry { name: "oss".into(), icon: '★', colour: 99, collapsed: true },
        ];
        saved.projects[1].group = Some(1);

        persist::save(&path, &saved).expect("save");

        assert_eq!(load(&path), Some(saved));
    }

    #[test]
    fn round_trips_what_is_folded() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let mut saved = state(&["/a", "/b"]);
        saved.projects[1].collapsed = true;
        saved.projects[0].workspaces[0].collapsed = true;

        persist::save(&path, &saved).expect("save");

        assert_eq!(load(&path), Some(saved));
    }

    #[test]
    fn version_4_files_open_with_only_the_active_project_unfolded() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let v4 = r#"{"version":4,"projects":[{"path":"/a","workspaces":[{"path":"/a","tabs":[{"panes":[{"cwd":"/a"}]}]}]},
                {"path":"/b","workspaces":[{"path":"/b","tabs":[{"panes":[{"cwd":"/b"}]}]}]}],"active":1}"#;
        std::fs::write(&path, v4).expect("write");

        let collapsed: Vec<bool> = load(&path).expect("load").projects.iter().map(|p| p.collapsed).collect();

        assert_eq!(collapsed, [true, false]);
    }

    #[test]
    fn version_3_files_load_with_every_project_ungrouped() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let v3 = r#"{"version":3,"projects":[{"path":"/a","workspaces":[{"path":"/a","tabs":[{"panes":[{"cwd":"/a"}]}]}]},
                {"path":"/b","workspaces":[{"path":"/b","tabs":[{"panes":[{"cwd":"/b"}]}]}]}],"active":1}"#;
        std::fs::write(&path, v3).expect("write");

        assert_eq!(load(&path), Some(folded(State { active: 1, ..state(&["/a", "/b"]) })));
    }

    #[test]
    fn version_2_files_become_one_project_per_workspace() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let v2 = r#"{"version":2,"workspaces":[{"path":"/a","terminals":[{"cwd":"/a"}]},
                {"path":"/b","name":"api","terminals":[{"cwd":"/b"},{"cwd":"/b/src"}],"active":1}],"active":1}"#;
        std::fs::write(&path, v2).expect("write");

        let mut expected = state(&["/a", "/b"]);
        expected.projects[1].name = Some("api".into());
        expected.projects[1].workspaces[0] =
            WorkspaceState::plain("/b".into(), vec![Some("/b".into()), Some("/b/src".into())], 1);
        expected.active = 1;
        assert_eq!(load(&path), Some(folded(expected)));
    }

    #[test]
    fn version_1_files_become_one_project_per_terminal() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let v1 = r#"{"version":1,"terminals":[{"cwd":"/a"},{"cwd":null},{"cwd":"/b","name":"api"}],"active":2}"#;
        std::fs::write(&path, v1).expect("write");

        let mut expected = state(&["/a", "/b"]);
        expected.projects[1].name = Some("api".into());
        expected.active = 1;
        assert_eq!(load(&path), Some(folded(expected)));
    }

    #[test]
    fn missing_file_loads_nothing() {
        let tmp = TempDir::new();
        assert_eq!(load(&tmp.path().join("session.json")), None);
    }

    #[test]
    fn corrupt_file_loads_nothing() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        std::fs::write(&path, "{ not json").expect("write");

        assert_eq!(load(&path), None);
    }

    #[test]
    fn other_versions_load_nothing() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        persist::save(&path, &State { version: VERSION + 1, ..state(&["/a"]) }).expect("save");

        assert_eq!(load(&path), None);
    }
}

mod saver {
    use super::*;

    fn saver(tmp: &TempDir) -> (Saver<State>, PathBuf) {
        let path = tmp.path().join("session.json");
        (Saver::new(path.clone(), None), path)
    }

    #[test]
    fn waits_for_the_state_to_settle() {
        let tmp = TempDir::new();
        let (mut saver, path) = saver(&tmp);
        let t0 = Instant::now();

        saver.observe(state(&["/a"]), t0).expect("observe");
        saver.observe(state(&["/a"]), t0 + SETTLE / 2).expect("observe");

        assert_eq!(load(&path), None);
    }

    #[test]
    fn saves_a_settled_state() {
        let tmp = TempDir::new();
        let (mut saver, path) = saver(&tmp);
        let t0 = Instant::now();

        let first = saver.observe(state(&["/a"]), t0).expect("observe");
        let settled = saver.observe(state(&["/a"]), t0 + SETTLE).expect("observe");

        assert_eq!((first, settled), (false, true));
        assert_eq!(load(&path), Some(state(&["/a"])));
    }

    #[test]
    fn a_change_restarts_the_wait() {
        let tmp = TempDir::new();
        let (mut saver, path) = saver(&tmp);
        let t0 = Instant::now();

        saver.observe(state(&["/a"]), t0).expect("observe");
        saver.observe(state(&[]), t0 + SETTLE / 2).expect("observe");
        saver.observe(state(&[]), t0 + SETTLE).expect("observe");

        assert_eq!(load(&path), None);
    }

    #[test]
    fn does_not_rewrite_an_unchanged_state() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        let mut saver = Saver::new(path.clone(), Some(state(&["/a"])));
        let t0 = Instant::now();

        saver.observe(state(&["/a"]), t0).expect("observe");
        saver.observe(state(&["/a"]), t0 + SETTLE).expect("observe");

        assert!(!path.exists());
    }

    #[test]
    fn flushing_saves_a_state_that_has_not_settled_yet() {
        let tmp = TempDir::new();
        let (mut saver, path) = saver(&tmp);

        saver.observe(state(&["/a"]), Instant::now()).expect("observe");
        saver.flush().expect("flush");

        assert_eq!(load(&path), Some(state(&["/a"])));
    }
}

mod mapping {
    use super::*;
    #[cfg(unix)]
    use crate::project::split::Dir;
    #[cfg(unix)]
    use crate::test_util::spawn_term;

    #[cfg(unix)]
    fn split_tab() -> Tab {
        let mut tab = Tab::new(5, Some("dev".into()), spawn_term(6, &[], None).0);
        tab.split(6, Dir::Right, spawn_term(7, &[], None).0, true);
        tab.active = 1;
        tab.right_clicks = vec![7];
        tab
    }

    #[cfg(unix)]
    fn saved_tab(panes: usize, active: usize) -> TabState {
        let pane = PaneState {
            cwd: None,
            parent_conversation: None,
            right_clicks: false,
            agent: None,
            done: false,
            pending: false,
            id: None,
            parent: None,
            collapsed: false,
            accounts: BTreeMap::new(),
            closed: None,
            exited_agent: None,
            bot: None,
            asleep: false,
            conversation_files: Vec::new(),
        };
        TabState { name: None, panes: vec![pane; panes], active, layout: None }
    }

    #[cfg(unix)]
    #[test]
    fn a_tab_comes_back_with_its_layout_active_pane_and_right_clicks() {
        let tab = split_tab();
        let saved = TabState::of(&tab, &HashSet::new());
        assert_eq!(saved.layout, tab.layout_by_index());
        let panes = vec![spawn_term(16, &[], None).0, spawn_term(17, &[], None).0];
        let back = saved.restore(15, panes);
        assert_eq!((back.id, back.name.as_deref(), back.active), (15, Some("dev"), 1));
        assert_eq!(
            back.layout,
            Node::Split {
                dir: Dir::Right,
                ratio: 0.5,
                first: Box::new(Node::Leaf(16)),
                second: Box::new(Node::Leaf(17))
            }
        );
        assert_eq!(back.right_clicks, [17]);
    }

    #[cfg(unix)]
    #[test]
    fn a_single_pane_tab_saves_no_layout() {
        let tab = Tab::new(5, None, spawn_term(6, &[], None).0);
        assert_eq!(TabState::of(&tab, &HashSet::new()).layout, None);
    }

    #[test]
    fn a_project_keeps_its_group_position_folds_and_active_workspace() {
        let mut project = Project::new(1, "/p".into(), Some("name".into()));
        let mut first = Workspace::new(2, "/p".into(), None, false);
        first.collapsed = true;
        project.workspaces = vec![first, Workspace::new(3, "/p/w".into(), Some("w".into()), true)];
        project.active = 1;
        project.collapsed = true;
        let saved = ProjectState::of(&project, Some(2), &[], &HashSet::new());
        assert_eq!((saved.group, saved.active, saved.collapsed), (Some(2), 1, true));
        assert_eq!(saved.name.as_deref(), Some("name"));
        assert_eq!(saved.workspaces.len(), 2);
        assert!(saved.workspaces[0].collapsed);
        assert!(saved.workspaces[1].worktree);
    }

    #[test]
    fn run_folders_are_saved_by_name_and_restored_under_the_runs_folder() {
        let mut workspace = Workspace::new(1, "/p".into(), None, true);
        workspace.run_dirs = vec!["/s/runs/2026-10-17-a".into(), "/s/runs/2026-10-17-a-2".into()];
        let saved = WorkspaceState::of(&workspace, None, &HashSet::new());
        assert_eq!(saved.run_dirs, ["2026-10-17-a", "2026-10-17-a-2"]);
        let back = saved.restore(2, "/p".into(), Vec::new(), Path::new("/t/runs"));
        assert_eq!(back.run_dirs, [PathBuf::from("/t/runs/2026-10-17-a"), PathBuf::from("/t/runs/2026-10-17-a-2")]);
    }

    #[test]
    fn a_saved_folder_name_that_is_not_one_plain_folder_is_dropped() {
        let saved = WorkspaceState {
            run_dirs: vec!["../etc".into(), "/etc".into(), "a/b".into(), "..".into(), "ok".into()],
            ..WorkspaceState::plain("/p".into(), Vec::new(), 0)
        };
        let back = saved.restore(2, "/p".into(), Vec::new(), Path::new("/t/runs"));
        assert_eq!(back.run_dirs, [PathBuf::from("/t/runs/ok")]);
    }

    #[cfg(unix)]
    #[test]
    fn restoring_clamps_an_active_child_that_is_out_of_range() {
        let workspace =
            WorkspaceState { tabs: Vec::new(), active: 9, ..WorkspaceState::plain("/p".into(), Vec::new(), 9) };
        let restored = workspace.restore(
            4,
            "/p".into(),
            vec![Tab::restored(5, None, vec![spawn_term(6, &[], None).0], None)],
            Path::new("/runs"),
        );
        assert_eq!(restored.active, 0);
        let project = ProjectState::of(&Project::new(1, "/p".into(), None), None, &[], &HashSet::new());
        let project = ProjectState { active: 9, ..project };
        assert_eq!(project.restore(1, "/p".into(), Some(7), vec![restored]).active, 0);
        assert_eq!(saved_tab(2, 9).restore(8, vec![spawn_term(9, &[], None).0, spawn_term(10, &[], None).0]).active, 1);
    }

    #[test]
    fn a_restored_project_keeps_its_name_group_and_fold() {
        let mut project = Project::new(1, "/p".into(), Some("name".into()));
        project.collapsed = true;
        let saved = ProjectState::of(&project, Some(0), &[], &HashSet::new());
        let back = saved.restore(8, "/q".into(), Some(7), Vec::new());
        assert_eq!((back.id, back.group, back.collapsed), (8, Some(7), true));
        assert_eq!((back.name.as_deref(), back.path.as_path()), (Some("name"), Path::new("/q")));
    }

    #[cfg(unix)]
    #[test]
    fn a_run_is_saved_with_the_place_of_each_role_and_comes_back_from_json() {
        use crate::flows::run::{Member, Run};

        let mut workspace = Workspace::new(2, "/p/w".into(), None, true);
        workspace.tabs = vec![Tab::new(3, Some("orchestrator".into()), spawn_term(4, &[], None).0), split_tab()];
        let mut flow = crate::flows::builtin::flows(&[crate::agents::Known::Claude], None).remove(2);
        flow.notes = "notes".into();
        let mut run = Run::new(2, flow.clone(), "fix it".into());
        run.members = [("orchestrator", 4), ("coder", 7), ("reviewer", 99)]
            .into_iter()
            .map(|(role, pane)| Member { role: role.into(), pane })
            .collect();

        let saved = WorkspaceState::of(&workspace, Some(&run), &HashSet::new());

        let state = saved.run.as_ref().expect("the run");
        let seats: Vec<(&str, usize, usize)> = state.members.iter().map(|s| (s.role.as_str(), s.tab, s.pane)).collect();
        assert_eq!(seats, [("orchestrator", 0, 0), ("coder", 1, 1)]);
        assert_eq!((&state.flow, state.task.as_str()), (&flow, "fix it"));
        assert_eq!(state.role_at(1, 1).map(|role| role.name.as_str()), Some("coder"));
        assert_eq!(state.role_at(1, 0), None);
        let text = serde_json::to_string(&saved).expect("json");
        assert_eq!(serde_json::from_str::<WorkspaceState>(&text).expect("read back"), saved);
        assert_eq!(WorkspaceState::of(&workspace, None, &HashSet::new()).run, None);
    }

    #[test]
    fn a_run_keeps_its_latched_end_in_the_session() {
        use crate::flows::run::Run;

        let workspace = Workspace::new(2, "/p/w".into(), None, true);
        let flow = crate::flows::builtin::flows(&[crate::agents::Known::Claude], None).remove(0);
        let mut run = Run::new(2, flow, "fix it".into());
        let plain = serde_json::to_string(&WorkspaceState::of(&workspace, Some(&run), &HashSet::new())).expect("json");
        assert!(!plain.contains("\"ended\""));

        run.ended = Some("fix-login".into());
        let saved = WorkspaceState::of(&workspace, Some(&run), &HashSet::new());
        assert_eq!(saved.run.as_ref().and_then(|run| run.ended.as_deref()), Some("fix-login"));
        let text = serde_json::to_string(&saved).expect("json");
        assert_eq!(serde_json::from_str::<WorkspaceState>(&text).expect("read back"), saved);
    }
}

#[cfg(not(unix))]
mod on_windows {
    use super::*;

    fn session(prefix: &str) -> State {
        let at = |path: &str| PathBuf::from(format!(r"{prefix}C:\{path}"));
        let mut workspace = WorkspaceState::plain(at("repo"), vec![Some(at(r"repo\src")), None], 0);
        let tree = RoleWorktree { role: "coder".into(), path: at("repo-coder"), branch: "coder".into() };
        workspace.role_worktrees = vec![tree];
        let closed =
            TabState { name: None, panes: vec![PaneState::at(Some(at("repo-coder")))], active: 0, layout: None };
        workspace.closed = Some(ClosedState { tabs: vec![closed], run: None });
        let mut saved = state(&[r"\\?\UNC\server\share\repo"]);
        saved.projects.insert(0, ProjectState { path: at("repo"), workspaces: vec![workspace], ..project("") });
        saved
    }

    #[test]
    fn a_session_saved_with_verbatim_folders_loads_them_plain() {
        let tmp = TempDir::new();
        let path = tmp.path().join("session.json");
        persist::save(&path, &session(r"\\?\")).expect("save");
        assert!(std::fs::read_to_string(&path).expect("saved").contains(r#""\\\\?\\C:\\repo""#));

        assert_eq!(load(&path), Some(session("")));
    }
}
