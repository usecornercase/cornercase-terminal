#![cfg(unix)]

use serde_json::json;

use super::*;
use crate::agents::Known;
use crate::agents::activity::{Activity, Status};
use crate::app::flow_panel::{FRAME_EVERY, Shown};
use crate::control::{self as wire, Command};
use crate::flows::ORCHESTRATOR;
use crate::flows::builtin;
use crate::flows::progress::Edge;
use crate::flows::run::{Kind, Member, Run};
use crate::shortcuts::Group;

const CLIENT: u64 = 7;
pub(super) const TALL: Rect = Rect { x: 0, y: 0, width: 120, height: 60 };
const ROLES: [&str; 5] = [ORCHESTRATOR, "coder", "reviewer", "security", "tester"];

pub(super) fn team() -> (App, Receiver<AppEvent>, TempDir) {
    let dir = TempDir::new();
    let (mut app, rx) = app_in(dir.path(), no_config());
    let flow = builtin::flows(&Known::ALL, Some(Known::Claude)).remove(0);
    let place = (app.active, 0);
    run_in(&mut app, place, flow);
    (app, rx, dir)
}

pub(super) fn run_in(app: &mut App, (p, w): (usize, usize), flow: crate::flows::Flow) {
    let workspace = app.projects[p].workspaces[w].id;
    let mut run = Run::new(workspace, flow, "fix the login\nand the rest".into());
    for role in ROLES {
        let t = app.push_tab(workspace_at(app, p, w), AREA, Some(role.into())).expect("a tab for the role").index();
        let pane = app.projects[p].workspaces[w].tabs[t].panes[0].id;
        run.members.push(Member { role: role.into(), pane });
    }
    app.runs.push(run);
}

fn pane(app: &App, role: &str) -> u64 {
    app.runs.all()[0].pane_of(role).expect("a member")
}

fn ask(app: &mut App, caller: Option<u64>, command: Command) {
    let server = Some(wire::server_token().to_string());
    let text = serde_json::to_string(&wire::Request {
        caller,
        server,
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command,
    })
    .expect("json");
    app.request(CLIENT, &text, Some(AREA), Instant::now());
}

fn send(app: &mut App, from: &str, to: &str, text: &str) {
    let target = pane(app, to);
    app.projects.pane_by_mut(target).expect("the pane").agent.update(Some(Activity::Idle), true, Instant::now());
    let send = wire::SendText { pane: Some(pane(app, to)), text: Some(text.into()), ..wire::SendText::default() };
    ask(app, Some(pane(app, from)), Command::Send(send));
}

fn messages(app: &App) -> Vec<(String, String, Kind, Option<String>)> {
    let run = &app.runs.all()[0];
    run.messages.iter().map(|m| (m.from.clone(), m.to.clone(), m.kind, m.text.clone())).collect()
}

pub(super) fn spots(app: &mut App, text: &str) -> Vec<Position> {
    let t = render(app, TALL);
    let buf = t.backend().buffer();
    let panel = app.layout(TALL).changes;
    let width = u16::try_from(text.chars().count()).expect("short");
    let cells =
        (panel.y..panel.bottom()).flat_map(|y| (panel.x..panel.right().saturating_sub(width)).map(move |x| (x, y)));
    cells
        .filter(|&(x, y)| (x..x + width).map(|x| buf[(x, y)].symbol()).collect::<String>() == text)
        .map(|(x, y)| Position::new(x, y))
        .collect()
}

pub(super) fn spot(app: &mut App, text: &str) -> Position {
    spots(app, text).first().copied().expect("on screen")
}

mod opening {
    use super::*;

    #[test]
    fn a_workspace_without_a_run_offers_none() {
        let (mut app, _rx) = app();
        app.flow_by_key();
        assert_eq!((app.screen.side, toast(&app)), (None, Some("this workspace runs no flow")));
        app.show_flow();
        assert_eq!(app.screen.side, None);
    }

    #[test]
    fn the_keys_menu_opens_and_closes_it() {
        let (mut app, _rx, _dir) = team();
        app.config.prefix_key = "ctrl+]".into();
        let keys = |app: &mut App| {
            send_key(app, KeyCode::Char(']'), KeyModifiers::CONTROL);
            assert!(matches!(app.overlay, Some(Overlay::Keys(None))));
            send_key(app, KeyCode::Char('w'), KeyModifiers::NONE);
            assert!(matches!(app.overlay, Some(Overlay::Keys(Some(Group::Workspace)))));
            send_key(app, KeyCode::Char('f'), KeyModifiers::NONE);
        };
        keys(&mut app);
        assert_eq!((app.screen.side, app.panel_shown()), (Some(Side::Flow), true));
        keys(&mut app);
        assert_eq!(app.screen.side, None);
    }

