use super::*;

const SSH_PID: &str = "ssh.pid";
const SSH_RUNS: &str = "ssh.runs";
const FORWARD_PY: &str = "import socket, sys, threading
mode, spec = sys.argv[1], sys.argv[2]
def pipe(source, target):
    try:
        while True:
            data = source.recv(4096)
            if not data:
                break
            target.sendall(data)
    except OSError:
        pass
    try:
        target.shutdown(socket.SHUT_WR)
    except OSError:
        pass
def serve(server, port):
    while True:
        client, _ = server.accept()
        upstream = socket.create_connection(('127.0.0.1', int(port)))
        threading.Thread(target=pipe, args=(client, upstream), daemon=True).start()
        threading.Thread(target=pipe, args=(upstream, client), daemon=True).start()
def bound(address, port):
    server = socket.socket()
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind((address, int(port)))
    server.listen()
    return server
if mode == '-L':
    address, local, _host, port = spec.split(':')
    serve(bound(address, local), port)
address, there, host, local = spec.split(':')
try:
    server = bound(address, there)
except OSError:
    print('Error: remote port forwarding failed for listen port ' + there, file=sys.stderr, flush=True)
    sys.exit(255)
if there == '0':
    print('Allocated port ' + str(server.getsockname()[1]) + ' for remote forward to ' + host + ':' + local, file=sys.stderr, flush=True)
elif 'LogLevel=DEBUG1' in sys.argv:
    print('debug1: remote forward success for: listen ' + address + ':' + there + ', connect ' + host + ':' + local, file=sys.stderr, flush=True)
serve(server, local)
";
const REFUSED: &str = "*) echo \"ssh: connect to host $1 port 22: Connection refused\" >&2; exit 255 ;;";

pub(super) fn fake_ssh(dir: &std::path::Path, prefix: &str) -> String {
    fake_ssh_with(dir, &format!("*) there='{prefix}' ;;"))
}

pub(super) fn fake_ssh_to(dir: &std::path::Path, machines: &[(&str, &str)]) -> String {
    let mapped: Vec<String> =
        machines.iter().map(|(destination, prefix)| format!("'{destination}') there='{prefix}' ;;")).collect();
    let path = fake_ssh_with(dir, &format!("{}\n  {REFUSED}", mapped.join("\n  ")));
    cornercase_in(&dir.join("bin"));
    path
}

pub(super) fn cornercase_in(folder: &std::path::Path) {
    write_executable(&folder.join("cornercase"), &format!("#!/bin/sh\nexec '{}' \"$@\"\n", bin()));
}

pub(super) fn on_ssh_path(dir: &std::path::Path, name: &str, script: &str) {
    write_executable(&dir.join("bin").join(name), script);
}

fn fake_ssh_with(dir: &std::path::Path, cases: &str) -> String {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("create the fake ssh's folder");
    std::fs::write(dir.join("forward.py"), FORWARD_PY).expect("write the forwarder");
    let dir = dir.display();
    write_executable(
        &bin.join("ssh"),
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do [ \"$a\" = -N ] && tunnel=1; done\n\
             if [ -n \"$tunnel\" ]; then\n  prev=; spec=; flag=\n  \
             for a in \"$@\"; do case \"$prev\" in -L | -R) spec=\"$a\"; flag=\"$prev\" ;; esac; prev=\"$a\"; done\n  \
             if [ -e '{dir}/tunnel.fails' ]; then\n  \
             echo 'ssh: connect to host devbox port 22: Connection refused' >&2; exit 255\n  fi\n  \
             port=${{spec##*:}}\n  name=tunnel; [ \"$flag\" = -R ] && name=reverse\n  \
             printf '%s\\n' \"$@\" > '{dir}/'\"$name-$port\"'.args'\n  \
             echo $$ > '{dir}/'\"$name-$port\"'.pid'\n  echo $$ >> '{dir}/'\"$name-$port\"'.pids'\n  \
             exec python3 '{dir}/forward.py' \"$flag\" \"$spec\" \"$@\"\nfi\n\
             echo $$ > '{dir}/{SSH_PID}'\necho $$ >> '{dir}/{SSH_RUNS}'\nwhile [ $# -gt 0 ]; do\n  \
             case \"$1\" in\n    -o | -L | -R) shift 2 ;;\n    --) shift; break ;;\n    -*) shift ;;\n    *) break ;;\n  esac\ndone\n\
             if [ -e '{dir}/ssh-'\"$1\"'.held' ]; then\n  \
             echo \"ssh: connect to host $1 port 22: Connection refused\" >&2; exit 255\nfi\n\
             echo $$ > '{dir}/ssh-'\"$1\"'.pid'\necho $$ >> '{dir}/ssh-'\"$1\"'.pids'\n\
             case \"$1\" in\n  {cases}\nesac\nshift\nexec /bin/sh -c \"exec $there $*\"\n"
        ),
    );
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default())
}

pub(super) fn ssh_pid(session: &Session) -> String {
    pid_in(session, SSH_PID)
}

pub(super) fn ssh_pid_to(session: &Session, destination: &str) -> String {
    pid_in(session, &format!("ssh-{destination}.pid"))
}

