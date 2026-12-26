use super::*;
use crate::accounts::add;
use crate::agents::Known;
use crate::agents::codex::fake::{FakeCodex, daemon_excluded_env};
use crate::control::PaneInfo;
use crate::test_util::{link_folder, write_executable};

const A: &str = "019a1234-5678-7000-8000-000000000001";
const B: &str = "019a1234-5678-7000-8000-000000000002";

struct Pair {
    fake: FakeCodex,
    project: TempDir,
    shell: PathBuf,
    first: PathBuf,
    second: PathBuf,
}

impl Pair {
    fn new() -> Self {
        let fake = FakeCodex::new(A, "gpt-5.4", false);
        let project = TempDir::new();
        let shell = fake.home.join("shell");
        let home = fake.home.join("system");
        std::fs::create_dir(&home).expect("system home");
        link_folder(&fake.home, &home.join(".codex"));
        link_folder(&fake.home, &home.join("codex"));
        let quoted = agents::quote(&home.to_string_lossy());
        let unset = daemon_excluded_env().join(" ");
        let script = format!("#!/bin/sh\nexport HOME={quoted}\nunset CODEX_HOME {unset}\nexec /bin/sh\n");
        write_executable(&shell, &script);
        let first = fake.native("alpha");
        let second = fake.native("beta");
        for (path, id, message) in [
            (&fake.rollout, A, "alpha"),
            (&fake.rollout.with_file_name(format!("rollout-2026-10-05T12-00-00-{B}.jsonl")), B, "beta"),
        ] {
            let text = concat_fixture(id, message);
            std::fs::write(path, text).expect("write synthetic rollout");
        }
        Self { fake, project, shell, first, second }
    }

    fn app(&self, resume: bool) -> (App, Receiver<AppEvent>) {
        let (mut app, rx) = new_app_with_shell(self.shell.to_str().expect("shell"), self.fake.home.join("config.json"));
        app.set_default_homes(self.shell.parent().expect("fake directory").join("system").as_path());
        app.config.resume_agents = resume;
        app.config.agent_commands.insert("codex".into(), self.first.display().to_string());
        (app, rx)
    }

    fn opened(&self, resume: bool) -> (App, Receiver<AppEvent>) {
        let (mut app, rx) = self.app(resume);
        app.open_project(self.project.path().into(), AREA).expect("open project");
        (app, rx)
    }

    fn restored(&self, saved: &State, resume: bool) -> (App, Receiver<AppEvent>) {
        let (mut app, rx) = self.app(resume);
        assert!(app.restore(saved, AREA));
        (app, rx)
    }

    fn launch(app: &mut App, name: &str, path: &Path, args: &str) -> u64 {
        Self::launch_line(app, name, &format!("{} {args}", agents::quote(&path.to_string_lossy())))
    }

    fn launch_line(app: &mut App, name: &str, line: &str) -> u64 {
        let at = app.push_tab(workspace_at(app, 0, 0), AREA, Some(name.into())).expect("named tab");
        app.show_tab(at);
        let term = app.term_mut().expect("tab pane");
        assert!(term.write(format!("{line}\n").as_bytes()));
        term.id
    }

    fn rollout_b(&self) -> PathBuf {
        self.fake.rollout.with_file_name(format!("rollout-2026-10-05T12-00-00-{B}.jsonl"))
    }
}

fn concat_fixture(id: &str, message: &str) -> String {
    let context = crate::test_util::fixture!("codex/0.160.0/context.jsonl");
    let prompt = crate::test_util::fixture!("codex/0.160.0/user-message.jsonl");
    format!("{context}{prompt}").replace(A, id).replace("Add tests for the login form", message)
}

fn known(app: &App, pane: u64) -> bool {
    app.projects.pane_by(pane).is_some_and(|term| {
        term.context.kind() == Some(Known::Codex)
            && term.agent_pid.is_some_and(|pid| process::env(pid).iter().any(|(key, _)| key == "HOME"))
    })
}