    #[test]
    fn the_workspace_menu_shows_it() {
        let (mut app, _rx, _dir) = team();
        let (project, workspace) = (app.projects[0].id, app.runs.all()[0].workspace);
        let menu = app.target_menu(Target::Workspace(project, workspace));
        assert!(menu.contains(&MenuAction::ShowFlow(workspace)), "{menu:?}");
        app.menu_action(MenuAction::ShowFlow(workspace), Position::default(), AREA).expect("the action");
        assert_eq!(app.screen.side, Some(Side::Flow));
    }

    #[test]
    fn a_workspace_without_a_run_has_no_entry_in_its_menu() {
        let (app, _rx) = app();
        let (project, workspace) = (app.projects[0].id, app.projects[0].workspaces[0].id);
        assert!(!app.target_menu(Target::Workspace(project, workspace)).contains(&MenuAction::ShowFlow(workspace)));
    }

    #[test]
    fn the_icon_bar_has_a_slot_while_the_workspace_has_a_run() {
        let (mut app, _rx, _dir) = team();
        app.config.icon_bar = true;
        let bar = app.layout(AREA).activity;
        let slot =
            ui::activity_items(bar, app.activity_shown()).into_iter().find(|(i, _)| *i == ui::ActivityItem::Flow);
        let (_, r) = slot.expect("a flow slot");
        click(&mut app, Position::new(r.x + 1, r.y));
        assert_eq!(app.screen.side, Some(Side::Flow));
        app.runs.clear();
        assert!(!app.activity_shown().flow);
        assert!(!app.panel_shown());
    }

    #[test]
    fn esc_closes_it() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        send_key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(app.screen.side, None);
    }

    #[test]
    fn its_close_button_closes_it() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let close = ui::flow::close(app.layout(AREA).changes).as_position();
        click(&mut app, close);
        assert_eq!(app.screen.side, None);
    }

    #[test]
    fn it_names_the_flow_and_the_first_line_of_the_task() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let screen = format!("{:?}", render(&mut app, TALL).backend());
        assert!(screen.contains("Full issue") && screen.contains("fix the login"), "{screen}");
        assert!(!screen.contains("and the rest"), "{screen}");
    }
}

mod recording {
    use super::*;