pub(super) fn ssh_pids_to(session: &Session, destination: &str) -> Vec<String> {
    pid_in(session, &format!("ssh-{destination}.pids")).lines().map(str::to_string).collect()
}

pub(super) fn hold_ssh_to(session: &Session, destination: &str) {
    std::fs::write(session.dir.join(format!("ssh-{destination}.held")), "").expect("hold the destination");
}

pub(super) fn let_ssh_to(session: &Session, destination: &str) {
    std::fs::remove_file(session.dir.join(format!("ssh-{destination}.held"))).expect("let the destination go");
}

fn pid_in(session: &Session, file: &str) -> String {
    std::fs::read_to_string(session.dir.join(file)).unwrap_or_default().trim().to_string()
}

pub(super) fn tunnel_args(session: &Session, port: u16) -> Vec<String> {
    let text = std::fs::read_to_string(session.dir.join(format!("tunnel-{port}.args"))).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

pub(super) fn tunnel_pid(session: &Session, port: u16) -> String {
    pid_in(session, &format!("tunnel-{port}.pid"))
}

pub(super) fn tunnel_pids(session: &Session, port: u16) -> Vec<String> {
    pid_in(session, &format!("tunnel-{port}.pids")).lines().map(str::to_string).collect()
}

pub(super) fn reverse_args(session: &Session, local: u16) -> Vec<String> {
    let text = std::fs::read_to_string(session.dir.join(format!("reverse-{local}.args"))).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

pub(super) fn reverse_pid(session: &Session, local: u16) -> String {
    pid_in(session, &format!("reverse-{local}.pid"))
}

pub(super) fn kept_tunnels(session: &Session) -> serde_json::Value {
    let text = std::fs::read_to_string(session.dir.join("tunnels.json")).unwrap_or_else(|_| "{}".into());
    serde_json::from_str(&text).expect("tunnels.json is json")
}

pub(super) fn ssh_runs(session: &Session) -> usize {
    std::fs::read_to_string(session.dir.join(SSH_RUNS)).unwrap_or_default().lines().count()
}

fn remote_refusal(args: &[&str], command: &str) -> std::process::Output {
    let session = Session::new();
    let path = fake_ssh(&session.dir, "");
    session.command().args(args).args([command]).env("PATH", path).output().expect("run cornercase")
}

pub(super) fn remotely(session: &Session, args: &[&str]) -> std::process::Command {
    let mut cmd = session.cold_command();
    cmd.env("PATH", fake_ssh(&session.dir, "")).args(["--remote", "devbox", "--remote-command", bin()]).args(args);
    cmd
}

pub(super) fn remote_says(session: &Session, args: &[&str]) -> String {
    let out = remotely(session, args).output().expect("run cornercase");
    assert!(out.status.success(), "cornercase --remote {args:?} failed: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim_end().to_string()
}

pub(super) fn gone(pid: &str) -> bool {
    let ps = std::process::Command::new("ps").args(["-o", "stat=", "-p", pid]).output().expect("run ps");
    let state = String::from_utf8_lossy(&ps.stdout);
    state.trim().is_empty() || state.trim().starts_with('Z')
}

pub(super) fn boot_of(json: &str) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(json).expect("json")["boot"].clone()
}

#[test]
fn a_remote_window_comes_back_after_the_connection_drops() {
    let session = Session::new();
    let path = fake_ssh(&session.dir, "");
    let exe = env!("CARGO_BIN_EXE_cornercase");
    let args = ["remote", "devbox", "--command", exe];
    let mut app = Harness::run(exe.as_ref(), &args, Arc::clone(&session), (ROWS, COLS), &[("PATH", &path)]);
    app.wait_for("the remote window shows its shell", |s| s.contains(&first_entry()));
    app.send(b"kept=yes; echo set-\"\"done\r");
    app.wait_for("the shell ran it", |s| s.contains("set-done"));

    drops_and_comes_back(&session, &mut app);

    app.send(b"echo \"$kept\"-still\r");
    app.wait_for("the same shell answers", |s| s.contains("yes-still"));
    assert_eq!(session.servers(), 1);
}

fn drops_and_comes_back(session: &Session, app: &mut Harness) {
    let first = ssh_pid(session);
    let killed = std::process::Command::new("kill").args(["-9", &first]).status().expect("run kill");
    assert!(killed.success(), "kill failed");
    app.wait_for_raw("the window says it reconnects", |raw| raw.contains("reconnecting to devbox"));
    app.wait_for("the window comes back", |s| !s.contains("reconnecting") && s.contains(&first_entry()));
    assert_ne!(ssh_pid(session), first, "a new ssh");
}

#[test]
fn a_terminal_that_answers_late_is_known_to_answer_once_the_connection_comes_back() {
    let session = Session::new();
    let path = fake_ssh(&session.dir, "");
    let exe = env!("CARGO_BIN_EXE_cornercase");
    let args = ["remote", "devbox", "--command", exe];
    let env = [("PATH", path.as_str())];
    let terminal = Terminal { bin: exe.as_ref(), args: &args, size: (ROWS, COLS), env: &env, reply: b"\x1b[?62;22c" };
    let mut app = Harness::run_answering(Arc::clone(&session), &terminal);
    app.wait_for("the remote window shows its shell", |s| s.contains(&first_entry()));
    session.wait_for_file("server.log", "it has not answered yet", |log| log.contains("answers=false"));

    app.send(b"\x1b[0necho heard-\"\"it\r");
    app.wait_for("the window read the answer before the line", |s| s.contains("heard-it"));
    drops_and_comes_back(&session, &mut app);

    session.wait_for_file("server.log", "it answers", |log| log.contains("answers=true"));
}

#[rstest]
#[case::window("window", &["remote", "devbox", "--command"], "Run `cornercase update` there")]
#[case::commands("commands", &["--remote", "devbox", "status", "--remote-command"], "Update it from here with `cornercase --remote devbox")]
fn an_older_remote_says_how_to_update_it(#[case] name: &str, #[case] args: &[&str], #[case] hint: &str) {
    let out = older_there(name, "echo 'cornercase-proxy 1 0.0.1'\ncat > /dev/null", args).0;

    assert!(refused(&out, 5, "`devbox` runs cornercase 0.0.1"), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains(hint), "{out:?}");
}

fn older_there(name: &str, body: &str, args: &[&str]) -> (std::process::Output, String) {
    let dir = temp_dir(&format!("old-remote-{name}"));
    let old = dir.join("cornercase");
    write_executable(&old, &format!("#!/bin/sh\n{body}\n"));
    let path = old.display().to_string();
    let out = remote_refusal(args, &path);
    (out, path)
}

pub(super) fn one_line_of_json(out: &std::process::Output) -> serde_json::Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.trim_end().lines().count(), 1, "{out:?}");
    serde_json::from_str(&stdout).expect("a line of JSON")
}