fn pane(app: &App, name: &str) -> PaneInfo {
    app.report(None)
        .projects
        .into_iter()
        .flat_map(|project| project.workspaces)
        .flat_map(|workspace| workspace.tabs)
        .find(|tab| tab.custom_name.as_deref() == Some(name))
        .expect("named tab")
        .panes
        .remove(0)
}

fn seen(app: &App, name: &str, id: &str, message: &str, resumes: bool) {
    let pane = pane(app, name);
    assert_eq!((pane.conversation.as_deref(), pane.resumes), (Some(id), resumes));
    let term = app.projects.pane_by(pane.id).expect("named pane");
    let record = term.context.record_for(Known::Codex).expect("identifiable rollout");
    let mut messages = Vec::new();
    record
        .said(&mut |line| {
            messages.push(line.said.text);
            true
        })
        .expect("read history");
    assert_eq!(messages, [message]);
}

fn save(app: &App) -> State {
    serde_json::from_slice(&serde_json::to_vec(&app.state()).expect("serialize state")).expect("deserialize state")
}

fn agent_saved<'a>(saved: &'a State, name: &str) -> Option<&'a AgentState> {
    saved.projects[0].workspaces[0].tabs.iter().find(|tab| tab.name.as_deref() == Some(name))?.panes[0].agent.as_ref()
}

fn wait_for_pair(app: &mut App, rx: &Receiver<AppEvent>) {
    refreshing(app, rx, "both known Codex panes have their own conversation", |app| {
        pane(app, "existing").conversation.as_deref() == Some(A)
            && pane(app, "fresh").conversation.as_deref() == Some(B)
    });
}

fn check_saved(app: &App) -> State {
    let state = save(app);
    for (name, id, mode) in [("existing", A, Some("read only")), ("fresh", B, None)] {
        let saved = agent_saved(&state, name).expect("pane's saved agent");
        assert_eq!((saved.conversation.as_str(), saved.mode.as_deref(), saved.account.as_deref()), (id, mode, None));
    }
    state
}

fn resume_command(app: &App, name: &str, path: &Path, expected: &[&str]) {
    let argv = process::args(client_pid(app, name));
    assert_eq!(argv.first().map(Path::new), Some(path));
    assert_eq!(&argv[1..], expected);
}

#[test]
#[cfg(target_os = "macos")]
fn codex_chats_return_to_their_original_tabs() {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&pair.fake.rollout, &pair.rollout_b()]);
    let a = Pair::launch(&mut app, "existing", &pair.first, &format!("resume --sandbox read-only {A}"));
    let b = Pair::launch(&mut app, "fresh", &pair.second, "");
    refreshing(&mut app, &rx, "both separate native Codex clients are recognized", |a_app| {
        known(a_app, a) && known(a_app, b)
    });
    let second = app.projects.pane_by_mut(b).expect("fresh pane");
    let pid = second.agent_pid.expect("native pid");
    assert_ne!(client_pid(&app, "existing"), pid);
    app.projects.pane_by_mut(b).expect("fresh pane").feed(&agents::codex::fake::registration(pid, &pair.second, B));
    wait_for_pair(&mut app, &rx);
    seen(&app, "existing", A, "alpha", true);
    seen(&app, "fresh", B, "beta", true);
    let existing = app.projects.tab_of_pane(a).expect("existing tab");
    let fresh = app.projects.tab_of_pane(b).expect("fresh tab");
    app.move_tab(fresh, existing.index());
    app.jump_to_pane(a);
    let saved = check_saved(&app);
    drop(app);

    let (mut back, rx) = pair.restored(&saved, true);
    wait_for_pair(&mut back, &rx);
    resume_command(&back, "existing", &pair.first, &["resume", "--sandbox", "read-only", A]);
    resume_command(&back, "fresh", &pair.first, &["resume", B]);
    back.refresh(Instant::now() + RESUME_GRACE + Duration::from_secs(1));
    seen(&back, "existing", A, "alpha", true);
    seen(&back, "fresh", B, "beta", true);
    check_saved(&back);
}

