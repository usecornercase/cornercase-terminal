use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
#[cfg(unix)]
use ratatui::buffer::Buffer;

#[cfg(unix)]
use super::actions::NO_AGENT;
#[cfg(unix)]
use super::dialogs::{CLOSE_PROJECTS_SUBMIT, KEEP_PROJECTS_SUBMIT};
use super::events::Streamed;
#[cfg(unix)]
use super::input::WHEEL_ROWS;
#[cfg(unix)]
use super::interaction::DOUBLE_CLICK;
#[cfg(unix)]
use super::menus::{MenuAction, PaneAction, Target};
use super::overlay::LATER;
use super::overlay::RESTART_SUBMIT;
use super::overlay::RETRY_UPDATE_SUBMIT;
#[cfg(unix)]
use super::overlay::{
    CLOSE_SUBMIT, CREATE_SUBMIT, DELETE_SUBMIT, FORCE_REMOVE_SUBMIT, REMOVE_SUBMIT, RENAME_SUBMIT, UNLOCK_SUBMIT,
    UPDATE_SUBMIT,
};
#[cfg(unix)]
use super::panes::pane_cell;
#[cfg(unix)]
use super::picker_dialog::PICKER_SUBMIT;
#[cfg(unix)]
use super::session::RESUME_GRACE;
use super::toast::{BUG_FOR, COPIED};
#[cfg(unix)]
use super::toast::{NOT_READING, TOAST_FOR, UNDO_FOR};
use super::update_dialog::RESTART_LABEL;
use super::update_dialog::UPDATE_AVAILABLE;
use super::update_dialog::UpdateStep;
use super::worktrees::lock_message;
use super::worktrees::lock_note;
#[cfg(unix)]
use super::worktrees::{COUNT_BEHIND_EVERY, Check, UNCOMMITTED};
use super::*;
#[cfg(unix)]
use crate::agents::AgentState;
#[cfg(unix)]
use crate::agents::context::{self};
use crate::agents::launch::Pace;
use crate::agents::parent::Conversation;
#[cfg(unix)]
use crate::agents::parent::{By, Parent};
#[cfg(unix)]
use crate::changes::Checkout;
use crate::config;
#[cfg(unix)]
use crate::editor::Editor;
use crate::host::clipboard;
#[cfg(unix)]
use crate::host::notify::{self};
use crate::issues::Secret;
#[cfg(unix)]
use crate::issues::browser::{Browser, Screen};
#[cfg(unix)]
use crate::issues::{self};
use crate::os::memory::Memory;
use crate::paths;
#[cfg(unix)]
use crate::project::picker::Picker;
#[cfg(unix)]
use crate::project::search::{Finder, Goto, Kind};
#[cfg(unix)]
use crate::project::split::{self};
#[cfg(unix)]
use crate::project::{Phase, Tab, TabAt, Workspace, WorkspaceAt};
#[cfg(unix)]
use crate::settings::{Settings, Status};
use crate::state;
#[cfg(unix)]
use crate::state::TabState;
use crate::state::{PaneState, WorkspaceState};
use crate::term::Term;
#[cfg(unix)]
use crate::term::mouse;
#[cfg(unix)]
use crate::test_util::{Locked, git_repo, is_sh, wait_until_within};
use crate::test_util::{TempDir, wait_until};
use crate::text::GB;
#[cfg(unix)]
use crate::ui::changes::{self as panel, Action as HunkAction};
#[cfg(unix)]
use crate::ui::{SidebarRow, WorkspaceRow};
use crate::update::{self, Release};
use crate::version;
#[cfg(unix)]
use crate::{git, process};

fn drain(app: &mut App, rx: &Receiver<AppEvent>) {
    drain_in(app, rx, AREA);
}

fn drain_in(app: &mut App, rx: &Receiver<AppEvent>, area: Rect) {
    while let Ok(ev) = rx.try_recv() {
        app.handle_event(ev, area).expect("handle event");
    }
}

fn render(app: &mut App, area: Rect) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).expect("test backend");
    terminal.draw(|f| _ = app.draw(f, &Sight::default(), Instant::now())).expect("draw");
    terminal
}