    #[test]
    fn a_send_between_members_of_the_run_is_recorded_with_its_text() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        let expected = (ORCHESTRATOR.into(), "coder".into(), Kind::Send, Some("fix the login".into()));
        assert_eq!(messages(&app), vec![expected]);
        assert_eq!(app.runs.all()[0].progress.active, Some(0));
    }

    #[test]
    fn a_request_from_outside_the_run_is_not() {
        let (mut app, _rx, _dir) = team();
        let send = wire::SendText { pane: Some(pane(&app, "coder")), text: Some("hi".into()), ..Default::default() };
        ask(&mut app, None, Command::Send(send));
        assert_eq!(messages(&app), Vec::new());
    }

    #[test]
    fn a_refused_request_is_not() {
        let (mut app, _rx, _dir) = team();
        let send = wire::SendText { pane: Some(pane(&app, "coder")), ..wire::SendText::default() };
        let me = Some(pane(&app, ORCHESTRATOR));
        ask(&mut app, me, Command::Send(send));
        assert_eq!(messages(&app), Vec::new());
    }

    #[test]
    fn keys_reads_and_waits_name_their_targets() {
        let (mut app, _rx, _dir) = team();
        let me = Some(pane(&app, ORCHESTRATOR));
        let keys = wire::Keys { pane: Some(pane(&app, "coder")), keys: vec!["Enter".into()], ..wire::Keys::default() };
        ask(&mut app, me, Command::Keys(keys));
        let read = wire::Read { pane: Some(pane(&app, "tester")), ..wire::Read::default() };
        ask(&mut app, me, Command::Read(read));
        let panes = vec![pane(&app, "reviewer"), pane(&app, "security"), pane(&app, "reviewer")];
        let wait = wire::Wait { panes, until: wire::Until::Shell, ..wire::Wait::default() };
        ask(&mut app, me, Command::WaitSeveral(wait));
        let got: Vec<(String, Kind, Option<String>)> =
            messages(&app).into_iter().map(|(_, to, k, t)| (to, k, t)).collect();
        assert_eq!(
            got,
            vec![
                ("coder".into(), Kind::Keys, Some("Enter".into())),
                ("tester".into(), Kind::Read, None),
                ("reviewer".into(), Kind::Wait, None),
                ("security".into(), Kind::Wait, None),
            ]
        );
        assert_eq!(app.runs.all()[0].progress.active, None);
    }

    #[test]
    fn a_last_message_is_recorded_with_its_text_when_the_answer_comes() {
        let (mut app, _rx, _dir) = team();
        let last = wire::LastMessage { pane: Some(pane(&app, "reviewer")), ..wire::LastMessage::default() };
        let noted = app.flow_steps(Some(pane(&app, ORCHESTRATOR)), &Command::LastMessage(last), Instant::now());
        app.flow_requested(CLIENT, noted, true);
        assert_eq!(messages(&app), Vec::new());
        app.flow_answered(CLIENT + 1, &Ok(json!({ "text": "not this one" })));
        app.flow_answered(CLIENT, &Ok(json!({ "text": "No findings." })));
        let expected = (ORCHESTRATOR.into(), "reviewer".into(), Kind::Read, Some("No findings.".into()));
        assert_eq!(messages(&app), vec![expected]);
    }

    #[rstest::rstest]
    #[case::its_run_went_and_another_started(true)]
    #[case::its_client_left(false)]
    fn a_last_message_read_is_dropped_once(#[case] replaced: bool) {
        let (mut app, _rx, _dir) = team();
        let last = wire::LastMessage { pane: Some(pane(&app, "reviewer")), ..wire::LastMessage::default() };
        let noted = app.flow_steps(Some(pane(&app, ORCHESTRATOR)), &Command::LastMessage(last), Instant::now());
        app.flow_requested(CLIENT, noted, true);
        if replaced {
            app.runs.first_mut().id += 1;
        } else {
            app.forget(CLIENT);
        }

        app.flow_answered(CLIENT, &Ok(json!({ "text": "No findings." })));

        assert_eq!(messages(&app), Vec::new());
    }

    #[test]
    fn the_open_flow_panel_comes_back_after_a_restart() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let saved = app.state();
        assert!(saved.flow);
        let (mut again, _rx) = new_app(no_config());

        assert!(again.restore(&saved, AREA));

        assert_eq!((again.runs.all().len(), again.screen.side), (1, Some(Side::Flow)));
    }

    #[test]
    fn a_last_message_that_fails_is_not() {
        let (mut app, _rx, _dir) = team();
        let last = wire::LastMessage { pane: Some(pane(&app, "reviewer")), ..wire::LastMessage::default() };
        let me = Some(pane(&app, ORCHESTRATOR));
        ask(&mut app, me, Command::LastMessage(last));
        assert_eq!((messages(&app), app.take_answers().len()), (Vec::new(), 1));
    }

    #[test]
    fn long_texts_are_cut_in_memory_but_keep_their_size() {
        let (mut app, _rx, _dir) = team();
        let text = "x".repeat(40 * 1024);
        send(&mut app, ORCHESTRATOR, "coder", &text);
        let message = &app.runs.all()[0].messages[0];
        assert_eq!((message.text.as_ref().map(String::len), message.bytes), (Some(32 * 1024), text.len()));
    }

    #[test]
    fn wide_texts_are_cut_at_32_kib_too() {
        let (mut app, _rx, _dir) = team();
        let text = "é".repeat(20 * 1024);
        send(&mut app, ORCHESTRATOR, "coder", &text);
        let kept = app.runs.all()[0].messages[0].text.clone().expect("the text");
        assert!(kept.len() <= 32 * 1024 && kept.len() > 32 * 1024 - 4, "{}", kept.len());
        assert!(text.starts_with(&kept));
    }
}

mod clicks {
    use super::*;