#[rstest::rstest]
#[case::available(true)]
#[case::opt_out(false)]
fn two_explicit_resumes_have_separate_histories_even_with_the_same_daemon(#[case] auto_resume: bool) {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(auto_resume);
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&pair.fake.rollout, &pair.rollout_b()]);
    Pair::launch(&mut app, "existing", &pair.first, &format!("resume --sandbox read-only {A}"));
    Pair::launch(&mut app, "fresh", &pair.second, &format!("resume {B}"));
    wait_for_pair(&mut app, &rx);
    seen(&app, "existing", A, "alpha", auto_resume);
    seen(&app, "fresh", B, "beta", auto_resume);
    let saved = check_saved(&app);
    drop(app);

    let (mut back, rx) = pair.restored(&saved, auto_resume);
    if auto_resume {
        wait_for_pair(&mut back, &rx);
        seen(&back, "existing", A, "alpha", true);
        seen(&back, "fresh", B, "beta", true);
    } else {
        assert_idle_shell(&mut back, &rx, "existing");
        assert_idle_shell(&mut back, &rx, "fresh");
    }
}

#[rstest::rstest]
#[case::literal_prompt(("", " -- --dangerously-bypass-approvals-and-sandbox"), None)]
#[case::genuine_option(
    ("--dangerously-bypass-approvals-and-sandbox ", ""),
    Some(("no sandbox, no approvals (dangerous)", "--dangerously-bypass-approvals-and-sandbox"))
)]
fn only_an_option_given_to_codex_returns_as_its_mode(
    #[case] (before, after): (&str, &str),
    #[case] mode: Option<(&str, &str)>,
) {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve(pair.project.path());
    let words = format!("resume {before}{A}{after}");
    Pair::launch(&mut app, "existing", &pair.first, &words);
    refreshing(&mut app, &rx, "the explicit conversation is known", |a| pane(a, "existing").resumes);
    resume_command(&app, "existing", &pair.first, &words.split(' ').collect::<Vec<_>>());
    let saved = save(&app);
    let agent = agent_saved(&saved, "existing").expect("saved agent");
    assert_eq!((agent.conversation.as_str(), agent.mode.as_deref()), (A, mode.map(|(name, _)| name)));
    drop(app);

    let (mut back, rx) = pair.restored(&saved, true);
    refreshing(&mut back, &rx, "the conversation returns", |a| pane(a, "existing").conversation.as_deref() == Some(A));
    let resumed: Vec<&str> = ["resume"].into_iter().chain(mode.map(|(_, flag)| flag)).chain([A]).collect();
    resume_command(&back, "existing", &pair.first, &resumed);
    seen(&back, "existing", A, "alpha", true);
}

fn assert_idle_shell(app: &mut App, rx: &Receiver<AppEvent>, name: &str) {
    refreshing(app, rx, "restored pane is at a shell prompt", |a| pane(a, name).at_prompt == Some(true));
    let status = pane(app, name);
    assert_eq!((status.agent, status.conversation, status.resumes, status.resuming), (None, None, false, false));
    assert!(agent_saved(&save(app), name).is_none());
}

#[test]
fn an_unproven_pane_stays_unknown_while_the_proven_one_is_restored() {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&pair.fake.rollout, &pair.rollout_b()]);
    let a = Pair::launch(&mut app, "existing", &pair.first, &format!("resume {A}"));
    let b = Pair::launch(&mut app, "fresh", &pair.second, "");
    refreshing(&mut app, &rx, "the native clients are present and only the explicit resume is known", |app| {
        known(app, a) && known(app, b) && pane(app, "existing").conversation.as_deref() == Some(A)
    });
    assert_eq!(pane(&app, "fresh").conversation, None);
    let saved = save(&app);
    assert!(agent_saved(&saved, "fresh").is_none());
    drop(app);

    let (mut back, rx) = pair.restored(&saved, true);
    assert_idle_shell(&mut back, &rx, "fresh");
    refreshing(&mut back, &rx, "the explicit resume returns", |app| {
        pane(app, "existing").conversation.as_deref() == Some(A)
    });
    seen(&back, "existing", A, "alpha", true);
}