#[cfg(unix)]
fn render_frame(app: &mut App, area: Rect, sight: &Sight) -> (Buffer, Option<Placed>) {
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).expect("terminal");
    let mut placed = None;
    let buffer = terminal.draw(|f| placed = app.draw(f, sight, Instant::now())).expect("draw").buffer.clone();
    (buffer, placed)
}

fn write_config(dir: &Path, config: &Config) -> PathBuf {
    let path = dir.join("config.json");
    config::save(&path, config).expect("write config");
    path
}

#[cfg(unix)]
fn drag(app: &mut App, from: Position, to: Position) {
    press(app, from);
    mouse(app, MouseEventKind::Drag(MouseButton::Left), to);
    mouse(app, MouseEventKind::Up(MouseButton::Left), to);
}

#[cfg(unix)]
fn hold(app: &mut App, from: Instant, steps: u32) -> Instant {
    for step in 1..=steps {
        app.refresh(from + LINES_SCROLL_EVERY * step);
    }
    from + LINES_SCROLL_EVERY * steps
}

#[cfg(unix)]
fn panel_area(app: &App) -> Rect {
    app.layout(AREA).changes
}

#[cfg(unix)]
fn fake_shortcut<B: Into<Vec<u8>>>(app: &mut App, routes: Vec<(&'static str, u16, B)>) -> crate::test_util::FakeHttp {
    let server = crate::test_util::FakeHttp::start(routes);
    app.issues.api_at(Source::Shortcut, &format!("{}/api/v3", server.url()));
    server
}

#[cfg(unix)]
fn closing_last_tab() -> (App, Receiver<AppEvent>, Vec<TempDir>) {
    let (mut app, rx, dirs) = app_with(1);
    click_close(&mut app, WorkspaceRow::Tab(0, 0));
    pump_until(&mut app, &rx, "the tab closes", |a| a.projects[0].workspaces[0].tabs.is_empty());
    (app, rx, dirs)
}

#[cfg(unix)]
fn pointer_after_drag(app: &mut App, away: Position) -> pointer::Shape {
    mouse(app, MouseEventKind::Drag(MouseButton::Left), away);
    let dragging = app.pointer(AREA);
    mouse(app, MouseEventKind::Up(MouseButton::Left), away);
    dragging
}

#[cfg(unix)]
fn running_sleep(app: &mut App) {
    type_line(app, "sleep 30");
    wait_until("sleep runs", || app.term().and_then(|t| t.program(&app.config)).as_deref() == Some("sleep"));
}

const AREA: Rect = Rect { x: 0, y: 0, width: 100, height: 20 };

fn areas() -> ui::Areas {
    ui::layout(AREA, state::Widths::default())
}

fn app_areas(app: &App) -> ui::Areas {
    app.layout(AREA)
}

fn no_config() -> PathBuf {
    std::env::temp_dir().join("cornercase-test-no-config").join("config.json")
}

const NO_SSH: &str = "app tests never run ssh";

struct NoSsh;

impl crate::machines::link::Connect for NoSsh {
    fn connect(&self, _: &crate::remote::Killer) -> Result<crate::machines::link::Line> {
        Err(Error::Ssh { host: "a machine".into(), reason: NO_SSH.into() })
    }
}

fn new_app(config_path: impl AsRef<Path>) -> (App, Receiver<AppEvent>) {
    new_app_with_shell("/bin/sh", config_path)
}

const QUICK: Pace =
    Pace { shell: Duration::from_millis(100), agent: Duration::from_millis(200), submit: Duration::from_millis(100) };

fn new_app_with_shell(shell: &str, config_path: impl AsRef<Path>) -> (App, Receiver<AppEvent>) {
    let (tx, rx) = mpsc::channel();
    let mut app = App::new(shell.into(), HostTheme::default(), config_path.as_ref(), tx);
    app.config.sidebar = config::Sidebar::SideBySide.id().into();
    app.config.sound = false;
    app.config.star_prompt = false;
    app.config.fetch_minutes = 0;
    app.agents.launches.set_pace(QUICK);
    app.clients.set_typing_holds(Duration::ZERO);
    app.set_default_homes(&std::env::temp_dir().join("cornercase-test-no-default-homes"));
    if app.config.gh == config::DEFAULT_GH {
        app.config.gh = "/nonexistent/gh".into();
    }
    if app.config.glab == config::DEFAULT_GLAB {
        app.config.glab = "/nonexistent/glab".into();
    }
    app.machines.set_connector(Box::new(|_| Box::new(NoSsh)));
    app.machines
        .set_updater(std::sync::Arc::new(|_| Err(Error::Ssh { host: "a machine".into(), reason: NO_SSH.into() })));
    app.machines.repos.set_resolver(std::sync::Arc::new(|_| None));
    app.machines.memory.read = || Ok(Memory { total: 16 * GB, available: 6 * GB });
    app.machines.pressure.read = |_, _| calm();
    app.machines.host_name = || None;
    (app, rx)
}

#[cfg(unix)]
fn own_claude_folder() -> Option<String> {
    std::env::var(agents::claude::CLAUDE_DIR_ENV).ok()
}

fn calm() -> crate::host::pressure::Readings {
    use crate::pressure::{Level, PressureInfo};
    crate::host::pressure::Readings::Given(PressureInfo { memory: Level::Normal, cpu: Level::Normal })
}

type Heard = (String, String, Vec<u64>, crate::control::Ids);

fn told<'a>(streamed: impl IntoIterator<Item = &'a Streamed>) -> Vec<(crate::control::What, crate::control::Ids)> {
    use crate::control::{Event, Response};
    streamed
        .into_iter()
        .filter_map(|streamed| match streamed {
            Streamed::Event(text) => {
                let event: Event = serde_json::from_value(match serde_json::from_str(text) {
                    Ok(Response::Ok(value)) => value,
                    other => panic!("not an event: {other:?}"),
                })
                .expect("an event");
                Some((event.what, event.ids))
            }
            Streamed::Snapshot(_) | Streamed::End => None,
        })
        .collect()
}

