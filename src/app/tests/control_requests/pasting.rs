use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rstest::rstest;
use serde_json::{Value, json};

use super::agents::showing_a_panel;
use super::driving::{hidden_tab, raw_cat};
use super::*;
use crate::app::files_panel::FilesEvent;
use crate::project::Hierarchy;

pub(super) fn encoded(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub(super) fn keeping(app: &mut App) -> TempDir {
    let temp = TempDir::new();
    app.set_pasted_dir(&temp.path().join("pasted"));
    temp
}

pub(super) fn quiet_cat_pane(app: &mut App, rx: &Receiver<AppEvent>) -> u64 {
    cat_with(app, rx, "stty -echo; ")
}

pub(super) fn cat_with(app: &mut App, rx: &Receiver<AppEvent>, before: &str) -> u64 {
    let id = first(app);
    type_line(app, &format!("{before}echo cat-\"\"starts; cat -v"));
    pump_until(app, rx, "cat runs", |a| pane_screen(a, id).contains("cat-starts"));
    pump_until(app, rx, "cat is in the foreground", |a| pane(a, id).program(&a.config).as_deref() == Some("cat"));
    id
}

pub(super) fn pasted_file(app: &mut App, rx: &Receiver<AppEvent>, id: u64) -> (u64, String) {
    let reply = asked(app, rx, "paste-file", &json!({"pane": id, "name": "shot.png", "data": encoded(b"png")}))
        .expect("pasted");
    let path = reply["path"].as_str().expect("path").to_string();
    (reply["paste"].as_u64().expect("its paste"), path)
}

fn folders(temp: &TempDir) -> Vec<PathBuf> {
    std::fs::read_dir(temp.path().join("pasted"))
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

#[test]
fn a_pasted_file_is_kept_and_its_path_pasted() {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let id = first(&app);
    raw_cat(&mut app, &rx, id, "printf '\\033[?2004h'; ");

    let reply =
        asked(&mut app, &rx, "paste-file", &json!({"pane": id, "name": "My shot.png", "data": encoded(b"hello")}))
            .expect("pasted");

    let path = PathBuf::from(reply["path"].as_str().expect("path"));
    assert_eq!((reply["pane"].as_u64(), reply["bytes"].as_u64()), (Some(id), Some(5)));
    assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("My-shot.png"));
    assert!(path.starts_with(temp.path().join("pasted")), "{path:?}");
    assert_eq!(std::fs::read(&path).expect("file"), b"hello");
    let mode = |p: &Path| std::fs::metadata(p).expect("metadata").permissions().mode() & 0o777;
    assert_eq!((mode(&path), mode(path.parent().expect("folder"))), (0o600, 0o700));
    let shows = format!("^[[200~{} ^[[201~", path.display());
    pump_until(&mut app, &rx, "the path is pasted", |a| pane_screen(a, id).contains("^[[200~"));
    let screen = pane_screen(&app, id);
    let flat: String = screen.split_whitespace().collect();
    let expected: String = shows.split_whitespace().collect();
    assert!(flat.contains(&expected), "{screen}");
}

#[test]
fn a_paste_from_an_earlier_boot_keeps_nothing_and_pastes_nothing() {
    let (mut app, _rx) = app();
    let temp = keeping(&mut app);
    let id = first(&app);
    let args = json!({"pane": id, "name": "a.png", "data": encoded(b"hi")});

    let refusal = call_as(&mut app, "paste-file", &args, Some("1-other")).expect_err("refused");

    assert_eq!(refusal.code, "stale-boot");
    assert_eq!(folders(&temp), Vec::<PathBuf>::new());
    assert!(pane(&app, id).input_at.is_none());
}

#[rstest]
#[case::no_pane(json!({"data": "aGk="}), "malformed")]
#[case::unknown_pane(json!({"pane": 99999, "data": "aGk="}), "not-found")]
#[case::empty_data(json!({"pane": "FIRST", "name": "a", "data": ""}), "malformed")]
#[case::an_undo_with_data(json!({"pane": "FIRST", "undo": "/s/a.png", "data": "aGk="}), "malformed")]
#[case::an_undo_with_a_name(json!({"pane": "FIRST", "undo": "/s/a.png", "name": "a.png"}), "malformed")]
#[case::an_empty_undo(json!({"pane": "FIRST", "undo": ""}), "malformed")]
#[case::an_undo_in_an_unknown_pane(json!({"pane": 99999, "undo": "/s/a.png"}), "not-found")]
fn what_cannot_be_pasted_is_refused_at_once(#[case] mut args: Value, #[case] code: &str) {
    let (mut app, _rx) = app();
    let _temp = keeping(&mut app);
    if args["pane"] == "FIRST" {
        args["pane"] = json!(first(&app));
    }

    let refusal = refused(&mut app, "paste-file", &args);

    assert_eq!(refusal.code, code, "{}", refusal.message);
}

#[test]
fn a_server_without_a_folder_says_so() {
    let (mut app, _rx) = app();
    let id = first(&app);

    let refusal = refused(&mut app, "paste-file", &json!({"pane": id, "data": "aGk="}));

    assert_eq!(refusal.code, "failed");
    assert!(refusal.message.contains("keeps no pasted files"), "{}", refusal.message);
}

#[test]
fn bytes_that_are_not_base64_are_refused_from_the_job_and_leave_nothing() {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let id = first(&app);

    let refusal = asked(&mut app, &rx, "paste-file", &json!({"pane": id, "data": "%%%"})).expect_err("refused");

    assert_eq!(refusal.code, "malformed", "{}", refusal.message);
    assert_eq!(folders(&temp), Vec::<PathBuf>::new());
}

#[test]
fn the_folder_goes_when_its_pane_closes() {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let hidden = hidden_tab(&mut app);
    let reply = asked(&mut app, &rx, "paste-file", &json!({"pane": hidden, "name": "a.txt", "data": encoded(b"x")}))
        .expect("pasted");
    let path = PathBuf::from(reply["path"].as_str().expect("path"));
    assert!(path.exists());
    let tab = app.projects.tab_of_pane(hidden).map(|at| app.projects.tab(at).id).expect("its tab");

    ok(&mut app, "close", &json!({"item": {"tab": tab}}));

    wait_until("the folder is removed", || {
        app.refresh(Instant::now());
        drain(&mut app, &rx);
        folders(&temp).is_empty()
    });
}

#[test]
fn an_old_folder_stays_while_its_pane_is_open() {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let hidden = hidden_tab(&mut app);
    let paste = |app: &mut App, name: &str| {
        let reply = asked(app, &rx, "paste-file", &json!({"pane": hidden, "name": name, "data": encoded(b"x")}))
            .expect("pasted");
        PathBuf::from(reply["path"].as_str().expect("path"))
    };
    let first = paste(&mut app, "a.txt");
    let folder = first.parent().expect("its folder").to_path_buf();
    let long_ago = SystemTime::now() - crate::files::pasted::KEEP_FOR - Duration::from_hours(1);
    std::fs::File::open(&folder).expect("the folder").set_modified(long_ago).expect("an old time");

    paste(&mut app, "b.txt");

    assert!(first.exists(), "{:?}", folders(&temp));
}

#[test]
fn nothing_is_pasted_for_a_client_that_left() {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let id = first(&app);
    let text = json!({"contract": 1, "command": "paste-file", "args": {"pane": id, "data": encoded(b"x")}}).to_string();

    app.request(CLIENT, &text, Some(AREA), Instant::now());
    app.forget(CLIENT);

    loop {
        let event = rx.recv_timeout(Duration::from_secs(30)).expect("the job's answer");
        let stored = matches!(event, AppEvent::Files(FilesEvent::Stored { .. }));
        app.handle_event(event, AREA).expect("handle event");
        if stored {
            break;
        }
    }
    wait_until("the folder is removed", || folders(&temp).is_empty());
    assert!(pane(&app, id).input_at.is_none());
}

fn take_back(app: &mut App, id: u64, path: &str) -> Value {
    ok(app, "paste-file", &json!({"pane": id, "undo": path}))
}

fn flat(app: &App, id: u64) -> String {
    pane_screen(app, id).split_whitespace().collect()
}

struct Pasting {
    app: App,
    rx: Receiver<AppEvent>,
    temp: TempDir,
    id: u64,
    paste: u64,
    path: String,
}

fn cat_pasted() -> Pasting {
    let (mut app, rx) = app();
    let temp = keeping(&mut app);
    let id = quiet_cat_pane(&mut app, &rx);
    let (paste, path) = pasted_file(&mut app, &rx, id);
    Pasting { app, rx, temp, id, paste, path }
}

#[test]
fn a_pasted_file_is_taken_back_and_its_folder_removed() {
    let Pasting { mut app, rx, temp, id, path, .. } = cat_pasted();

    let said = take_back(&mut app, id, &path);

    assert_eq!(said, json!({"pane": id, "path": path, "removed": true, "why": null}));
    wait_until("the folder is removed", || folders(&temp).is_empty());
    ask(&mut app, None, send_text(id, "after", true, false));
    done(answered(&mut app, &rx, "the next line goes out"));
    pump_until(&mut app, &rx, "cat reads the line", |a| flat(a, id).contains("after"));
    assert!(!flat(&app, id).contains("shot.png"), "{}", pane_screen(&app, id));
}

#[test]
fn a_send_held_by_the_paste_goes_out_once_it_is_taken_back() {
    let Pasting { mut app, rx, temp: _temp, id, path, .. } = cat_pasted();
    ask(&mut app, None, send_text(id, "theirs", true, false));
    app.refresh(Instant::now());
    assert_eq!(app.held_sends(id), 1, "the paste holds the send");

    take_back(&mut app, id, &path);

    done(answered(&mut app, &rx, "the held send goes out"));
    pump_until(&mut app, &rx, "cat reads the send alone", |a| flat(a, id).contains("theirs"));
    assert!(!flat(&app, id).contains("shot.png"), "{}", pane_screen(&app, id));
}

#[test]
fn text_typed_after_the_paste_keeps_it() {
    let Pasting { mut app, rx, temp, id, path, .. } = cat_pasted();
    type_text(&mut app, "x");

    let said = take_back(&mut app, id, &path);

    assert_eq!(said["why"], json!("typed"), "{said}");
    assert_eq!(folders(&temp).len(), 1);
    send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let line = format!("{path}x");
    pump_until(&mut app, &rx, "cat reads the path and the x", |a| flat(a, id).contains(&line));
}

#[test]
fn a_path_already_sent_is_not_taken_back() {
    let Pasting { mut app, rx, temp, id, paste, path } = cat_pasted();
    let send = wire::SendText {
        pane: Some(id),
        text: Some("what".into()),
        enter: true,
        after_paste: vec![paste],
        ..wire::SendText::default()
    };
    ask(&mut app, None, Command::Send(send));
    done(answered(&mut app, &rx, "the line is entered"));

    let said = take_back(&mut app, id, &path);

    assert_eq!(said["why"], json!("not-draft"), "{said}");
    assert_eq!(folders(&temp).len(), 1);
}

#[rstest]
#[case::enter(&["enter"])]
#[case::a_key(&["x"])]
fn keys_written_after_the_paste_keep_it(#[case] keys: &[&str]) {
    let Pasting { mut app, rx: _rx, temp, id, path, .. } = cat_pasted();
    ok(&mut app, "keys", &json!({"pane": id, "keys": keys}));
    let before = pane(&app, id).input_at;

    let said = take_back(&mut app, id, &path);

    assert_eq!(said["why"], json!("typed"), "{said}");
    assert_eq!(folders(&temp).len(), 1);
    assert_eq!(pane(&app, id).input_at, before, "no Backspace is written");
}

#[test]
fn text_sent_after_the_paste_without_enter_keeps_it() {
    let Pasting { mut app, rx, temp, id, paste, path } = cat_pasted();
    let send = wire::SendText {
        pane: Some(id),
        text: Some("what".into()),
        after_paste: vec![paste],
        ..wire::SendText::default()
    };
    ask(&mut app, None, Command::Send(send));
    done(answered(&mut app, &rx, "the text is written"));

    let said = take_back(&mut app, id, &path);

    assert_eq!(said["why"], json!("typed"), "{said}");
    assert_eq!(folders(&temp).len(), 1);
    send_key(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let line = format!("{path}what");
    pump_until(&mut app, &rx, "cat reads the path and the text", |a| flat(a, id).contains(&line));
}

#[test]
fn an_undo_from_an_earlier_boot_touches_nothing() {
    let Pasting { mut app, rx: _rx, temp, id, path, .. } = cat_pasted();
    let before = pane(&app, id).input_at;

    let refusal =
        call_as(&mut app, "paste-file", &json!({"pane": id, "undo": path}), Some("1-other")).expect_err("refused");

    assert_eq!(refusal.code, "stale-boot");
    assert_eq!((folders(&temp).len(), pane(&app, id).input_at), (1, before));
}

fn attaching() -> (Agent, u64, TempDir) {
    let mut agent = Agent::running(FakeClaude::ATTACHING);
    let temp = keeping(&mut agent.app);
    let id = agent.start(None);
    agent.refreshing("its input box is seen", |a| pane(a, id).input_seen.is_some());
    (agent, id, temp)
}

fn attached(agent: &mut Agent, id: u64, n: u32) -> String {
    let (_, path) = pasted_file(&mut agent.app, &agent.rx, id);
    let chip = format!("[Image #{n}]");
    agent.refreshing("the box shows the attachment", |a| pane_screen(a, id).contains(&chip));
    path
}

fn box_line(app: &App, id: u64) -> String {
    let screen = pane_screen(app, id).replace('\u{a0}', " ");
    screen.lines().find(|line| line.starts_with('❯')).unwrap_or_default().trim_end().to_string()
}

#[test]
fn claude_codes_attachment_is_taken_back() {
    let (mut agent, id, temp) = attaching();
    let path = attached(&mut agent, id, 1);

    let said = take_back(&mut agent.app, id, &path);

    assert_eq!(said["removed"], json!(true), "{said}");
    agent.refreshing("the box is empty", |a| box_line(a, id) == "❯");
    wait_until("the folder is removed", || folders(&temp).is_empty());
    assert!(!agent.app.report(None).panes().iter().any(|row| row.draft), "the draft ended");
}

#[test]
fn only_the_last_of_two_attachments_is_taken_back() {
    let (mut agent, id, _temp) = attaching();
    let first = attached(&mut agent, id, 1);
    let second = attached(&mut agent, id, 2);

    assert_eq!(take_back(&mut agent.app, id, &first)["why"], json!("not-last"));
    assert_eq!(box_line(&agent.app, id), "❯ [Image #1] [Image #2]");
    assert_eq!(take_back(&mut agent.app, id, &second)["removed"], json!(true));
    agent.refreshing("the second goes", |a| box_line(a, id) == "❯ [Image #1]");
    assert_eq!(take_back(&mut agent.app, id, &first)["removed"], json!(true));
    agent.refreshing("the box is empty", |a| box_line(a, id) == "❯");
}

#[rstest]
#[case::the_box_ends_with_something_else(false)]
#[case::a_panel(true)]
fn a_box_that_does_not_end_with_the_file_is_left_alone(#[case] panel: bool) {
    let mut agent = Agent::new();
    let _temp = keeping(&mut agent.app);
    let id = if panel { showing_a_panel(&mut agent) } else { agent.start(None) };
    agent.refreshing("its input box is seen", |a| pane(a, id).input_seen.is_some());
    let (_, path) = pasted_file(&mut agent.app, &agent.rx, id);
    agent.refreshing("the path is echoed", |a| flat(a, id).contains("shot.png"));
    let before = pane(&agent.app, id).input_at;

    let said = take_back(&mut agent.app, id, &path);

    assert_eq!(said["why"], json!("not-shown"), "{said}");
    assert_eq!(pane(&agent.app, id).input_at, before, "nothing was typed");
}