#[rstest::rstest]
#[case::known_exits_first("existing", "fresh", false)]
#[case::unknown_exits_first("fresh", "existing", true)]
fn a_daemon_rollout_cannot_move_to_the_tab_that_survives_an_overlap(
    #[case] exits: &str,
    #[case] remains: &str,
    #[case] known: bool,
) {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve(pair.project.path());
    Pair::launch(&mut app, "existing", &pair.first, "");
    refreshing(&mut app, &rx, "the only native client is recognized", |a| {
        a.projects.pane_by(pane(a, "existing").id).is_some_and(|term| term.context.kind() == Some(Known::Codex))
    });
    refreshing(&mut app, &rx, "the only client gets its record", |a| {
        pair.fake.append("\n");
        pane(a, "existing").resumes
    });
    let fresh = Pair::launch(&mut app, "fresh", &pair.second, "");
    refreshing(&mut app, &rx, "both readers have observed the overlap", |a| {
        pane(a, "existing").conversation.is_none()
            && a.projects.pane_by(fresh).and_then(|term| term.context.codex_alone_after_conflict()) == Some(false)
    });
    pair.fake.append("\n");
    let closed = if exits == "existing" { &pair.first } else { &pair.second };
    std::fs::remove_file(closed.with_extension("hold")).expect("exit the synthetic client");
    wait_for_exit(&mut app, &rx, exits);
    check_overlap_survivor(&mut app, &rx, remains, known);
}

fn check_overlap_survivor(app: &mut App, rx: &Receiver<AppEvent>, name: &str, known: bool) {
    if known {
        refreshing(app, rx, "the known pane regains its own record", |a| pane(a, name).resumes);
        seen(app, name, A, "alpha", true);
        assert_eq!(agent_saved(&save(app), name).expect("saved agent").conversation, A);
    } else {
        wait_for_conflict_poll(app, rx, name, true);
        assert_unresolved(app, name);
    }
}

#[rstest::rstest]
#[case::bare("")]
#[case::prompt(" 'continue here'")]
fn a_fresh_pane_cannot_save_a_conversation_claimed_from_another_folder(#[case] prompt: &str) {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve(pair.project.path());
    let _elsewhere = launch_cross_folder_owner(&pair, &mut app, &rx, prompt);
    check_cross_folder_restore(&pair, (app, rx), (A, "alpha"), &pair.fake.rollout);
}

#[test]
#[cfg(target_os = "macos")]
fn a_fresh_pane_cannot_save_a_conversation_reported_by_an_owner_in_another_folder() {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let beta = pair.rollout_b();
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&pair.fake.rollout, &beta]);
    let _elsewhere = launch_cross_folder_owner(&pair, &mut app, &rx, "");
    let pid = client_pid(&app, "existing");
    let owner = pane(&app, "existing").id;
    app.projects.pane_by_mut(owner).expect("owner pane").feed(&agents::codex::fake::registration(pid, &pair.first, B));
    refreshing(&mut app, &rx, "the owner now reports beta", |a| pane(a, "existing").conversation.as_deref() == Some(B));
    std::fs::File::open(&pair.fake.rollout)
        .expect("open alpha")
        .set_modified(std::time::UNIX_EPOCH)
        .expect("make only beta recent");
    check_cross_folder_restore(&pair, (app, rx), (B, "beta"), &beta);
}

fn launch_cross_folder_owner(pair: &Pair, app: &mut App, rx: &Receiver<AppEvent>, prompt: &str) -> TempDir {
    let elsewhere = TempDir::new();
    let line = format!(
        "cd {} && {} resume {A}{prompt}",
        agents::quote(&elsewhere.path().to_string_lossy()),
        agents::quote(&pair.first.to_string_lossy())
    );
    Pair::launch_line(app, "existing", &line);
    refreshing(app, rx, "the resumed conversation is known in the other folder", |a| pane(a, "existing").resumes);
    assert_eq!(process::cwd(client_pid(app, "existing")).as_deref(), Some(elsewhere.path()));
    seen(app, "existing", A, "alpha", true);
    elsewhere
}