fn messages(events: &[(u64, Streamed)], reader: u64) -> Vec<Heard> {
    messages_with_failed(events, reader).into_iter().map(|(heard, _)| heard).collect()
}

fn messages_with_failed(events: &[(u64, Streamed)], reader: u64) -> Vec<(Heard, bool)> {
    let own = events.iter().filter(|(client, _)| *client == reader).map(|(_, streamed)| streamed);
    told(own)
        .into_iter()
        .filter_map(|(what, ids)| match what {
            crate::control::What::Message { kind, message, panes, failed, .. } => {
                Some(((kind, message, panes, ids), failed))
            }
            _ => None,
        })
        .collect()
}

#[cfg(unix)]
type Exit = (Vec<u64>, Option<u64>, Option<String>);

#[cfg(unix)]
fn flow_exits(events: &[(u64, Streamed)], reader: u64) -> Vec<Exit> {
    let own = events.iter().filter(|(client, _)| *client == reader).map(|(_, streamed)| streamed);
    told(own)
        .into_iter()
        .filter_map(|(what, _)| match what {
            crate::control::What::Message { kind, panes, run, role, .. } if kind == "flow-exited" => {
                Some((panes, run, role))
            }
            _ => None,
        })
        .collect()
}

fn empty_app() -> (App, Receiver<AppEvent>) {
    new_app(no_config())
}

#[cfg(unix)]
fn app() -> (App, Receiver<AppEvent>) {
    let (mut app, rx) = empty_app();
    app.open_here(AREA).expect("open the first project");
    (app, rx)
}

#[cfg(unix)]
fn app_with(n: usize) -> (App, Receiver<AppEvent>, Vec<TempDir>) {
    let dirs: Vec<TempDir> = (0..n).map(|_| TempDir::new()).collect();
    let (mut app, rx) = empty_app();
    for dir in &dirs {
        app.open_project(dir.path().to_path_buf(), AREA).expect("open project");
    }
    (app, rx, dirs)
}

#[cfg(unix)]
fn app_in(dir: &Path, config_path: PathBuf) -> (App, Receiver<AppEvent>) {
    let (mut app, rx) = new_app(config_path);
    app.open_project(dir.to_path_buf(), AREA).expect("open project");
    (app, rx)
}