    #[test]
    fn a_box_jumps_to_its_pane() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let at = spot(&mut app, "reviewer");
        click_in(&mut app, at, TALL);
        assert_eq!(app.tab().and_then(Tab::pane).map(|t| t.id), Some(pane(&app, "reviewer")));
        assert_eq!(app.screen.side, Some(Side::Flow));
    }

    #[test]
    fn an_arrow_shows_the_last_message_sent_along_it_and_copies_it() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        app.show_flow();
        let at = spot(&mut app, "├▶");
        click_in(&mut app, at, TALL);
        let Some(overlay @ Overlay::FlowMessage { shown, .. }) = &app.overlay else { panic!("no message dialog") };
        assert_eq!(*shown, Shown::Along(Edge::Forward(0), None));
        let Some(ui::Overlay::Update(view)) = app.overlay_view(overlay, TALL) else { panic!("not drawn") };
        let notes: Vec<String> = view.notes.iter().map(ToString::to_string).collect();
        assert_eq!((view.message.as_str(), notes), ("orchestrator → reviewer · sent", vec!["review the fix".into()]));
        send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.take_host_writes(), vec![clipboard::osc52("review the fix")]);
        assert!(app.overlay.is_none());
    }

    #[test]
    fn a_branch_shows_the_message_its_own_role_got() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        send(&mut app, ORCHESTRATOR, "security", "look for holes");
        app.show_flow();
        let opened = |app: &mut App, branch: &str| {
            let at = spot(app, branch);
            click_in(app, Position { x: at.x + 1, ..at }, TALL);
            let overlay = app.overlay.take().expect("a message dialog");
            let Some(ui::Overlay::Update(view)) = app.overlay_view(&overlay, TALL) else { panic!("not drawn") };
            (view.message, view.notes.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        assert_eq!(opened(&mut app, "├▶"), ("orchestrator → reviewer · sent".into(), vec!["review the fix".into()]));
        assert_eq!(opened(&mut app, "╰▶"), ("orchestrator → security · sent".into(), vec!["look for holes".into()]));
    }

    #[test]
    fn the_dialog_goes_when_its_run_does() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        let workspace = app.runs.all()[0].workspace;
        app.overlay = Some(Overlay::FlowMessage { workspace, shown: Shown::Along(Edge::Forward(0), None), scroll: 0 });
        app.runs.clear();
        app.refresh(Instant::now());
        assert!(app.overlay.is_none());
    }
}

mod animation {
    use super::*;

    #[test]
    fn frames_are_asked_only_while_a_dot_travels_in_a_shown_panel() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        let now = Instant::now();
        assert_eq!(app.flow_frame(now), None);
        app.show_flow();
        assert_eq!(app.flow_frame(now), Some(FRAME_EVERY));
        assert_eq!(app.flow_frame(now + Duration::from_secs(2)), None);
    }

    #[test]
    fn a_working_role_shows_in_its_colour() {
        let (mut app, _rx, _dir) = team();
        let coder = pane(&app, "coder");
        let term = app.projects.pane_by_mut(coder).expect("the coder");
        term.agent.update(Some(Activity::Working), true, Instant::now());
        app.show_flow();
        let at = spots(&mut app, "coder")[1];
        let t = render(&mut app, TALL);
        assert_eq!(t.backend().buffer()[(at.x - 2, at.y)].symbol(), "━");
    }
}

mod files {
    use std::time::SystemTime;

    use super::*;

    fn screen_text(t: &Terminal<TestBackend>) -> String {
        t.backend().buffer().content().iter().map(ratatui::buffer::Cell::symbol).collect()
    }

    fn with_folder(app: &mut App, dir: &TempDir, files: &[(&str, u64)]) -> PathBuf {
        let folder = dir.path().join("run");
        std::fs::create_dir_all(&folder).expect("the run's folder");
        for (name, age) in files {
            let file = std::fs::File::create(folder.join(name)).expect("a file");
            file.set_modified(SystemTime::now() - Duration::from_secs(*age)).expect("a time");
        }
        app.runs.first_mut().dir = Some(folder.clone());
        folder
    }

    fn listed(app: &mut App, rx: &Receiver<AppEvent>, text: &str) {
        wait_until_within(text, Duration::from_secs(10), || {
            drain(app, rx);
            app.refresh(Instant::now());
            let t = render(app, TALL);
            let screen = screen_text(&t);
            screen.contains(text)
        });
    }

    #[test]
    fn the_panel_lists_the_folders_files_newest_first_with_their_ages() {
        let (mut app, rx, dir) = team();
        with_folder(&mut app, &dir, &[("old.md", 7200), ("coder-1.md", 60)]);
        app.show_flow();

        listed(&mut app, &rx, "coder-1.md");

        let (newest, oldest) = (spot(&mut app, "coder-1.md"), spot(&mut app, "old.md"));
        assert!(newest.y < oldest.y);
        assert_eq!(newest.y, spot(&mut app, "Files ·").y + 1);
        assert_eq!(oldest.y, newest.y + 1);
        let t = render(&mut app, TALL);
        let row: String = (newest.x..TALL.right()).map(|x| t.backend().buffer()[(x, oldest.y)].symbol()).collect();
        assert!(row.contains("2h"), "{row}");
    }

    #[test]
    fn a_click_on_a_file_opens_it_in_the_files_panel() {
        let (mut app, rx, dir) = team();
        let folder = with_folder(&mut app, &dir, &[("coder-1.md", 60)]);
        std::fs::write(folder.join("coder-1.md"), "the answer").expect("write");
        app.show_flow();
        listed(&mut app, &rx, "coder-1.md");

        let at = spot(&mut app, "coder-1.md");
        click_in(&mut app, at, TALL);

        assert_eq!(app.screen.side, Some(Side::Files));
        wait_until_within("the file is read", Duration::from_secs(10), || {
            drain(&mut app, &rx);
            app.refresh(Instant::now());
            let t = render(&mut app, TALL);
            let screen = screen_text(&t);
            screen.contains("the answer")
        });
    }