fn check_cross_folder_restore(
    pair: &Pair,
    (mut app, rx): (App, Receiver<AppEvent>),
    (id, message): (&str, &str),
    rollout: &Path,
) {
    std::fs::File::open(rollout)
        .expect("open the held rollout")
        .set_modified(SystemTime::now() + Duration::from_secs(60))
        .expect("make the held rollout recent for the fresh client");
    Pair::launch(&mut app, "fresh", &pair.second, "");
    wait_for_conflict_poll(&mut app, &rx, "fresh", false);
    assert_unresolved(&app, "fresh");
    seen(&app, "existing", id, message, true);
    let saved = save(&app);
    assert_eq!(agent_saved(&saved, "existing").expect("saved owner").conversation, id);
    crate::test_util::append(rollout, "\n");

    std::fs::remove_file(pair.first.with_extension("hold")).expect("exit the explicit client");
    wait_for_exit(&mut app, &rx, "existing");
    wait_for_conflict_poll(&mut app, &rx, "fresh", true);
    assert_unresolved(&app, "fresh");
    drop(app);

    std::fs::write(pair.first.with_extension("hold"), "").expect("hold the restored client");
    let (mut back, rx) = pair.restored(&saved, true);
    assert_idle_shell(&mut back, &rx, "fresh");
    refreshing(&mut back, &rx, "only the owner's original conversation returns", |a| {
        pane(a, "existing").conversation.as_deref() == Some(id)
    });
    seen(&back, "existing", id, message, true);
    resume_command(&back, "existing", &pair.first, &["resume", id]);
}

fn wait_for_exit(app: &mut App, rx: &Receiver<AppEvent>, name: &str) {
    refreshing(app, rx, "the watcher has cleared the closed client", |a| pane(a, name).agent.is_none());
    assert_idle_shell(app, rx, name);
}

fn wait_for_conflict_poll(app: &mut App, rx: &Receiver<AppEvent>, name: &str, alone: bool) {
    let id = pane(app, name).id;
    refreshing(app, rx, "the reader polled with the expected peers", |a| {
        a.projects.pane_by(id).and_then(|term| term.context.codex_alone_after_conflict()) == Some(alone)
    });
}

fn assert_unresolved(app: &App, name: &str) {
    let status = pane(app, name);
    assert_eq!((status.agent.as_deref(), status.conversation, status.resumes), (Some("codex"), None, false));
    let term = app.projects.pane_by(status.id).expect("unresolved pane");
    assert!(term.context.record_for(Known::Codex).is_none());
    assert!(agent_saved(&save(app), name).is_none());
}

#[test]
fn separate_named_accounts_keep_their_homes_and_a_removed_account_stays_closed() {
    let dir = TempDir::new();
    let project = TempDir::new();
    let config = dir.path().join("config.json");
    let (mut app, rx) = new_app(&config);
    let work = named_fake(&app, "work", A, "alpha");
    let personal = named_fake(&app, "personal", B, "beta");
    let _work_daemon = work.serve(project.path());
    let _personal_daemon = personal.serve(project.path());
    app.open_project(project.path().into(), AREA).expect("open project");
    launch_named(&mut app, "existing", &work, A);
    launch_named(&mut app, "fresh", &personal, B);
    wait_for_pair(&mut app, &rx);
    seen(&app, "existing", A, "alpha", true);
    seen(&app, "fresh", B, "beta", true);
    let saved = save(&app);
    assert_eq!(agent_saved(&saved, "existing").and_then(|agent| agent.account.as_deref()), Some("work"));
    assert_eq!(agent_saved(&saved, "fresh").and_then(|agent| agent.account.as_deref()), Some("personal"));
    drop(app);
    let (mut back, rx) = new_app(&config);
    back.config.agent_commands.insert("codex".into(), work.native("restored").display().to_string());
    assert!(back.restore(&saved, AREA));
    wait_for_pair(&mut back, &rx);
    assert_account(&back, "existing", &work.home);
    assert_account(&back, "fresh", &personal.home);
    drop(back);

    std::fs::rename(&personal.home, dir.path().join("removed-account")).expect("remove the synthetic account");
    let (mut back, rx) = new_app(&config);
    back.config.agent_commands.insert("codex".into(), work.native("restored").display().to_string());
    assert!(back.restore(&saved, AREA));
    assert_idle_shell(&mut back, &rx, "fresh");
    refreshing(&mut back, &rx, "the remaining account returned", |app| {
        pane(app, "existing").conversation.as_deref() == Some(A)
    });
    assert_account(&back, "existing", &work.home);
}