#[cfg(unix)]
fn repo_with_edit() -> TempDir {
    let repo = git_repo(&[("a.txt", "one\ntwo\n")]);
    std::fs::write(repo.path().join("a.txt"), "one\nTWO\n").expect("edit");
    repo
}

#[cfg(unix)]
fn shop_with_topic_worktree() -> (TempDir, TempDir) {
    let shop = repo_with_edit();
    let worktree = TempDir::new();
    let checkout = worktree.path().join("topic");
    crate::test_util::git(
        shop.path(),
        &["worktree", "add", "--quiet", "-b", "topic", checkout.to_str().expect("path")],
    );
    std::fs::write(checkout.join("new.txt"), "new\n").expect("edit worktree");
    (shop, worktree)
}

#[cfg(unix)]
fn workspace_at(app: &App, p: usize, w: usize) -> WorkspaceAt {
    app.projects.workspace_at(p, w).expect("the workspace")
}

#[cfg(unix)]
fn tab_at(app: &App, p: usize, w: usize, t: usize) -> TabAt {
    app.projects.tab_at(p, w, t).expect("the tab")
}

#[cfg(unix)]
fn term(app: &App, p: usize) -> &Term {
    app.projects[p].workspace().and_then(Workspace::tab).and_then(Tab::pane).expect("the project has a pane")
}

#[cfg(unix)]
fn tab_term(app: &App, w: usize, t: usize) -> &Term {
    app.projects[app.active].workspaces[w].tabs[t].pane().expect("the tab has a pane")
}

fn canonical(dir: &TempDir) -> PathBuf {
    crate::os::fs::canonicalize(dir.path()).expect("canonicalize")
}

fn click_button(app: &mut App, area: Rect, labels: &[&str], rects: &[Rect], label: &str) {
    let i = labels.iter().position(|b| *b == label).unwrap_or_else(|| panic!("no {label} button"));
    click_in(app, rects[i].as_position(), area);
}

fn overlay_shown(app: &App, area: Rect) -> ui::Overlay {
    app.overlay.as_ref().and_then(|o| app.overlay_view(o, area)).expect("a dialog is shown")
}

fn toast(app: &App) -> Option<&str> {
    app.messages.toast.as_ref().map(|t| t.message.as_str())
}

#[cfg(unix)]
fn screen(app: &mut App) -> String {
    app.term_mut().and_then(|t| t.emulator.snapshot().ok()).map(|s| s.contents()).unwrap_or_default()
}

#[cfg(unix)]
fn numbered(term: &mut Term, lines: usize) {
    let text: Vec<String> = (1..=lines).map(|i| format!("line-{i}")).collect();
    term.feed(format!("\x1b[2J\x1b[H{}", text.join("\r\n")).as_bytes());
}

#[cfg(unix)]
fn shows(app: &mut App, rx: &Receiver<AppEvent>, text: &str) {
    wait_until(text, || {
        drain(app, rx);
        screen(app).contains(text)
    });
}

#[cfg(unix)]
fn type_in_pane(app: &mut App, rx: &Receiver<AppEvent>, word: &str) {
    type_text(app, &format!("echo {word}-\"\"typed"));
    send_key(app, KeyCode::Enter, KeyModifiers::NONE);
    wait_until("the pane gets the keys", || {
        drain(app, rx);
        screen(app).contains(&format!("{word}-typed"))
    });
}

#[track_caller]
fn refreshing(app: &mut App, rx: &Receiver<AppEvent>, what: &str, cond: impl Fn(&App) -> bool) {
    wait_until(what, || {
        drain(app, rx);
        app.refresh(Instant::now());
        cond(app)
    });
}

#[cfg(unix)]
pub(super) fn by_conversation(pane: u64, id: &str) -> Parent {
    Parent { pane, by: By::Conversation(Conversation { kind: "claude".into(), conversation: id.into() }) }
}

#[cfg(unix)]
pub(super) fn resume_state(conversation: &str) -> AgentState {
    AgentState { kind: "claude".into(), conversation: conversation.into(), mode: None, account: None }
}

#[cfg(unix)]
pub(super) fn converse(app: &mut App, id: u64, conversation: Option<&str>) {
    let term = app.projects.pane_by_mut(id).expect("the pane");
    term.resume = conversation.map(resume_state);
    term.resuming = conversation.map(|_| Instant::now() + Duration::from_secs(3600));
}

