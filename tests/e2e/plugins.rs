use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::machines::{VPS, reach};
use super::remote::{fake_ssh_to, ssh_runs};
use super::*;

const MANIFEST: &str = r#"id = "acme.e2e"
name = "E2E"
version = "0.1.0"
permissions = ["read"]

[[service]]
id = "serve"
command = ["./run", "service"]

[[window]]
id = "panel"
command = ["./run", "window"]

[[actions]]
id = "note"
title = "take a note"
contexts = ["pane", "tab"]
command = ["/bin/sh", "-c", "echo $$ > \"$CORNERCASE_PLUGIN_STATE/note\""]

[[actions]]
id = "fail"
title = "break"
contexts = ["pane"]
command = ["/bin/sh", "-c", "exit 3"]
"#;

fn plugin_folder(name: &str) -> TempDir {
    let dir = temp_dir_named(name);
    fill_plugin(&dir);
    dir
}

fn fill_plugin(dir: &Path) {
    std::fs::create_dir_all(dir).expect("plugin folder");
    std::fs::write(dir.join("cornercase-plugin.toml"), MANIFEST).expect("manifest");
    let run = dir.join("run");
    std::fs::write(&run, "#!/bin/sh\necho $$ > \"$CORNERCASE_PLUGIN_STATE/$1\"\nexec sleep 60\n").expect("script");
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).expect("executable");
}

fn pid_in(path: &Path) -> Option<i32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

pub(super) fn alive(pid: i32) -> bool {
    std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
}

fn wait_for_pid(path: &Path, what: &str) -> i32 {
    let mut found = None;
    wait_until(what, || {
        found = pid_in(path).filter(|pid| alive(*pid));
        found.is_some()
    });
    found.expect("a live pid")
}

fn assert_status_while_off(session: &Session) {
    let off: serde_json::Value = serde_json::from_str(&session.says(&["plugin", "status", "--json"])).expect("status");
    assert_eq!(off["plugins"][0]["state"], "off");
    assert_eq!(off["plugins"][0]["services"], serde_json::json!([]));
    assert!(off["problem"].is_null(), "{off}");
    assert!(off["revision"].as_u64().is_some(), "{off}");
    let text = session.says(&["plugin", "status"]);
    assert!(text.contains("acme.e2e  off  E2E 0.1.0"), "{text}");
}

fn assert_list_omits_service_state(session: &Session) {
    let json: serde_json::Value = serde_json::from_str(&session.says(&["plugin", "list", "--json"])).expect("json");
    assert_eq!(json["plugins"][0]["enabled"], true);
    assert!(json["plugins"][0].get("state").is_none(), "{json}");
    assert!(json["plugins"][0].get("services").is_none(), "{json}");
}

fn assert_status_shows_the_service(session: &Session, service: i32) {
    let status: serde_json::Value =
        serde_json::from_str(&session.says(&["plugin", "status", "--json"])).expect("status");
    let row = &status["plugins"][0]["services"][0];
    assert_eq!(status["plugins"][0]["state"], "on");
    assert_eq!(row["id"], "serve");
    assert_eq!(row["state"], "running");
    assert_eq!(row["pid"], service);
    let text = session.says(&["plugin", "status"]);
    assert!(text.contains("acme.e2e  on  E2E 0.1.0"), "{text}");
    assert!(text.contains(&format!("serve: running, pid {service}")), "{text}");
}

#[test]
fn a_linked_plugin_runs_once_it_is_enabled_and_stops_once_disabled() {
    let folder = plugin_folder(&format!("ccplug-{}", std::process::id()));
    let app = Harness::start();
    let path = folder.display().to_string();

    let linked = app.session.says(&["plugin", "link", &path]);
    let listed = app.session.says(&["plugin", "list"]);
    assert!(linked.starts_with("linked E2E 0.1.0 (acme.e2e), turned off"), "{linked}");
    assert!(listed.starts_with("acme.e2e  0.1.0  off  E2E"), "{listed}");
    assert!(listed.contains("runs 1 service, 1 window process"), "{listed}");
    assert_status_while_off(&app.session);

    let enabled = app.session.says(&["plugin", "enable", "acme.e2e"]);
    assert!(enabled.contains("runs as you"), "{enabled}");
    let state = app.session.dir.join("plugins/state/acme.e2e");
    let service = wait_for_pid(&state.join("service"), "the service starts");
    let window = wait_for_pid(&state.join("window"), "the window process starts");

    assert_list_omits_service_state(&app.session);
    assert_status_shows_the_service(&app.session, service);
    assert!(app.session.says(&["plugin", "logs", "acme.e2e"]).contains("service started"));

    app.session.says(&["plugin", "disable", "acme.e2e"]);
    wait_until("the plugin's processes stop", || !alive(service) && !alive(window));
}