fn launch_named(app: &mut App, name: &str, fake: &FakeCodex, id: &str) {
    let client = fake.native("manual");
    let at = app.push_tab(workspace_at(app, 0, 0), AREA, Some(name.into())).expect("named tab");
    app.show_tab(at);
    let line = format!(
        "CODEX_HOME={} {} resume {id}",
        agents::quote(&fake.home.to_string_lossy()),
        agents::quote(&client.to_string_lossy())
    );
    type_line(app, &line);
}

fn named_fake(app: &App, name: &str, id: &str, message: &str) -> FakeCodex {
    let home = add(app.accounts.dir(), Known::Codex, name, None).expect("synthetic account");
    let fake = FakeCodex::new(id, "gpt-5.4", false).with_home(&home);
    std::fs::write(&fake.rollout, concat_fixture(id, message)).expect("write synthetic rollout");
    fake
}

fn assert_account(app: &App, tab: &str, home: &Path) {
    let client = client_pid(app, tab);
    assert!(process::env(client).iter().any(|(name, value)| name == "CODEX_HOME" && Path::new(value) == home));
}

fn client_pid(app: &App, tab: &str) -> i32 {
    app.projects.pane_by(pane(app, tab).id).and_then(|term| term.agent_pid).expect("native client PID")
}

#[test]
fn a_conversation_in_a_custom_home_does_not_resume_as_system() {
    let fake = FakeCodex::new(A, "gpt-5.4", false);
    let project = TempDir::new();
    let _daemon = fake.serve(project.path());
    let (mut app, rx) = new_app(fake.home.join("config.json"));
    app.open_project(project.path().into(), AREA).expect("open project");
    launch_named(&mut app, "manual", &fake, A);
    refreshing(&mut app, &rx, "the custom conversation is found", |a| {
        pane(a, "manual").conversation.as_deref() == Some(A)
    });
    assert_eq!(pane(&app, "manual").account.as_deref(), Some("custom"));
    assert!(!pane(&app, "manual").resumes);
    assert!(agent_saved(&save(&app), "manual").is_none());
}

#[rstest::rstest]
#[case::withdrawn(None)]
#[case::replaced(Some(B))]
#[cfg(target_os = "macos")]
fn a_switch_withdraws_the_old_resume_even_during_restart_grace(#[case] switch: Option<&str>) {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let _daemon = pair.fake.serve(pair.project.path());
    let pane_id = Pair::launch(&mut app, "existing", &pair.first, &format!("resume {A}"));
    refreshing(&mut app, &rx, "the explicit conversation is known", |app| pane(app, "existing").resumes);
    let pid = client_pid(&app, "existing");
    let term = app.projects.pane_by_mut(pane_id).expect("Codex pane");
    term.resuming = Some(Instant::now() + RESUME_GRACE);
    let frame = match switch {
        Some(id) => agents::codex::fake::registration(pid, &pair.first, id),
        None => agents::codex::fake::clear_registration(pid),
    };
    term.feed(&frame);
    let immediate = save(&app);
    assert!(agent_saved(&immediate, "existing").is_none());
    app.projects.pane_by_mut(pane_id).expect("Codex pane").feed(b"\x1bc");
    let reset = save(&app);
    assert!(agent_saved(&reset, "existing").is_none());
    let (mut back, events) = pair.restored(&reset, true);
    assert_idle_shell(&mut back, &events, "existing");
    refreshing(&mut app, &rx, "the report revokes the explicit ID", |app| {
        let status = pane(app, "existing");
        status.agent.as_deref() == Some("codex") && status.conversation.is_none() && !status.resumes
    });
    let term = app.projects.pane_by(pane_id).expect("Codex pane");
    assert!(term.context.record_for(Known::Codex).is_none());
    assert!(term.resuming.is_none());
    assert!(agent_saved(&save(&app), "existing").is_none());
}