#[rstest]
#[case::json("program-json", &["--remote", "devbox", "status", "--json", "--remote-command"], true)]
#[case::text("program-text", &["--remote", "devbox", "status", "--remote-command"], false)]
#[case::requests("program-requests", &["--remote", "devbox", "requests", "--follow", "-", "--remote-command"], false)]
fn a_program_reads_why_an_older_remote_refused(#[case] name: &str, #[case] args: &[&str], #[case] json: bool) {
    let (out, path) = older_there(name, "echo 'cornercase-proxy 1 0.0.1'\ncat > /dev/null", args);

    assert!(refused(&out, 5, "error: `devbox` runs cornercase 0.0.1"), "{out:?}");
    if !json {
        assert!(out.stdout.is_empty(), "{out:?}");
        return;
    }
    let error = &one_line_of_json(&out)["error"];
    assert_eq!(error["code"], "older");
    assert_eq!(error["destination"], "devbox");
    assert_eq!(error["there"], "0.0.1");
    assert_eq!(error["here"], env!("CARGO_PKG_VERSION"));
    let update = serde_json::json!(["cornercase", "--remote", "devbox", "--remote-command", path, "update"]);
    assert_eq!(error["update"], update);
    let message = error["message"].as_str().expect("a message");
    assert!(message.contains("Update it from here with `cornercase --remote devbox --remote-command "), "{message}");
}

#[test]
fn a_cornercase_from_before_the_proxy_is_older_too() {
    let body = "echo \"error: unrecognized subcommand 'proxy'\" >&2\nexit 2";
    let args = ["--remote", "devbox", "contract", "--json", "--remote-command"];

    let (out, _) = older_there("before-proxy", body, &args);

    assert!(refused(&out, 5, "too old"), "{out:?}");
    let error = &one_line_of_json(&out)["error"];
    assert_eq!(error["code"], "older");
    assert!(error["there"].is_null(), "{error}");
}

#[rstest]
#[case::window(&["remote", "devbox", "--command"], "give its path with --command")]
#[case::commands(&["--remote", "devbox", "status", "--remote-command"], "give its path with --remote-command")]
#[case::kill_server(&["--remote", "devbox", "kill-server", "--remote-command"], "give its path with --remote-command")]
fn a_remote_without_cornercase_says_how_to_point_at_it(#[case] args: &[&str], #[case] hint: &str) {
    let out = remote_refusal(args, "/nonexistent/cornercase");

    assert!(refused(&out, 1, "cornercase was not found on `devbox`"), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains(hint), "{out:?}");
}

#[test]
fn commands_reach_the_server_on_the_other_machine() {
    let session = Session::new();

    let started = remote_says(&session, &["start-server", "--json"]);

    assert!(started.contains("\"already\": false") || started.contains("\"already\":false"), "{started}");
    let there = remote_says(&session, &["status", "--json"]);
    assert_eq!(boot_of(&there), boot_of(&session.says(&["status", "--json"])));
    assert_eq!(session.servers(), 1);
}

#[test]
fn clone_puts_the_repository_in_a_folder_of_the_other_machine() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let repo = repository(&session.dir, "shop");
    let parent = session.dir.join("src");

    let path = remote_says(&session, &["clone", &repo.display().to_string(), &parent.display().to_string()]);
    let relative = remotely(&session, &["clone", &repo.display().to_string(), "src"]).output().expect("run cornercase");

    let cloned = session.dir.canonicalize().expect("canonical").join("src").join("shop");
    assert_eq!(path, cloned.display().to_string());
    assert!(session.report().projects.iter().any(|p| p.path == cloned), "the project is open there");
    assert!(refused(&relative, 2, "with --remote, give its absolute path on devbox"), "{relative:?}");
}