#[cfg(unix)]
pub(super) fn agent_in_front(app: &mut App, id: u64, pid: Option<i32>, conversation: Option<&str>) {
    let term = app.projects.pane_by_mut(id).expect("the pane");
    term.agent_pid = pid;
    term.context = pid.map_or_else(context::Pane::default, |pid| {
        context::Pane::watching(pid, agents::Known::Claude, SystemTime::now())
    });
    converse(app, id, conversation);
}

#[track_caller]
fn pump_until(app: &mut App, rx: &Receiver<AppEvent>, what: &str, cond: impl Fn(&App) -> bool) {
    wait_until(what, || {
        drain(app, rx);
        cond(app)
    });
}

fn send_key(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    app.handle_event(AppEvent::Input(Event::Key(KeyEvent::new(code, mods))), AREA).expect("handle key");
}

fn mouse(app: &mut App, kind: MouseEventKind, pos: Position) {
    mouse_in(app, kind, pos, AREA);
}

fn mouse_in(app: &mut App, kind: MouseEventKind, pos: Position, area: Rect) {
    let ev = MouseEvent { kind, column: pos.x, row: pos.y, modifiers: KeyModifiers::NONE };
    app.handle_event(AppEvent::Input(Event::Mouse(ev)), area).expect("handle mouse");
}

fn mouse_down(app: &mut App, button: MouseButton, pos: Position) {
    mouse(app, MouseEventKind::Down(button), pos);
}

fn click_in(app: &mut App, pos: Position, area: Rect) {
    mouse_in(app, MouseEventKind::Down(MouseButton::Left), pos, area);
    mouse_in(app, MouseEventKind::Up(MouseButton::Left), pos, area);
}

fn click(app: &mut App, pos: Position) {
    click_in(app, pos, AREA);
}

fn save_queue_form(app: &mut App) {
    click(app, ui::queue_form::schedule_button(AREA).as_position());
}

#[cfg(unix)]
fn press(app: &mut App, pos: Position) {
    mouse_down(app, MouseButton::Left, pos);
}

#[cfg(unix)]
fn drag_between(app: &mut App, from: Position, to: Position) {
    press(app, from);
    mouse(app, MouseEventKind::Drag(MouseButton::Left), to);
    mouse(app, MouseEventKind::Up(MouseButton::Left), to);
}

#[cfg(unix)]
fn right_click_first_agent(app: &mut App) {
    app.config.agents_section = true;
    let a = app.layout(AREA);
    let row = ui::agent_row(a.agents_list, a.pitch, app.agent_places().len(), app.scroll.of(List::Agents), 0);
    right_click(app, Position::new(row.x + 4, row.y));
}

fn right_click(app: &mut App, pos: Position) {
    mouse_down(app, MouseButton::Right, pos);
    mouse(app, MouseEventKind::Up(MouseButton::Right), pos);
}

#[cfg(unix)]
fn type_line(app: &mut App, line: &str) {
    app.handle_event(AppEvent::Input(Event::Paste(line.to_string())), AREA).expect("handle paste");
    send_key(app, KeyCode::Enter, KeyModifiers::NONE);
}

#[cfg(unix)]
fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        send_key(app, KeyCode::Char(c), KeyModifiers::NONE);
    }
}

#[cfg(unix)]
fn submit_text(app: &mut App, text: &str) {
    type_text(app, text);
    send_key(app, KeyCode::Enter, KeyModifiers::NONE);
}

#[cfg(unix)]
fn list() -> Rect {
    areas().list
}

#[cfg(unix)]
fn entry_pos() -> Position {
    Position::new(list().x + 3, list().y)
}

#[cfg(unix)]
fn sidebar_pos(app: &App, row: SidebarRow) -> Position {
    let r = ui::entry_row(list(), 1, &app.sidebar_rows(), app.scroll.of(List::Projects), row);
    Position::new(r.x + 3, r.y)
}

#[cfg(unix)]
fn sidebar_close(app: &App, row: SidebarRow) -> Position {
    ui::close_button(list(), 1, &app.sidebar_rows(), app.scroll.of(List::Projects), row).as_position()
}