#[test]
fn an_unknown_plugin_is_an_error() {
    let app = Harness::start();
    let out = app.session.cli(&["plugin", "enable", "acme.missing"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no plugin called `acme.missing`"), "{out:?}");
}

fn write_plugin(folder: &Path, version: &str) {
    let manifest = MANIFEST.replace("0.1.0", version);
    std::fs::write(folder.join("cornercase-plugin.toml"), manifest).expect("manifest");
}

fn plugin_repository(base: &Path) -> (PathBuf, PathBuf, String) {
    let work = base.join("work");
    std::fs::create_dir_all(&work).expect("work");
    git(&work, &["init", "--quiet", "--initial-branch=main"]);
    let folder = work.join("plugins/e2e");
    std::fs::create_dir_all(&folder).expect("plugin folder");
    write_plugin(&folder, "0.1.0");
    std::fs::write(folder.join("run"), "#!/bin/sh\nexec sleep 60\n").expect("script");
    std::fs::set_permissions(folder.join("run"), std::fs::Permissions::from_mode(0o755)).expect("executable");
    git(&work, &["add", "--all"]);
    git(&work, &["commit", "--quiet", "-m", "one"]);
    git(base, &["clone", "--quiet", "--bare", "work", "repo.git"]);
    let repo = base.join("repo.git").display().to_string();
    (work, folder, repo)
}

fn release(work: &Path, folder: &Path, repo: &str, version: &str) {
    write_plugin(folder, version);
    git(work, &["commit", "--quiet", "-am", version]);
    git(work, &["push", "--quiet", repo, "HEAD:main"]);
}

fn json_of(out: &std::process::Output) -> serde_json::Value {
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    serde_json::from_slice(&out.stdout).expect("one JSON object on standard output")
}

fn previewed(session: &Session, args: &[&str]) -> serde_json::Value {
    json_of(&session.cli(args))
}

fn assert_install_asks_first(session: &Session, plugin: &str) {
    let asked = session.cli(&["plugin", "install", plugin]);
    let (out, err) = (String::from_utf8_lossy(&asked.stdout), String::from_utf8_lossy(&asked.stderr));
    assert!(!asked.status.success(), "{out}{err}");
    assert!(out.contains("service serve: ./run service"), "{out}");
    assert!(err.contains("pass --yes"), "{err}");
    assert!(session.says(&["plugin", "list"]).starts_with("no plugins"));
}

fn assert_installed_and_current(session: &Session, plugin: &str, repo: &str) {
    let installed = session.says(&["plugin", "install", plugin, "--yes"]);
    assert!(installed.contains("installed E2E 0.1.0 (acme.e2e), turned off"), "{installed}");
    let listed = session.says(&["plugin", "list"]);
    assert!(listed.starts_with("acme.e2e  0.1.0  off  E2E"), "{listed}");
    assert!(listed.contains(&format!("installed from {repo}, folder plugins/e2e, at")), "{listed}");
    assert!(session.says(&["plugin", "update", "acme.e2e"]).contains("acme.e2e is up to date"));
}

#[test]
fn a_plugin_installs_from_a_repository_after_its_preview_updates_and_goes() {
    let base = temp_dir_named(&format!("ccinstall-{}", std::process::id()));
    let app = Harness::start();
    let (work, folder, repo) = plugin_repository(&base);
    let plugin = format!("{repo}//plugins/e2e");

    assert_install_asks_first(&app.session, &plugin);
    assert_installed_and_current(&app.session, &plugin, &repo);

    release(&work, &folder, &repo, "0.2.0");
    let updated = app.session.says(&["plugin", "update", "--yes"]);
    assert!(updated.contains("E2E 0.2.0 (acme.e2e)") && updated.contains("updated acme.e2e to 0.2.0"), "{updated}");

    let unlink = app.session.cli(&["plugin", "unlink", "acme.e2e"]);
    assert!(String::from_utf8_lossy(&unlink.stderr).contains("plugin remove acme.e2e"), "{unlink:?}");
    let removed = app.session.says(&["plugin", "remove", "acme.e2e"]);
    assert!(removed.starts_with("removed acme.e2e"), "{removed}");
    assert!(!app.session.dir.join("plugins/installed/acme.e2e").exists());
}

fn assert_previewed_without_installing(session: &Session, plugin: &str) -> String {
    let text = session.says(&["plugin", "install", plugin, "--preview"]);
    assert!(text.contains("service serve: ./run service") && text.contains("nothing was installed"), "{text}");
    let shown = previewed(session, &["plugin", "install", plugin, "--preview", "--json"]);
    assert_eq!(
        (&shown["id"], &shown["version"], &shown["subdir"]),
        (&"acme.e2e".into(), &"0.1.0".into(), &"plugins/e2e".into())
    );
    assert!(
        shown["runs"].as_array().is_some_and(|runs| runs.contains(&serde_json::json!({
            "entry": "service", "id": "serve", "command": ["./run", "service"]
        }))),
        "{shown}"
    );
    assert!(shown["replacing"].is_null());
    assert!(session.says(&["plugin", "list"]).starts_with("no plugins"));
    let staging = std::fs::read_dir(session.dir.join("plugins/installed/.staging")).map_or(0, Iterator::count);
    assert_eq!(staging, 0);
    shown["commit"].as_str().expect("a commit").to_string()
}

#[test]
fn a_program_previews_an_install_then_installs_only_the_commit_it_showed() {
    let base = temp_dir_named(&format!("ccpreview-{}", std::process::id()));
    let session = Session::new();
    let (work, folder, repo) = plugin_repository(&base);
    let plugin = format!("{repo}//plugins/e2e");
    let first = assert_previewed_without_installing(&session, &plugin);

    release(&work, &folder, &repo, "0.2.0");
    let refused = session.cli(&["plugin", "install", &plugin, "--commit", &first, "--yes"]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("nothing was installed"), "{refused:?}");
    assert!(session.says(&["plugin", "list"]).starts_with("no plugins"));

    let second = previewed(&session, &["plugin", "install", &plugin, "--preview", "--json"])["commit"].clone();
    let second = second.as_str().expect("a commit");
    let installed = session.says(&["plugin", "install", &plugin, "--commit", second, "--yes"]);
    assert!(installed.contains("installed E2E 0.2.0 (acme.e2e), turned off"), "{installed}");
    let listed = previewed(&session, &["plugin", "list", "--json"]);
    let source = &listed["plugins"][0]["source"];
    assert!(source["commit"] == second && source.get("ref").is_none(), "{source}");
}

#[test]
fn a_program_previews_an_update_then_updates_only_to_the_commit_it_showed() {
    let base = temp_dir_named(&format!("ccupdprev-{}", std::process::id()));
    let session = Session::new();
    let (work, folder, repo) = plugin_repository(&base);
    session.says(&["plugin", "install", &format!("{repo}//plugins/e2e"), "--yes"]);

    let current = previewed(&session, &["plugin", "update", "acme.e2e", "--preview", "--json"]);
    assert_eq!(current["up_to_date"], true);
    let installed = current["commit"].clone();

    release(&work, &folder, &repo, "0.2.0");
    let shown = previewed(&session, &["plugin", "update", "acme.e2e", "--preview", "--json"]);
    assert_eq!((&shown["up_to_date"], &shown["version"]), (&false.into(), &"0.2.0".into()));
    assert_eq!(shown["replacing"], serde_json::json!({ "commit": installed, "enabled": false }));
    assert!(session.says(&["plugin", "list"]).starts_with("acme.e2e  0.1.0  off"));
    let second = shown["commit"].as_str().expect("a commit").to_string();

    release(&work, &folder, &repo, "0.3.0");
    let refused = session.cli(&["plugin", "update", "acme.e2e", "--commit", &second, "--yes"]);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(session.says(&["plugin", "list"]).starts_with("acme.e2e  0.1.0  off"));

    let third = previewed(&session, &["plugin", "update", "acme.e2e", "--preview", "--json"])["commit"].clone();
    let third = third.as_str().expect("a commit");
    let updated = session.says(&["plugin", "update", "acme.e2e", "--commit", third, "--yes"]);
    assert!(updated.contains("updated acme.e2e to 0.3.0, still off"), "{updated}");
    let usage = session.cli(&["plugin", "update", "--preview", "--json"]);
    assert_eq!(usage.status.code(), Some(2), "{usage:?}");
}

#[test]
fn another_client_lists_and_runs_the_actions_as_the_menu_does() {
    let folder = plugin_folder(&format!("ccact-{}", std::process::id()));
    let app = Harness::start();
    let path = folder.display().to_string();
    app.session.says(&["plugin", "link", &path]);
    app.session.says(&["plugin", "enable", "acme.e2e"]);

    let listed: serde_json::Value =
        serde_json::from_str(&app.session.says(&["plugin", "actions", "--context", "pane", "--json"])).expect("json");
    assert_eq!((&listed["actions"][0]["action"], &listed["actions"][1]["action"]), (&"note".into(), &"fail".into()));
    assert!(listed["revision"].as_u64().is_some_and(|revision| revision > 0), "{listed}");
    let text = app.session.says(&["plugin", "actions"]);
    assert!(text.starts_with("plugin\taction\tcontexts\ttitle\nacme.e2e\tnote\tpane,tab\ttake a note"), "{text}");

    let rows: serde_json::Value =
        serde_json::from_str(&app.session.says(&["status", "--panes", "--json"])).expect("rows");
    let pane = rows["panes"][0]["pane"].as_u64().expect("a pane").to_string();
    let ran = app.session.says(&["plugin", "run", "acme.e2e", "note", "--pane", &pane]);
    assert_eq!(ran, format!("ran acme.e2e note on pane {pane}: exit status: 0"));
    let written = std::fs::read_to_string(app.session.dir.join("plugins/state/acme.e2e/note")).expect("its file");
    assert!(written.trim().parse::<i32>().is_ok(), "{written}");

    let failed = app.session.cli(&["plugin", "run", "acme.e2e", "fail", "--pane", &pane]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    let said = String::from_utf8_lossy(&failed.stdout);
    assert!(said.contains("exit status: 3") && said.contains("cornercase plugin logs acme.e2e"), "{said}");

    let stale = app.session.cli(&["plugin", "run", "acme.e2e", "note", "--pane", &pane, "--revision", "0"]);
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("changed"), "{stale:?}");
}

const POPUP_MANIFEST: &str = r#"id = "acme.popup"
name = "Popper"
version = "0.1.0"

[button]
title = "Popper"

[[actions]]
id = "ask"
title = "ask a line"
contexts = ["button"]
placement = "popup"
width = 40
height = 6
command = ["/bin/sh", "-c", 'echo "$LANG|$LC_ALL|$LC_CTYPE" > "$CORNERCASE_PLUGIN_STATE/popup"; echo popup-""ready; read x; echo "$x" > "$CORNERCASE_PLUGIN_STATE/said"']

[[actions]]
id = "locale"
title = "record locale"
contexts = ["pane"]
command = ["/bin/sh", "-c", 'echo "$LANG|$LC_ALL|$LC_CTYPE" > "$CORNERCASE_PLUGIN_STATE/action"']
"#;

fn popup_plugin(session: &Session) {
    let folder = session.folder("popup");
    std::fs::write(folder.join("cornercase-plugin.toml"), POPUP_MANIFEST).expect("manifest");
    session.says(&["plugin", "link", &folder.display().to_string()]);
    session.says(&["plugin", "enable", "acme.popup"]);
}

fn pane_text(app: &Harness) -> String {
    let p = pane();
    (p.y..p.bottom()).map(|y| app.row(y).chars().skip(usize::from(p.x)).collect::<String>() + "\n").collect()
}

#[test]
fn plugin_actions_and_popups_get_the_same_locale_as_a_new_pane() {
    let mut app = Harness::open_with(Session::new(), ROWS, COLS, &[("LANG", ""), ("LC_ALL", ""), ("LC_CTYPE", "")]);
    app.wait_for("a pane opens", |s| s.contains(&first_entry()));
    let expected = server::check_pane_locale(&app.session);
    popup_plugin(&app.session);
    app.wait_for("the plugin's button shows", |s| s.contains("Popper"));
    let pane = app.session.report().shown.pane.expect("active pane").to_string();
    app.session.says(&["plugin", "run", "acme.popup", "locale", "--pane", &pane]);
    app.click(app.position_of("Popper"));
    app.wait_for("the popup wrote its locale", |s| s.contains("popup-ready"));

    for action in ["action", "popup"] {
        let file = app.session.dir.join("plugins/state/acme.popup").join(action);
        assert_eq!(std::fs::read_to_string(file).expect("plugin locale").trim_end(), expected, "{action}");
    }
}

fn popup_over_cat() -> Harness {
    let mut app = Harness::start();
    app.send(b"echo cat-\"\"starts; cat -v\r");
    app.wait_for("cat runs in the pane", |s| s.contains("cat-starts"));
    popup_plugin(&app.session);
    app.wait_for("the plugin's button shows", |s| s.contains("Popper"));
    app
}

#[test]
fn a_button_opens_its_popup_on_every_client_and_its_keys_never_reach_the_pane() {
    let mut app = popup_over_cat();

    app.click(app.position_of("Popper"));
    app.wait_for("the popup shows its program", |s| s.contains("popup-ready") && s.contains("Popper: ask a line"));
    let ready = app.row(app.position_of("popup-ready").y);
    assert!(ready.split("popup-ready").next().is_some_and(|left| left.contains('│')), "{ready}");

    let mut other = app.attach(ROWS, COLS);
    other.wait_for("another client sees the popup", |s| s.contains("popup-ready"));
    other.send(b"ok\r");
    app.wait_for("the popup closes", |s| !s.contains("popup-ready"));
    let said = app.session.dir.join("plugins/state/acme.popup/said");
    wait_until("the popup's program read the line", || std::fs::read_to_string(&said).is_ok_and(|s| s == "ok\n"));

    app.send(b"after\r");
    app.wait_for("cat echoes what follows", |s| s.matches("after").count() == 2);
    assert!(!pane_text(&app).contains("ok"), "{}", app.text());
}

#[test]
fn a_popup_stays_open_when_the_last_client_leaves() {
    let mut app = popup_over_cat();
    app.click(app.position_of("Popper"));
    app.wait_for("the popup shows its program", |s| s.contains("popup-ready"));

    let session = Arc::clone(&app.session);
    drop(app);
    let mut back = Harness::open(session, ROWS, COLS);
    back.wait_for("the popup is still there", |s| s.contains("popup-ready"));
    back.send(b"ok\r");
    back.wait_for("the popup closes", |s| !s.contains("popup-ready"));
}

#[test]
fn stopping_the_server_answers_a_run_waiting_on_its_popup() {
    let mut app = Harness::start();
    popup_plugin(&app.session);
    app.wait_for("the plugin's button shows", |s| s.contains("Popper"));
    let waiting = app
        .session
        .command()
        .args(["plugin", "run", "acme.popup", "ask"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("plugin run");
    app.wait_for("the popup shows its program", |s| s.contains("popup-ready"));

    assert!(app.session.run("kill-server").status.success());
    let ran = waiting.wait_with_output().expect("plugin run ends");
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(said.starts_with("ran acme.popup ask: the popup was closed"), "{ran:?}");
}

mod on_another_machine {
    use super::*;

    fn on_vps(here: &Session, machine: &Session, args: &[&str]) -> std::process::Output {
        vps_command(here, machine, true).args(args).output().expect("run cornercase")
    }

    fn vps_command(here: &Session, machine: &Session, flag: bool) -> std::process::Command {
        let home = machine.dir.join("home");
        let there = format!("env -u {REMOTE_ENV} {} HOME={}", reach(machine), home.display());
        let mut cmd = here.cold_command();
        cmd.env("PATH", fake_ssh_to(&here.dir, &[(VPS, &there)]));
        if flag {
            cmd.args(["--remote", VPS]);
        } else {
            cmd.env(REMOTE_ENV, VPS);
        }
        cmd
    }

    fn said(out: &std::process::Output) -> String {
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        String::from_utf8_lossy(&out.stdout).trim_end().to_string()
    }

    fn assert_linked_there(here: &Session, machine: &Session) {
        let folder = machine.dir.join("home/my-plugin");
        fill_plugin(&folder);

        let linked = said(&on_vps(here, machine, &["plugin", "link", "~/my-plugin"]));
        assert!(linked.starts_with("linked E2E 0.1.0 (acme.e2e), turned off"), "{linked}");
        let listed = json_of(&machine.cli(&["plugin", "list", "--json"]));
        let linked_path = std::fs::canonicalize(&folder).expect("the folder");
        assert_eq!(listed["plugins"][0]["source"]["path"], linked_path.display().to_string());
        assert!(here.says(&["plugin", "list"]).starts_with("no plugins"));
    }

    fn assert_read_there(here: &Session, machine: &Session) {
        assert!(said(&on_vps(here, machine, &["plugin", "enable", "acme.e2e"])).contains("runs as you"));
        let by_variable = vps_command(here, machine, false).args(["plugin", "list", "--json"]).output();
        assert_eq!(json_of(&by_variable.expect("run cornercase"))["plugins"][0]["enabled"], true);
        let path = said(&on_vps(here, machine, &["plugin", "logs", "acme.e2e", "--path"]));
        assert_eq!(path, machine.says(&["plugin", "logs", "acme.e2e", "--path"]));
        let log = on_vps(here, machine, &["plugin", "logs", "acme.e2e"]);
        assert!(refused(&log, 1, "no log yet"), "{log:?}");
    }

    #[test]
    fn a_folder_of_the_other_machine_is_linked_turned_on_and_read_there() {
        let (here, machine) = (Session::new(), Session::new());
        assert_linked_there(&here, &machine);
        assert_read_there(&here, &machine);

        said(&on_vps(&here, &machine, &["plugin", "disable", "acme.e2e"]));
        said(&on_vps(&here, &machine, &["plugin", "unlink", "acme.e2e"]));
        assert!(machine.says(&["plugin", "list"]).starts_with("no plugins"));
        let runs = ssh_runs(&here);
        let relative = on_vps(&here, &machine, &["plugin", "link", "my-plugin"]);
        assert!(refused(&relative, 2, "with --remote, give its absolute path on vps"), "{relative:?}");
        assert_eq!(ssh_runs(&here), runs, "ssh never ran");
    }

    #[test]
    fn a_program_installs_a_plugin_on_the_other_machine_after_its_preview() {
        let base = temp_dir_named(&format!("ccremoteinstall-{}", std::process::id()));
        let (here, machine) = (Session::new(), Session::new());
        let (work, folder, repo) = plugin_repository(&base);
        let spec = format!("{repo}//plugins/e2e");

        let shown = json_of(&on_vps(&here, &machine, &["plugin", "install", &spec, "--preview", "--json"]));
        assert_eq!(
            (&shown["id"], &shown["subdir"], &shown["replacing"]),
            (&"acme.e2e".into(), &"plugins/e2e".into(), &serde_json::Value::Null)
        );
        let commit = shown["commit"].as_str().expect("a commit");
        let installed = said(&on_vps(&here, &machine, &["plugin", "install", &spec, "--commit", commit, "--yes"]));
        assert!(installed.contains("installed E2E 0.1.0 (acme.e2e), turned off"), "{installed}");
        assert!(machine.says(&["plugin", "list"]).starts_with("acme.e2e  0.1.0  off"));
        assert!(here.says(&["plugin", "list"]).starts_with("no plugins"));

        release(&work, &folder, &repo, "0.2.0");
        let newer = json_of(&on_vps(&here, &machine, &["plugin", "update", "acme.e2e", "--preview", "--json"]));
        assert_eq!((&newer["up_to_date"], &newer["version"]), (&false.into(), &"0.2.0".into()));
        let removed = said(&on_vps(&here, &machine, &["plugin", "remove", "acme.e2e"]));
        assert!(removed.starts_with("removed acme.e2e"), "{removed}");
        assert!(!machine.dir.join("plugins/installed/acme.e2e").exists());
    }
}