#[test]
fn a_command_without_a_server_there_says_so_and_starts_none() {
    let session = Session::new();

    let out = remotely(&session, &["status"]).env("RUST_BACKTRACE", "1").output().expect("run cornercase");

    assert!(refused(&out, 1, "no cornercase server is running on `devbox`"), "{out:?}");
    assert_eq!(session.servers(), 0);
}

#[test]
fn text_reaches_the_other_machine_as_it_is() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let pane = remote_says(&session, &["new-tab"]);
    let text = r#"it's "quoted" \ and $HOME"#;
    let out = feed(remotely(&session, &["send", "--pane", &pane, "-"]), text);

    assert!(out.status.success(), "{out:?}");
    wait_until("the text shows up", || session.says(&["read", "--pane", &pane]).contains(text));
}

#[test]
fn a_file_of_this_machine_reaches_a_pane_there() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let pane = remote_says(&session, &["new-tab"]);
    let file = session.dir.join("shot.txt");
    std::fs::write(&file, "from the laptop").expect("write the file");

    let path = remote_says(&session, &["paste-file", "--pane", &pane, &file.display().to_string()]);
    let piped =
        feed(remotely(&session, &["paste-file", "--pane", &pane, "--name", "notes.txt", "--json"]), "from stdin");

    assert!(path.starts_with(&session.dir.join("server.pasted").display().to_string()), "{path}");
    assert!(path.ends_with("/shot.txt"), "{path}");
    assert_eq!(std::fs::read_to_string(&path).expect("the kept file"), "from the laptop");
    let answer: serde_json::Value = serde_json::from_slice(&piped.stdout).expect("json");
    let kept = answer["path"].as_str().expect("path");
    assert!(kept.ends_with("/notes.txt"), "{answer}");
    assert_eq!(
        (std::fs::read_to_string(kept).expect("stdin's file"), answer["bytes"].as_u64()),
        ("from stdin".into(), Some(10))
    );
}

#[test]
fn a_stream_from_the_other_machine_ends_there_when_it_ends_here() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let mut following = remotely(&session, &["status", "--follow"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("run cornercase");
    let stdout = following.stdout.take().expect("stdout");
    let (first, line) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(stdout), &mut text);
        let _ = first.send(text);
    });
    assert_ne!(line.recv_timeout(TIMEOUT).expect("the stream starts"), "");
    let proxy = ssh_pid(&session);

    following.kill().expect("kill the command");
    let _ = following.wait();

    wait_until("the proxy there ends", || gone(&proxy));
}

#[test]
fn input_follow_types_through_one_ssh_connection() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let pane = remote_says(&session, &["new-tab"]);
    let mut typist = input::Typist::start(remotely(&session, &["input", "--pane", &pane, "--follow", "--json", "-"]));

    typist.types(&serde_json::json!({"text": "echo remote-\"\"follow"}));
    let proxy = ssh_pid(&session);
    typist.types(&serde_json::json!({"key": {"code": "enter"}}));
    wait_until("the text is typed", || session.says(&["read", "--pane", &pane]).contains("remote-follow\n"));
    let ended = typist.ends();

    assert_eq!((ssh_pid(&session), ended.status.code()), (proxy.clone(), Some(0)), "{ended:?}");
    wait_until("the proxy there ends", || gone(&proxy));
}

#[test]
fn requests_follow_sends_every_line_through_one_ssh_connection() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let pane = remote_says(&session, &["new-tab"]);
    let mut typist = input::Typist::start(remotely(&session, &["requests", "--follow", "-"]));

    let status = typist.types(&serde_json::json!({"args": ["status", "--json"]}));
    assert_eq!(status["status"], 0, "{status}");
    let proxy = ssh_pid(&session);
    typist.types(&serde_json::json!({"args": ["send", "--pane", &pane, "-"], "stdin": "echo remote-\"\"requests"}));
    typist.types(&serde_json::json!({"args": ["keys", "--pane", &pane, "enter"]}));
    wait_until("the text is typed", || session.says(&["read", "--pane", &pane]).contains("remote-requests\n"));
    let ended = typist.ends();

    assert_eq!((ssh_pid(&session), ended.status.code()), (proxy.clone(), Some(0)), "{ended:?}");
    wait_until("the proxy there ends", || gone(&proxy));
}