    fn back(app: &mut App) {
        let at = ui::files::back(app.layout(TALL).changes).as_position();
        click_in(app, at, TALL);
    }

    fn opened_from_the_panel(count: usize) -> (App, Receiver<AppEvent>, TempDir, String, Position) {
        let (mut app, rx, dir) = team();
        let names: Vec<(String, u64)> = (0..count).map(|i| (format!("note-{i:02}.md"), 60 + i as u64)).collect();
        let listed_files: Vec<(&str, u64)> = names.iter().map(|(n, age)| (n.as_str(), *age)).collect();
        with_folder(&mut app, &dir, &listed_files);
        app.show_flow();
        listed(&mut app, &rx, "note-00.md");
        for _ in 0..3 {
            let inside = app.layout(TALL).changes.as_position();
            mouse_in(&mut app, MouseEventKind::ScrollDown, inside, TALL);
        }
        let (name, at) = names
            .iter()
            .find_map(|(n, _)| spots(&mut app, n).first().copied().map(|at| (n.clone(), at)))
            .expect("a file on screen");
        click_in(&mut app, at, TALL);
        (app, rx, dir, name, at)
    }

    #[test]
    fn back_shows_the_panel_again_scrolled_where_it_was() {
        let (mut app, _rx, _dir, name, at) = opened_from_the_panel(40);
        let scroll = app.flow_view(Instant::now(), None).expect("the run").scroll;
        assert!(scroll > 0);
        assert_eq!(app.screen.side, Some(Side::Files));

        back(&mut app);

        assert_eq!(app.screen.side, Some(Side::Flow));
        assert_eq!(app.flow_view(Instant::now(), None).expect("the run").scroll, scroll);
        assert_eq!(spot(&mut app, &name), at);
        assert!(app.panels.files.viewer(app.runs.all()[0].workspace).is_none());
    }

    #[test]
    fn back_shows_the_tree_once_the_run_is_gone() {
        let (mut app, _rx, _dir, _name, _at) = opened_from_the_panel(3);
        let workspace = app.runs.all()[0].workspace;
        app.runs.take_of(workspace);

        back(&mut app);

        assert_eq!(app.screen.side, Some(Side::Files));
        assert!(matches!(app.files_view().expect("the panel").screen, ui::files::Screen::Tree(_)));
    }

    #[test]
    fn leaving_the_files_panel_forgets_where_the_file_came_from() {
        let (mut app, _rx, _dir, _name, _at) = opened_from_the_panel(3);
        app.toggle_files();
        app.toggle_files();
        assert!(matches!(app.files_view().expect("the panel").screen, ui::files::Screen::File(_)));

        back(&mut app);

        assert_eq!(app.screen.side, Some(Side::Files));
        assert!(matches!(app.files_view().expect("the panel").screen, ui::files::Screen::Tree(_)));
    }

    #[test]
    fn an_empty_folder_says_so() {
        let (mut app, rx, dir) = team();
        with_folder(&mut app, &dir, &[]);
        app.show_flow();
        listed(&mut app, &rx, "nothing yet");
    }

    #[test]
    fn a_run_without_a_folder_shows_no_files_section() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let t = render(&mut app, TALL);
        let screen = screen_text(&t);
        assert!(!screen.contains("Files ·"), "{screen}");
    }
}

fn give_agents(app: &mut App) {
    for role in ROLES {
        let pane = pane(app, role);
        let term = app.projects.pane_by_mut(pane).expect("a pane");
        term.agent.follow(Some("claude"));
        term.agent.update(Some(Activity::Idle), true, Instant::now());
    }
}

fn screen(app: &mut App) -> String {
    let t = render(app, TALL);
    t.backend().buffer().content().iter().map(ratatui::buffer::Cell::symbol).collect()
}

mod heading {
    use super::*;