#[test]
fn a_configured_client_with_another_name_can_resume_from_its_own_open_rollout() {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let client = pair.fake.direct_client("custom");
    let other = crate::test_util::fake_program(client.parent().expect("program folder"), "codex-local");
    for extension in ["hold", "files"] {
        std::fs::rename(client.with_extension(extension), other.with_extension(extension)).expect("client sidecar");
    }
    app.config.agent_commands.insert("codex".into(), other.display().to_string());
    Pair::launch(&mut app, "custom", &other, "");
    refreshing(&mut app, &rx, "the direct rollout is known", |a| pane(a, "custom").resumes);
    seen(&app, "custom", A, "alpha", true);
    assert_eq!(agent_saved(&save(&app), "custom").expect("saved").conversation, A);
}

fn write_new(path: &Path, (id, message): (&str, &str), folder: &Path) {
    let text = concat_fixture(id, message).replacen("2026-10-05T12:00:00.000Z", "9999-01-01T00:00:00.000Z", 1);
    std::fs::write(path, text.replace("/tmp/project", &folder.to_string_lossy())).expect("write a new chat");
}

#[test]
fn new_chats_in_two_folders_return_to_their_own_tabs() {
    let pair = Pair::new();
    let elsewhere = TempDir::new();
    let (mut app, rx) = pair.opened(true);
    let beta = pair.rollout_b();
    write_new(&pair.fake.rollout, (A, "alpha"), pair.project.path());
    write_new(&beta, (B, "beta"), elsewhere.path());
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&pair.fake.rollout, &beta]);
    Pair::launch(&mut app, "existing", &pair.first, "");
    let there = agents::quote(&elsewhere.path().to_string_lossy());
    let second = agents::quote(&pair.second.to_string_lossy());
    Pair::launch_line(&mut app, "fresh", &format!("cd {there} && {second}"));
    refreshing(&mut app, &rx, "each folder's chat is known", |a| {
        crate::test_util::append(&pair.fake.rollout, "\n");
        crate::test_util::append(&beta, "\n");
        pane(a, "existing").resumes && pane(a, "fresh").resumes
    });
    seen(&app, "existing", A, "alpha", true);
    seen(&app, "fresh", B, "beta", true);
    let saved = save(&app);
    drop(app);

    let (mut back, rx) = pair.restored(&saved, true);
    wait_for_pair(&mut back, &rx);
    resume_command(&back, "existing", &pair.first, &["resume", A]);
    resume_command(&back, "fresh", &pair.first, &["resume", B]);
}

#[test]
fn a_chat_started_after_a_resume_is_the_one_that_returns() {
    let pair = Pair::new();
    let (mut app, rx) = pair.opened(true);
    let beta = pair.rollout_b();
    write_new(&beta, (B, "beta"), pair.project.path());
    let daemon = pair.fake.serve(pair.project.path());
    Pair::launch(&mut app, "existing", &pair.first, &format!("resume {A}"));
    refreshing(&mut app, &rx, "the resumed chat is known", |a| pane(a, "existing").conversation.as_deref() == Some(A));
    drop(daemon);
    let _daemon = pair.fake.serve_roots(pair.project.path(), &[&beta]);
    refreshing(&mut app, &rx, "the new chat replaces it", |a| {
        crate::test_util::append(&beta, "\n");
        pane(a, "existing").conversation.as_deref() == Some(B)
    });
    let saved = save(&app);
    assert_eq!(agent_saved(&saved, "existing").expect("saved agent").conversation, B);
    drop(app);

    let (mut back, rx) = pair.restored(&saved, true);
    refreshing(&mut back, &rx, "the new chat returns", |a| pane(a, "existing").conversation.as_deref() == Some(B));
    resume_command(&back, "existing", &pair.first, &["resume", B]);
}