#[test]
fn a_remote_follow_ends_when_its_reader_leaves() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let mut following = remotely(&session, &["status", "--follow"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run cornercase");
    let mut out = std::io::BufReader::new(following.stdout.take().expect("stdout"));
    std::io::BufRead::read_line(&mut out, &mut String::new()).expect("the first snapshot");
    let proxy = ssh_pid(&session);

    drop(out);
    let ended = finish_within(following, TIMEOUT);

    assert_eq!((ended.status.code(), ended.stderr.as_slice()), (Some(0), &b""[..]), "{ended:?}");
    wait_until("the proxy there ends", || gone(&proxy));
}

#[test]
fn cornercase_remote_reaches_it_too_but_stays_out_of_its_panes() {
    let session = Session::new();
    let started = session
        .cold_command()
        .env("PATH", fake_ssh(&session.dir, ""))
        .env(REMOTE_ENV, "devbox")
        .args(["--remote-command", bin(), "start-server"])
        .output()
        .expect("run cornercase");
    assert!(started.status.success(), "{started:?}");

    let pane = session.says(&["new-tab", "--", "echo remote-$((1+1))-${CORNERCASE_REMOTE-unset}"]);

    wait_until("the pane ran it", || session.says(&["read", "--pane", &pane]).contains("remote-2-"));
    assert!(session.says(&["read", "--pane", &pane]).contains("remote-2-unset"));
}

pub(super) fn ran(session: &Session, args: &[&str], variable: Option<&str>) -> std::process::Output {
    let mut cmd = session.cold_command();
    cmd.env("PATH", fake_ssh(&session.dir, "")).args(args);
    if let Some(variable) = variable {
        cmd.env(REMOTE_ENV, variable);
    }
    cmd.output().expect("run cornercase")
}

#[rstest]
#[case::the_machines_a_window_reached(&["--remote", "devbox", "remote", "--known"], None, "`remote` takes no --remote")]
#[case::remembering_a_machine(&["--remote", "devbox", "remote", "--remember", "newbox"], None, "`remote` takes no --remote")]
#[case::window_processes(&["--remote", "devbox", "plugin", "windows"], None, "machine that shows the window")]
#[case::window_processes_by_the_variable(
    &["plugin", "windows", "--json"],
    Some("devbox"),
    "shows the window, so it takes no --remote, which CORNERCASE_REMOTE=devbox sets"
)]
fn commands_of_this_machine_refuse_remote(#[case] args: &[&str], #[case] var: Option<&str>, #[case] message: &str) {
    let session = Session::new();

    let out = ran(&session, args, var);

    assert!(refused(&out, 2, message), "{out:?}");
    assert_eq!(ssh_pid(&session), "", "ssh never ran");
}

#[test]
fn a_program_lists_the_machine_a_window_reached_with_its_command() {
    let session = Session::new();
    let _app = remote_window(&session);

    let listed: serde_json::Value =
        serde_json::from_str(&session.says(&["remote", "--known", "--json"])).expect("the machines");

    assert_eq!(
        listed,
        serde_json::json!({"machines": [{"name": "devbox", "destination": "devbox", "command": bin()}]})
    );
}

#[test]
fn the_machines_a_window_reached_are_read_here_without_a_server_or_ssh() {
    let session = Session::new();
    let listed = |variable: Option<&str>| {
        let out = ran(&session, &["remote", "--known", "--json"], variable);
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&listed(None)).expect("json"),
        serde_json::json!({"machines": []})
    );
    let written = serde_json::json!({"machines": [
        {"name": "devbox", "icon": "☁", "destination": "devbox", "folder": "~"},
        {"name": "bad", "icon": "☁", "destination": "-oProxyCommand=sh", "folder": "~"},
        {"name": "ten", "icon": "☁", "destination": "me@10.0.0.5", "folder": "~", "command": "~/bin/cornercase"},
    ]});
    std::fs::write(session.dir.join("config.json"), written.to_string()).expect("a list written by hand");

    let (here, told) = (listed(None), listed(Some("devbox")));

    assert_eq!(here, told, "CORNERCASE_REMOTE changes nothing");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&here).expect("json"),
        serde_json::json!({"machines": [
            {"name": "devbox", "destination": "devbox", "command": null},
            {"name": "ten", "destination": "me@10.0.0.5", "command": "~/bin/cornercase"},
        ]})
    );
    no_server_or_ssh_ran(&session);
}

#[test]
fn the_machines_a_window_reached_move_into_config_json_once() {
    let session = Session::new();
    let written = r#"[{"destination":"devbox"},{"destination":"me@10.0.0.5","command":"~/bin/cornercase"}]"#;
    std::fs::write(session.dir.join("machines.json"), written).expect("a list written by hand");

    let listed = known(&session);

    assert_eq!(
        listed,
        serde_json::json!({"machines": [
            {"name": "devbox", "destination": "devbox", "command": null},
            {"name": "10.0.0.5", "destination": "me@10.0.0.5", "command": "~/bin/cornercase"},
        ]})
    );
    assert!(!session.dir.join("machines.json").exists(), "the old file is gone");
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(session.dir.join("config.json")).expect("config.json")).expect("json");
    assert!(config["machines"].as_array().expect("a list").iter().all(|machine| machine["shown"] == false));
    no_server_or_ssh_ran(&session);
}

fn known(session: &Session) -> serde_json::Value {
    let out = ran(session, &["remote", "--known", "--json"], None);
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).expect("the machines")
}

fn no_server_or_ssh_ran(session: &Session) {
    assert_eq!((session.servers(), ssh_runs(session)), (0, 0));
}