    #[test]
    fn it_shows_the_state_the_place_and_the_stage() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        app.show_flow();
        let screen = screen(&mut app);
        assert!(screen.contains("Full issue · running"), "{screen}");
        assert!(screen.contains("stage 2 of 3"));
        assert!(screen.contains("run 1 · 2 messages") || screen.contains("2 messages"));
        assert!(screen.contains('›'));
    }

    #[test]
    fn a_loop_shows_its_rounds() {
        let (mut app, _rx, _dir) = team();
        for to in ["coder", "reviewer", "coder"] {
            send(&mut app, ORCHESTRATOR, to, "go");
        }
        app.show_flow();
        assert!(screen(&mut app).contains("findings 1/3"));
    }

    #[test]
    fn a_run_that_has_not_started_says_so() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        assert!(screen(&mut app).contains("not started"));
    }

    #[test]
    fn a_change_shows_the_stages_not_run_until_they_get_the_work() {
        let (mut app, _rx, _dir) = team();
        for to in ["coder", "reviewer", "coder"] {
            send(&mut app, ORCHESTRATOR, to, "go");
        }
        app.show_flow();
        assert!(screen(&mut app).contains("stage 2 and 3 not run"));
        send(&mut app, ORCHESTRATOR, "reviewer", "go");
        let reviewed = screen(&mut app);
        assert!(reviewed.contains("stage 3 not run") && !reviewed.contains("stage 2 and 3"), "{reviewed}");
        send(&mut app, ORCHESTRATOR, "tester", "go");
        assert!(!screen(&mut app).contains("not run"));
    }
}

mod team_rows {
    use super::*;

    #[test]
    fn the_orchestrator_comes_first_with_every_role_after_it() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let rows: Vec<u16> = ROLES.iter().map(|role| spots(&mut app, role)[0].y).collect();
        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "{rows:?}");
        assert!(screen(&mut app).contains("Team · 5"));
    }

    #[test]
    fn a_click_on_a_row_goes_to_the_pane() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        let at = spots(&mut app, "reviewer")[0];
        click_in(&mut app, at, TALL);
        let reviewer = pane(&app, "reviewer");
        assert_eq!(app.term().map(|term| term.id), Some(reviewer));
        assert_eq!(app.screen.side, Some(Side::Flow));
    }

    #[test]
    fn a_closed_member_reads_closed_and_a_click_does_nothing() {
        let (mut app, rx, _dir) = team();
        let tester = pane(&app, "tester");
        let at = app.projects.tab_of_pane(tester).expect("its tab");
        app.close_tab(at);
        wait_until_within("the tab is gone", Duration::from_secs(10), || {
            drain(&mut app, &rx);
            app.refresh(Instant::now());
            app.projects.pane_by(tester).is_none()
        });
        app.show_flow();
        let before = app.term().map(|term| term.id);
        let at = spots(&mut app, "tester")[0];
        assert!(screen(&mut app).contains("closed"));
        click_in(&mut app, at, TALL);
        assert_eq!(app.term().map(|term| term.id), before);
    }

    #[test]
    fn a_role_with_its_own_worktree_shows_its_branch() {
        let (mut app, _rx, _dir) = team();
        let tree =
            crate::flows::run::RoleWorktree { role: "coder".into(), path: "/x".into(), branch: "fix/coder".into() };
        app.projects[0].workspaces[0].role_worktrees.push(tree);
        let view = app.flow_view(Instant::now(), None).expect("a view");
        assert_eq!(view.team[1].branch.as_deref(), Some("fix/coder"));
        assert_eq!(view.team[2].branch, None);
    }

    fn exited_coder() -> (App, u64, TempDir) {
        let (mut app, _rx, dir) = team();
        give_agents(&mut app);
        let coder = pane(&app, "coder");
        let term = app.projects.pane_by_mut(coder).expect("a pane");
        term.agent.follow(None);
        term.became_shell();
        let kind = app.runs.all()[0].flow.role("coder").expect("the coder").agent.clone();
        app.config.agent_commands.insert(kind, "/bin/sh".into());
        app.runs.first_mut().exited = vec![coder];
        app.show_flow();
        (app, coder, dir)
    }

    fn states(app: &App) -> (ui::flow::State, ui::flow::State, Option<ui::flow::State>) {
        let view = app.flow_view(Instant::now(), None).expect("a view");
        (view.team[1].state, view.team[0].state, view.diagram.stages[0][0].state)
    }

    #[test]
    fn an_exited_member_reads_exited_in_its_row_and_its_box() {
        let (mut app, _coder, _dir) = exited_coder();
        let (team, orchestrator, node) = states(&app);
        assert_eq!(team, ui::flow::State::Exited);
        assert_eq!(orchestrator, ui::flow::State::Agent(Some(Status::Idle)));
        assert_eq!(node, Some(ui::flow::State::Exited));
        let text = screen(&mut app);
        assert!(text.contains("▶ coder") && text.contains("exited"));
    }

    #[test]
    fn the_mark_of_an_exited_member_brings_it_back_and_its_name_goes_to_its_pane() {
        let (mut app, coder, _dir) = exited_coder();
        let name = spots(&mut app, "coder")[0];
        click_in(&mut app, name, TALL);
        assert_eq!(app.term().map(|term| term.id), Some(coder));
        assert_eq!(app.screen.side, Some(Side::Flow));

        let mark = spot(&mut app, "▶ coder");
        click_in(&mut app, mark, TALL);
        assert!(app.agents.launches.of_pane(coder).next().is_some());
        assert!(toast(&app).is_some_and(|toast| toast.starts_with("1 agent reopened in")), "{:?}", toast(&app));
        assert_eq!(app.runs.all()[0].exited, Vec::<u64>::new());
        assert_ne!(states(&app).0, ui::flow::State::Exited);
        app.agents.launches.drop_panes(&[coder]);
    }
}