#[cfg(unix)]
fn row_rect(app: &App, row: WorkspaceRow) -> Rect {
    ui::workspace_row(areas().workspaces_list, areas().pitch, &app.tab_lines(), app.scroll.of(List::Workspaces), row)
}

#[cfg(unix)]
fn row_pos(app: &App, row: WorkspaceRow) -> Position {
    let r = row_rect(app, row);
    Position::new(r.x + 6, r.y)
}

#[cfg(unix)]
fn row_close(app: &App, row: WorkspaceRow) -> Position {
    ui::row_close_button(row_rect(app, row), areas().pitch).as_position()
}

#[cfg(unix)]
fn click_row(app: &mut App, row: WorkspaceRow) {
    let pos = row_pos(app, row);
    click(app, pos);
}

#[cfg(unix)]
fn click_close(app: &mut App, row: WorkspaceRow) {
    let pos = row_close(app, row);
    click(app, pos);
}

#[cfg(unix)]
fn right_click_row(app: &mut App, row: WorkspaceRow) {
    let pos = row_pos(app, row);
    right_click(app, pos);
}

#[cfg(unix)]
fn new_workspace_pos(app: &App) -> Position {
    let areas = app_areas(app);
    ui::new_workspace_button(areas.workspaces_list, areas.pitch, &app.tab_lines()).as_position()
}

#[cfg(unix)]
fn click_new_workspace(app: &mut App) {
    let new = new_workspace_pos(app);
    click(app, new);
    pick(app, "new workspace");
}

#[cfg(unix)]
fn form_value(app: &App) -> Option<String> {
    match &app.overlay {
        Some(Overlay::NewWorkspace { input, .. } | Overlay::Rename { input, .. }) => Some(input.text()),
        _ => None,
    }
}

fn confirmation(app: &App) -> Option<String> {
    match app.overlay_view(app.overlay.as_ref()?, AREA)? {
        ui::Overlay::Confirm(confirm) => Some(confirm.message),
        _ => None,
    }
}

#[cfg(unix)]
fn form_error(app: &App) -> Option<&str> {
    match &app.overlay {
        Some(Overlay::NewWorkspace { error, .. }) => error.as_deref(),
        Some(Overlay::RemoveWorkspace { check: Check::Changed, .. }) => Some(UNCOMMITTED),
        _ => None,
    }
}

#[cfg(unix)]
fn clear_input(app: &mut App) {
    while form_value(app).is_some_and(|v| !v.is_empty()) {
        send_key(app, KeyCode::Backspace, KeyModifiers::NONE);
    }
}

#[cfg(unix)]
fn form_button(submit: &str, which: usize) -> Position {
    ui::form_buttons(ui::form_area(AREA), submit)[which].as_position()
}

fn menu_labels(app: &App) -> Vec<String> {
    let Some(Overlay::Menu { actions, .. }) = &app.overlay else { panic!("the menu is not open") };
    app.menu_labels(actions)
}

fn menu_disabled(app: &App) -> Vec<bool> {
    match overlay_shown(app, AREA) {
        ui::Overlay::Menu { disabled, .. } => disabled,
        _ => panic!("the menu is not shown"),
    }
}

#[cfg(unix)]
fn menu_item_at(app: &App, i: usize) -> Position {
    menu_item_in(app, i, AREA)
}

fn menu_item_in(app: &App, i: usize, area: Rect) -> Position {
    let Some(Overlay::Menu { at, .. }) = &app.overlay else { panic!("the menu is not open") };
    ui::menu_item(ui::menu_area(area, *at, &menu_labels(app)), i).as_position()
}

fn pick(app: &mut App, label: &str) {
    pick_in(app, label, AREA);
}

fn pick_in(app: &mut App, label: &str, area: Rect) {
    let i = menu_labels(app).iter().position(|l| l == label).expect("the menu has the item");
    let pos = menu_item_in(app, i, area);
    click_in(app, pos, area);
}

fn from_more(app: &mut App, entry: &str) {
    let more = app_areas(app).more;
    click(app, more.as_position());
    pick(app, entry);
}