#[test]
fn a_program_remembers_a_machine_here_without_a_server_or_ssh() {
    let session = Session::new();

    let out = ran(&session, &["remote", "--remember", "me@10.0.0.5", "--command", "~/bin/cornercase"], Some("devbox"));
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "remembered me@10.0.0.5; a window asks before it first connects there\n"
    );
    assert!(ran(&session, &["remote", "--remember", "devbox"], None).status.success());

    assert_eq!(
        known(&session),
        serde_json::json!({"machines": [
            {"name": "10.0.0.5", "destination": "me@10.0.0.5", "command": "~/bin/cornercase", "unreached": true},
            {"name": "devbox", "destination": "devbox", "command": null, "unreached": true},
        ]})
    );
    assert!(ran(&session, &["remote", "--remember", "me@10.0.0.5"], None).status.success());
    assert_eq!(
        known(&session)["machines"][0],
        serde_json::json!({"name": "10.0.0.5", "destination": "me@10.0.0.5", "command": null, "unreached": true})
    );
    no_server_or_ssh_ran(&session);
}

#[test]
fn a_program_forgets_a_machine_here_only_when_it_is_listed() {
    let session = Session::new();
    let file = session.dir.join("config.json");
    let written = serde_json::json!({"machines": [
        {"name": "devbox", "icon": "☁", "destination": "devbox", "folder": "~"},
        {"name": "gpu-box", "icon": "☁", "destination": "gpu-box", "folder": "~"},
    ]});
    std::fs::write(&file, written.to_string()).expect("a list");

    let out = ran(&session, &["remote", "--forget", "devbox"], Some("devbox"));
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        known(&session),
        serde_json::json!({"machines": [{"name": "gpu-box", "destination": "gpu-box", "command": null}]})
    );
    let bytes = std::fs::read(&file).expect("the list");

    let out = ran(&session, &["remote", "--forget", "devbox"], None);
    assert!(refused(&out, 1, "is not on this computer's list"), "{out:?}");
    assert_eq!(std::fs::read(&file).expect("the list"), bytes);
    for args in [["remote", "--remember=dev box"], ["remote", "--forget=-oProxyCommand=sh"]] {
        let out = ran(&session, &args, None);
        assert!(refused(&out, 2, "invalid value"), "{out:?}");
    }
    no_server_or_ssh_ran(&session);
}

#[test]
fn the_machines_a_window_reached_read_as_text() {
    let session = Session::new();
    let written = serde_json::json!({"machines": [
        {"name": "devbox", "icon": "☁", "destination": "devbox", "folder": "~"},
        {"name": "ten", "icon": "☁", "destination": "me@10.0.0.5", "folder": "~", "command": "~/bin/cornercase"},
    ]});
    std::fs::write(session.dir.join("config.json"), written.to_string()).expect("a list written by hand");

    let out = ran(&session, &["remote", "--known"], Some("devbox"));

    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "devbox  devbox\nten     me@10.0.0.5  --command ~/bin/cornercase\n"
    );
}

#[test]
fn the_files_of_the_other_machine_are_listed_and_read_by_absolute_path() {
    let dir = temp_dir("remote-files");
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    std::fs::create_dir(dir.join("sub")).expect("create a folder");
    std::fs::write(dir.join("hello.txt"), "hi there\n").expect("write a file");
    let folder = dir.display().to_string();

    let listed = remote_says(&session, &["files", "list", &folder, "--json"]);
    let read = remote_says(&session, &["files", "read", &format!("{folder}/hello.txt")]);

    let listing: serde_json::Value = serde_json::from_str(&listed).expect("json");
    let entries: Vec<&str> = listing["folders"][0]["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .filter_map(|e| e["name"].as_str())
        .collect();
    assert_eq!(entries, ["sub", "hello.txt"], "{listed}");
    assert_eq!(read, "hi there");
}

#[test]
fn a_newer_remote_answers_commands_but_not_the_window() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let wrapper = session.dir.join("newer");
    write_executable(
        &wrapper,
        &format!(
            "#!/bin/sh\necho 'cornercase-proxy 99 99.0.0'\n'{}' \"$@\" | {{ IFS= read -r _; exec cat; }}\n",
            bin()
        ),
    );
    let wrapper = wrapper.display().to_string();

    let status = session
        .cold_command()
        .env("PATH", fake_ssh(&session.dir, ""))
        .args(["--remote", "devbox"])
        .args(["--remote-command", &wrapper, "status", "--json"])
        .output()
        .expect("run cornercase");
    let window = remote_refusal(&["remote", "devbox", "--command"], &wrapper);

    assert!(status.status.success(), "{status:?}");
    assert_eq!(boot_of(&String::from_utf8_lossy(&status.stdout)), boot_of(&session.says(&["status", "--json"])));
    assert!(refused(&window, 1, "`devbox` runs cornercase 99.0.0"), "{window:?}");
    assert!(String::from_utf8_lossy(&window.stderr).contains("Run `cornercase update` here"), "{window:?}");
}

#[test]
fn the_log_of_the_other_machine_is_where_its_logs_command_says() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);

    let there = remote_says(&session, &["logs", "--path"]);

    assert_eq!(there, session.says(&["logs", "--path"]));
}

#[test]
fn the_other_machine_is_stopped_through_its_own_command() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    assert_eq!(session.servers(), 1);

    remote_says(&session, &["kill-server", "--yes"]);

    wait_until("the server stopped", || session.servers() == 0);
}

#[test]
fn the_status_of_the_command_there_is_the_status_here() {
    let session = Session::new();

    let out = remotely(&session, &["logs"]).output().expect("run cornercase");

    assert!(refused(&out, 1, "no log yet"), "{out:?}");
}