mod buttons {
    use super::*;

    fn press(app: &mut App, text: &str) {
        let at = spot(app, text);
        click_in(app, Position::new(at.x + 1, at.y), TALL);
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
    fn stop_asks_before_closing_the_team() {
        let (mut app, _rx, _dir) = team();
        give_agents(&mut app);
        app.show_flow();
        press(&mut app, " stop ");
        let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("no confirmation") };
        assert_eq!(dialog.plan.pane, pane(&app, ORCHESTRATOR));
        assert!(dialog.plan.run.is_some());
    }

    #[test]
    fn stop_works_before_any_agent_reports_status() {
        let (mut app, _rx, _dir) = team();
        app.show_flow();
        press(&mut app, " stop ");
        let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("no confirmation") };
        assert_eq!(dialog.plan.pane, pane(&app, ORCHESTRATOR));
        send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        app.refresh(Instant::now());
        assert!(app.runs.all().is_empty());
    }

    #[test]
    fn stop_confirmed_closes_every_member_and_the_panel_goes() {
        let (mut app, _rx, _dir) = team();
        give_agents(&mut app);
        app.show_flow();
        press(&mut app, " stop ");
        send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        app.refresh(Instant::now());
        assert!(app.runs.all().is_empty());
        assert!(!app.has_run());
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
        press(&mut app, " stop ");
        let Some(Overlay::CloseAgent(dialog)) = &app.overlay else { panic!("no confirmation") };
        assert_eq!(dialog.plan.pane, pane(&app, "coder"));
    }
}

mod history {
    use super::*;

    fn opened(app: &mut App, text: &str) -> (String, Vec<String>) {
        let at = spots(app, text)[0];
        click_in(app, at, TALL);
        let overlay = app.overlay.take().expect("a dialog");
        let Some(ui::Overlay::Update(view)) = app.overlay_view(&overlay, TALL) else { panic!("not drawn") };
        app.overlay = Some(overlay);
        (view.message, view.notes.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn messages_come_newest_first_with_their_step() {
        let (mut app, _rx, _dir) = team();
        for to in ["coder", "reviewer", "coder"] {
            send(&mut app, ORCHESTRATOR, to, "go");
        }
        app.show_flow();
        let (third, first) = (spot(&mut app, "#3"), spot(&mut app, "#1"));
        assert!(third.y < first.y);
        let screen = screen(&mut app);
        assert!(screen.contains("stage 1 → 2") && screen.contains("findings"));
        assert!(screen.contains("Messages · 3"));
    }

    #[test]
    fn a_click_opens_the_message_and_enter_copies_it() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "fix the login");
        send(&mut app, ORCHESTRATOR, "reviewer", "review the fix");
        app.show_flow();
        assert_eq!(opened(&mut app, "#1"), ("orchestrator → coder · sent".into(), vec!["fix the login".into()]));
        send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.take_host_writes(), vec![clipboard::osc52("fix the login")]);
    }

    #[test]
    fn a_dialog_goes_when_its_message_is_no_longer_kept() {
        let (mut app, _rx, _dir) = team();
        send(&mut app, ORCHESTRATOR, "coder", "first");
        app.show_flow();
        let workspace = app.runs.all()[0].workspace;
        app.overlay = Some(Overlay::FlowMessage { workspace, shown: Shown::Number(1), scroll: 0 });
        for _ in 0..crate::flows::run::MAX_MESSAGES {
            send(&mut app, ORCHESTRATOR, "coder", "more");
        }
        app.refresh(Instant::now());
        assert!(app.overlay.is_none());
    }

    #[test]
    fn a_long_text_shows_two_rows_at_most() {
        let (mut app, _rx, _dir) = team();
        let text = "word ".repeat(2000);
        send(&mut app, ORCHESTRATOR, "coder", &text);
        app.show_flow();
        let at = spot(&mut app, "#1");
        let t = render(&mut app, TALL);
        let row = |y: u16| -> String { (at.x..TALL.right()).map(|x| t.backend().buffer()[(x, y)].symbol()).collect() };
        assert!(row(at.y + 1).contains("word") && row(at.y + 2).contains("word"));
        assert!(row(at.y + 3).trim().is_empty() || !row(at.y + 3).contains("word"));
    }
}