#[cfg(unix)]
fn click_pill(app: &mut App, pane: u64, pill: usize) {
    let shown = app.tab().expect("a tab").shown(app.layout(AREA).pane);
    let leaf = shown.into_iter().find_map(|(id, leaf)| (id == pane).then_some(leaf)).expect("the pane is shown");
    let row = ui::split_footer(leaf, true).1.expect("the pane has a row");
    let pills = app.pane_pills(app.projects.pane_by(pane).expect("the pane")).pills;
    let (_, rect, _) = ui::pill_rects(row, &pills).swap_remove(pill);
    click(app, rect.as_position());
}

#[cfg(unix)]
fn plain(projects: usize) -> Vec<SidebarRow> {
    ui::sidebar_rows(&vec![None; projects], &[])
}

#[cfg(unix)]
fn new_project_pos(app: &App) -> Position {
    ui::new_project_button(list(), 1, &app.sidebar_rows()).as_position()
}

#[cfg(unix)]
fn click_new_project(app: &mut App) {
    let new = new_project_pos(app);
    click(app, new);
    pick(app, "open project");
}

#[cfg(unix)]
fn workspace_labels(app: &App) -> Vec<String> {
    app.projects[app.active].workspaces.iter().map(Workspace::label).collect()
}

#[cfg(unix)]
fn with_worktrees_config() -> (TempDir, TempDir, PathBuf) {
    let (worktrees, config) = (TempDir::new(), TempDir::new());
    let worktrees_dir = worktrees.path().display().to_string();
    let config_path = write_config(config.path(), &Config { worktrees_dir, ..Config::default() });
    (worktrees, config, config_path)
}

fn branch_exists(repo: &Path, branch: &str) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")])
        .status()
        .expect("run git")
        .success()
}

mod account_pills;
#[cfg(unix)]
mod account_restart;
mod accounts;
mod accounts_page;
mod against_base;
mod agent_sleep;
mod agent_status;
mod bots;
mod click_outside;
mod close_agent;
mod closed_agents;
mod compact;
mod context_menu;
mod context_menus;
mod dispatch;
mod groups;
mod icon_bar;
mod icons;
mod keys;
mod lock_text;
#[cfg(unix)]
mod machine_links;
mod machines;
mod merge_requests;
mod merged_pull_requests;
mod muted_text;
mod opening;
mod pane_footer;
mod phone_app;
mod picker;
mod plugin_buttons;
mod plugin_popup;
mod plugins;
mod ports_dialog;
mod pressure;
mod processes_dialog;
mod project_settings;
mod projects;
mod remove_worktree;
mod rename;
mod reorder;
mod resize_columns;
mod restore;
mod scrollback;
mod search;
mod search_sessions;
mod search_settings;
mod section_folds;
mod select_text;
mod settings;
mod share_settings;
mod shell_setting;
mod shortcuts;
mod shows;
mod sidebar_clicks;
mod sidebar_scroll;
mod splits;
mod stacked_sidebar;
mod star_prompt;
mod start_flow_dialog;
mod tab_bar;
mod tabs;
mod tour;
mod tree_sidebar;
mod workspace_folds;
mod workspace_text;
mod workspaces;
mod worktree_builds;
mod worktrees_dialog;

#[cfg(unix)]
#[test]
fn resize_fits_terminals_to_the_pane() {
    let (mut app, _rx) = app();
    app.resize(Rect::new(0, 0, 100, 10));
    assert_eq!(
        term(&app, 0).emulator.size().expect("size"),
        (10, 100 - ui::SIDEBAR_WIDTH - ui::WORKSPACES_WIDTH - ui::PANE_PADDING)
    );
}

mod bugs;
mod changes_panel;
mod control_requests;
mod esc_closes_the_side_panel;
mod files_panel;
mod flow_end;
mod flow_panel;
mod flow_runs;
mod flows_dialog;
mod fresh_dialogs;
mod issue_account;
mod issue_asana;
mod issue_list;
mod issue_naming;
mod path_links;
mod pull_request_stacks;
mod pull_requests;
mod queue;
mod queue_result_dialog;
mod queue_results;
mod recap_panel;
mod remote_access;
mod restarting;
mod shared_files;
mod todo_panel;
mod trace;
mod updates;
mod usage_modal;