#[test]
fn killing_a_remote_restart_when_idle_calls_it_off_there() {
    let mut app = Harness::start();
    let agent = updates::busy_claude(&app.session);
    app.session.says(&["new-tab", "--", &agent.display().to_string()]);
    app.session.wait_for_working();
    let mut waiting = remotely(&app.session, &["restart", "--when-idle", "--yes"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("run cornercase");
    app.wait_for("the window says a restart is pending", |s| s.contains("restart pending until 1 agent ends its turn"));
    let there = ssh_pid(&app.session);

    waiting.kill().expect("kill the command");
    let _ = waiting.wait();

    app.wait_for("the restart is called off", |s| !s.contains("restart pending"));
    wait_until("the command there and its ssh end", || gone(&there));
}

#[test]
fn a_command_that_checks_the_server_first_opens_one_ssh_connection() {
    let session = Session::new();
    remote_says(&session, &["start-server"]);
    let created: serde_json::Value = serde_json::from_str(&session.says(&["new-tab", "--json"])).expect("json");
    let tab = created["tab"].to_string();
    let (mut opened, _followed, view) = views::opened(&session, &tab);
    let runs = |args: &[&str]| {
        let before = ssh_runs(&session);
        remote_says(&session, args);
        ssh_runs(&session) - before
    };

    let focused = runs(&["focus", "--tab", &tab, "--view", &view]);
    let hidden = runs(&["view-set", "--view", &view, "--hidden"]);
    let _ = opened.kill();
    let _ = opened.wait();

    assert_eq!((focused, hidden), (1, 1));
}

pub(super) fn remote_window(session: &Arc<Session>) -> Harness {
    remote_window_with(session, &[])
}

fn remote_window_with(session: &Arc<Session>, env: &[(&str, &str)]) -> Harness {
    let path = fake_ssh(&session.dir, "");
    let exe = env!("CARGO_BIN_EXE_cornercase");
    let link = session.dir.join("bin/cornercase");
    if !link.exists() {
        std::os::unix::fs::symlink(exe, link).expect("cornercase for a machine without --command");
    }
    let args = ["remote", "devbox", "--command", exe];
    let env: Vec<(&str, &str)> = [("PATH", path.as_str())].into_iter().chain(env.iter().copied()).collect();
    let mut app = Harness::run(exe.as_ref(), &args, Arc::clone(session), (ROWS, COLS), &env);
    app.wait_for("the remote window names its machine", |s| {
        s.contains(&first_entry()) && (s.contains("on devbox ▴") || s.contains("on devbox ⇄"))
    });
    app
}

fn click_on(app: &mut Harness, text: &str) {
    app.wait_for(text, |s| s.contains(text));
    let at = app.position_of(text);
    app.click(at);
}

fn open_there(app: &mut Harness, machine: &str) {
    click_on(app, machine);
    click_on(app, "open the window there");
}

fn config_machines(session: &Session) -> Vec<serde_json::Value> {
    let bytes = std::fs::read(session.dir.join("config.json")).expect("config.json");
    let config: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    config["machines"].as_array().expect("the machines").clone()
}

fn to_this_computer(app: &mut Harness) {
    click_on(app, "on devbox ▴");
    click_on(app, "  this computer");
    app.wait_for("the window is on this computer", |s| s.contains("this computer ▴"));
}

#[test]
fn a_window_switches_between_this_computer_and_the_one_it_reached() {
    let session = Session::new();
    let mut app = remote_window(&session);
    let runs = ssh_runs(&session);

    to_this_computer(&mut app);
    let local_runs = ssh_runs(&session);
    click_on(&mut app, "this computer ▴");
    open_there(&mut app, "  devbox");
    app.wait_for("the window is on devbox again", |s| s.contains("on devbox ▴") && !s.contains("this computer ▴"));

    assert_eq!((local_runs, ssh_runs(&session)), (runs, runs + 1), "only devbox goes through ssh");
    app.send(b"echo still-\"\"here\r");
    app.wait_for("the shell answers", |s| s.contains("still-here"));
    let machines = config_machines(&session);
    assert_eq!(machines.len(), 1, "{machines:?}");
    assert_eq!(
        (machines[0]["name"].as_str(), machines[0]["command"].as_str(), machines[0]["shown"].as_bool()),
        (Some("devbox"), Some(env!("CARGO_BIN_EXE_cornercase")), Some(false))
    );
    assert_eq!(session.servers(), 1);
}

fn fill_newbox_form(app: &mut Harness) {
    click_on(app, "this computer ▴");
    click_on(app, "add machine…");
    app.wait_for("the form opens", |s| s.contains("show its work here"));
    app.send(b"newbox\t\tnewbox\t\t\t ");
    app.wait_for("the box is off", |s| s.contains("[ ] show its work here"));
    app.send(b"\r");
}

#[test]
fn a_machine_added_in_the_form_is_reached_without_asking() {
    let session = Session::new();
    let mut app = remote_window(&session);
    to_this_computer(&mut app);
    fill_newbox_form(&mut app);
    app.wait_for("the toast says it was added", |s| s.contains("newbox added"));
    let runs = ssh_runs(&session);

    click_on(&mut app, "this computer ▴");
    open_there(&mut app, "  newbox");

    app.wait_for("the window is on newbox", |s| s.contains("on newbox ▴"));
    assert_eq!(ssh_runs(&session), runs + 1);
    let added = config_machines(&session).into_iter().find(|machine| machine["name"] == "newbox").expect("newbox");
    assert_eq!((added["shown"].as_bool(), added["destination"].as_str()), (Some(false), Some("newbox")));
}

fn remember_newbox(session: &Session) {
    let out = session.cold(&["remote", "--remember", "newbox", "--command", bin()]);
    assert!(out.status.success(), "{out:?}");
}

fn wait_until_the_server_lists_newbox(session: &Session) {
    wait_until("the server rereads config.json and lists newbox", || {
        session.says(&["machines", "--json"]).contains("\"newbox\"")
    });
}

#[test]
fn going_back_before_connecting_keeps_the_window_where_it_was() {
    let session = Session::new();
    remember_newbox(&session);
    let mut app = remote_window(&session);
    let runs = ssh_runs(&session);
    click_on(&mut app, "on devbox ▴");
    click_on(&mut app, "  newbox");
    app.wait_for_raw("the window asks before reaching it", |raw| raw.contains("connect to newbox?"));

    app.send(b"\x1b");

    app.wait_for("the screen comes back", |s| !s.contains("connect to newbox?") && s.contains("on devbox ▴"));
    app.send(b"echo back-\"\"here\r");
    app.wait_for("the same window answers", |s| s.contains("back-here"));
    assert_eq!(ssh_runs(&session), runs, "nothing was reached");
}

#[test]
fn a_window_inside_a_pane_of_this_machine_stays_where_it_is() {
    let session = Session::new();
    let mut app = remote_window_with(&session, &[("CORNERCASE", "1")]);
    click_on(&mut app, "on devbox ▴");
    click_on(&mut app, "  this computer");
    app.wait_for("the window says why", |s| s.contains("already running in this terminal"));

    app.send(b"\x1b");

    app.wait_for("the screen comes back", |s| {
        !s.contains("already running in this terminal") && s.contains("on devbox ▴")
    });
    app.send(b"echo still-\"\"there\r");
    app.wait_for("the same window answers", |s| s.contains("still-there"));
}

#[test]
fn a_server_that_refuses_the_window_leaves_it_where_it_was() {
    let session = Session::new();
    let out = session.cold(&["remote", "--remember", "newbox"]);
    assert!(out.status.success(), "{out:?}");
    let mut app = remote_window(&session);
    let proxy = std::process::Command::new(env!("CARGO_BIN_EXE_cornercase"))
        .arg("proxy")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("the proxy's banner");
    let banner = String::from_utf8_lossy(&proxy.stdout).lines().next().expect("a banner").to_string();
    let banner = banner.trim_end_matches(" deflate");
    let refusing = session.dir.join("bin/cornercase");
    std::fs::remove_file(&refusing).expect("drop the link to the test binary");
    write_executable(
        &refusing,
        &format!("#!/bin/sh\necho '{banner}'\nprintf '\\006\\000\\000\\000\\000\\004nope'\ncat > /dev/null\n"),
    );
    click_on(&mut app, "on devbox ▴");
    click_on(&mut app, "  newbox");
    app.wait_for_raw("the window asks before reaching it", |raw| raw.contains("connect to newbox?"));

    app.send(b"\r");

    app.wait_for("the window says why", |s| s.contains("could not switch to newbox") && s.contains("nope"));
    app.send(b"\x1b");
    app.wait_for("the screen comes back", |s| !s.contains("could not switch") && s.contains("on devbox ▴"));
    app.send(b"echo still-\"\"on-devbox\r");
    app.wait_for("the same window answers", |s| s.contains("still-on-devbox"));
    let newbox = config_machines(&session).into_iter().find(|machine| machine["name"] == "newbox").expect("newbox");
    assert_eq!(newbox["unreached"].as_bool(), Some(true), "{newbox}");
}

#[test]
fn a_machine_a_program_remembered_is_asked_once() {
    let session = Session::new();
    let mut app = remote_window(&session);
    remember_newbox(&session);
    wait_until_the_server_lists_newbox(&session);
    to_this_computer(&mut app);
    click_on(&mut app, "this computer ▴");
    open_there(&mut app, "  newbox");
    app.wait_for_raw("the window asks before reaching it", |raw| raw.contains("connect to newbox?"));
    let runs = ssh_runs(&session);

    app.send(b"\r");

    app.wait_for("the window is on newbox", |s| s.contains("on newbox ▴"));
    assert_eq!(ssh_runs(&session), runs + 1);
    let listed: serde_json::Value =
        serde_json::from_str(&session.says(&["remote", "--known", "--json"])).expect("the machines");
    assert!(
        listed["machines"]
            .as_array()
            .expect("a list")
            .contains(&serde_json::json!({"name": "newbox", "destination": "newbox", "command": bin()}))
    );
    click_on(&mut app, "on newbox ▴");
    click_on(&mut app, "  this computer");
    app.wait_for("the window is on this computer", |s| s.contains("this computer ▴"));
    click_on(&mut app, "this computer ▴");
    open_there(&mut app, "  newbox");
    app.wait_for("the window is on newbox without asking", |s| s.contains("on newbox ▴"));
}