mod folder {
    use std::time::SystemTime;

    use super::*;
    use crate::host::open::{Open, Opener};

    fn with_folder(app: &mut App, dir: &TempDir) -> PathBuf {
        let folder = dir.path().join("run");
        std::fs::create_dir_all(&folder).expect("the run's folder");
        let file = std::fs::File::create(folder.join("coder-1.md")).expect("a file");
        file.set_len(2048).expect("a size");
        file.set_modified(SystemTime::now()).expect("a time");
        app.runs.first_mut().dir = Some(folder.clone());
        folder
    }

    #[test]
    fn a_file_shows_its_size() {
        let (mut app, rx, dir) = team();
        with_folder(&mut app, &dir);
        app.show_flow();
        wait_until_within("the size", Duration::from_secs(10), || {
            drain(&mut app, &rx);
            app.refresh(Instant::now());
            screen(&mut app).contains("2 KB")
        });
    }

    #[test]
    fn open_folder_offers_the_openers_and_the_file_manager_gets_the_run_folder() {
        let (mut app, _rx, dir) = team();
        let folder = with_folder(&mut app, &dir);
        app.set_window(CLIENT, &[Opener::Files, Opener::Vscode]);
        app.show_flow();
        let at = spot(&mut app, "open folder");
        click_in(&mut app, at, TALL);
        pick(&mut app, "file manager");
        let path = folder.to_str().expect("UTF-8").to_string();
        assert_eq!(app.take_opens(), [(CLIENT, Open { opener: Opener::Files, path, line: None })]);
    }

    #[test]
    fn without_openers_open_folder_copies_the_path() {
        let (mut app, _rx, dir) = team();
        let folder = with_folder(&mut app, &dir);
        app.show_flow();
        let at = spot(&mut app, "open folder");
        click_in(&mut app, at, TALL);
        let path = folder.to_str().expect("UTF-8");
        assert_eq!(app.take_host_writes(), vec![clipboard::osc52(path)]);
        assert!(toast(&app).is_some());
    }
}

mod loop_label {
    use super::*;
    use crate::ui::flow;

    fn steps(app: &App) -> Vec<Option<flow::Step>> {
        let view = app.flow_view(Instant::now(), None).expect("a view");
        view.history.entries.into_iter().map(|entry| entry.step).collect()
    }

    #[test]
    fn a_loop_without_a_back_edge_or_a_name_still_reads_loop() {
        let (mut app, _rx, _dir) = team();
        for to in ["coder", "reviewer", "coder"] {
            send(&mut app, ORCHESTRATOR, to, "go");
        }
        app.show_flow();
        assert_eq!(steps(&app)[0], Some(flow::Step::Loop("findings".into())));
        app.runs.first_mut().flow.stages[1].back.as_mut().expect("a loop").when = "  ".into();
        assert_eq!(steps(&app)[0], Some(flow::Step::Loop("loop".into())));
        app.runs.first_mut().flow.stages[1].back = None;
        assert_eq!(steps(&app)[0], Some(flow::Step::Loop("loop".into())));
    }
}

mod branch {
    use super::*;

    #[test]
    fn the_heading_reads_the_branch_in_the_background_and_never_on_a_draw() {
        let (mut app, rx, dir) = team();
        app.projects[0].workspaces[0].name = Some("my run".into());
        app.projects[0].workspaces[0].path = dir.path().to_path_buf();
        std::fs::create_dir_all(dir.path().join(".git")).expect("a .git");
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/fix/login\n").expect("HEAD");
        app.show_flow();
        let place = |app: &App| app.flow_view(Instant::now(), None).expect("a view").heading.place;
        assert!(!place(&app).contains("fix/login"));
        wait_until_within("the branch is read", Duration::from_secs(10), || {
            drain(&mut app, &rx);
            app.refresh(Instant::now());
            place(&app).contains("fix/login")
        });
        assert!(place(&app).contains("my run"));
    }

    #[test]
    fn a_read_still_running_is_waited_for_before_another_starts() {
        let (mut app, rx, dir) = team();
        app.projects[0].workspaces[0].path = dir.path().to_path_buf();
        app.show_flow();
        let now = Instant::now();
        app.refresh(now);
        app.refresh(now + Duration::from_secs(3));
        app.refresh(now + Duration::from_secs(6));
        let reads = |wait: Duration| {
            let mut seen = 0;
            while let Ok(event) = rx.recv_timeout(wait) {
                seen += usize::from(matches!(event, AppEvent::RunBranch(..)));
            }
            seen
        };
        assert_eq!(reads(Duration::from_secs(1)), 1);
    }
}

mod turns;
