#![cfg(unix)]

use std::path::{Path, PathBuf};

use crate::test_util::{Running, TempDir, append, fake_agent, fake_program, fixture, signal, wait_until};

pub(crate) struct FakeCodex {
    pub(crate) dir: TempDir,
    pub(crate) home: PathBuf,
    pub(crate) script: PathBuf,
    pub(crate) rollout: PathBuf,
}

impl FakeCodex {
    pub(crate) fn new(id: &str, model: &str, wrapper: bool) -> Self {
        let dir = TempDir::new();
        let sessions = dir.path().join("sessions/2026/10/05");
        std::fs::create_dir_all(&sessions).expect("create sessions");
        let rollout = sessions.join(format!("rollout-2026-10-05T12-00-00-{id}.jsonl"));
        let fixture = fixture!("codex/0.160.0/context.jsonl")
            .replace("019a1234-5678-7000-8000-000000000001", id)
            .replace("gpt-5.4", model);
        std::fs::write(&rollout, fixture).expect("write rollout");
        let native = dir.path().join("codex");
        fake_agent(&native, "holds");
        let script = if wrapper {
            let wrapper = dir.path().join("node_modules/@openai/codex/bin/codex.js");
            fake_agent(&wrapper, "runs");
            wrapper
        } else {
            native
        };
        let home = dir.path().to_path_buf();
        Self { dir, home, script, rollout }
    }

    pub(crate) fn args(&self) -> Vec<PathBuf> {
        let mut args = Vec::new();
        if self.script.extension().is_some_and(|e| e == "js") {
            args.push(self.dir.path().join("codex"));
        }
        args.extend([self.rollout.clone(), self.dir.path().to_path_buf()]);
        args
    }

    pub(crate) fn with_home(mut self, home: &Path) -> Self {
        let sessions = home.join("sessions/2026/10/05");
        std::fs::create_dir_all(&sessions).expect("make the account's sessions directory");
        let path = sessions.join(self.rollout.file_name().expect("rollout name"));
        std::fs::rename(&self.rollout, &path).expect("put the rollout in the account");
        self.home = home.to_path_buf();
        self.rollout = path;
        self
    }

    pub(crate) fn direct_client(&self, name: &str) -> PathBuf {
        let path = self.native(name);
        std::fs::write(path.with_extension("files"), self.rollout.to_str().expect("rollout path"))
            .expect("client rollout");
        path
    }

    pub(crate) fn command_line(&self) -> String {
        let args: Vec<String> =
            std::iter::once(self.script.clone()).chain(self.args()).map(|p| p.to_string_lossy().into_owned()).collect();
        format!(
            "env CODEX_HOME={} {}",
            crate::agents::quote(&self.home.to_string_lossy()),
            crate::agents::join_args(&args),
        )
    }

    pub(crate) fn signal(&self, name: &str, contents: &str) {
        signal(self.dir.path(), name, contents);
    }

    pub(crate) fn append(&self, text: &str) {
        append(&self.rollout, text);
    }

    pub(crate) fn serve(&self, cwd: &Path) -> Running {
        self.serve_roots(cwd, &[&self.rollout])
    }

    pub(crate) fn serve_roots(&self, cwd: &Path, paths: &[&Path]) -> Running {
        let script = self.prepare_daemon(cwd, paths);
        let daemon =
            Running::spawn(std::process::Command::new(&script).arg("app-server").env("CODEX_HOME", &self.home));
        self.register_daemon(daemon.pid(), paths);
        daemon
    }

    pub(crate) fn prepare_daemon(&self, cwd: &Path, paths: &[&Path]) -> PathBuf {
        for path in paths {
            let text = std::fs::read_to_string(path).expect("read rollout");
            std::fs::write(path, text.replace("/tmp/project", &cwd.to_string_lossy())).expect("session folder");
        }
        let script = self.native("daemon");
        let files = paths.iter().map(|p| p.to_str().expect("path")).collect::<Vec<_>>().join("\n");
        std::fs::write(script.with_extension("files"), files).expect("daemon files");
        script
    }

    pub(crate) fn register_daemon(&self, pid: i32, paths: &[&Path]) {
        let state = self.home.join("app-server-daemon");
        std::fs::create_dir_all(&state).expect("create daemon state");
        std::fs::write(state.join("daemon.pid"), format!("{{\"pid\":{pid}}}")).expect("write daemon pid");
        wait_until("the daemon opens its rollouts", || {
            let open = crate::process::open_files(pid);
            paths.iter().all(|path| open.iter().any(|file| file == path))
        });
    }

    pub(crate) fn native(&self, name: &str) -> PathBuf {
        let dir = self.dir.path().join(name);
        std::fs::create_dir_all(&dir).expect("fake folder");
        let script = dir.join("codex");
        if !script.exists() {
            fake_program(&dir, "codex");
        }
        std::fs::write(script.with_extension("hold"), "").expect("hold the client");
        script
    }

    pub(crate) fn served_command_line(&self, signals: &Path) -> String {
        let script = self.dir.path().join("tui/codex");
        fake_agent(&script, "codex");
        let args = [script.as_path(), Path::new("tui"), signals].map(|p| p.to_string_lossy().into_owned());
        format!(
            "env CODEX_HOME={} {}",
            crate::agents::quote(&self.home.to_string_lossy()),
            crate::agents::join_args(&args)
        )
    }

    pub(crate) fn agent(&self, cwd: &Path) -> Running {
        self.client(cwd, &[])
    }

    pub(crate) fn client(&self, cwd: &Path, args: &[&str]) -> Running {
        self.client_with_env(cwd, args, None)
    }

    pub(crate) fn client_with_env(&self, cwd: &Path, args: &[&str], var: Option<(&str, &str)>) -> Running {
        let mut command = std::process::Command::new(self.native("client"));
        for name in daemon_excluded_env() {
            command.env_remove(name);
        }
        let running = Running::spawn(command.args(args).current_dir(cwd).env("CODEX_HOME", &self.home).envs(var));
        wait_until("the native client is visible with its home", || {
            crate::process::env(running.pid())
                .iter()
                .any(|(key, value)| key == "CODEX_HOME" && Path::new(value) == self.home)
        });
        running
    }
}

pub(crate) fn daemon_excluded_env() -> [&'static str; 6] {
    super::rollout::DAEMON_EXCLUDED_ENV
}

impl Drop for FakeCodex {
    fn drop(&mut self) {
        self.signal("quit", "");
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn registration(pid: i32, executable: &Path, id: &str) -> Vec<u8> {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    let argv = [executable.to_str().expect("executable"), "resume", id].map(|arg| STANDARD.encode(arg)).join(",");
    signed_report(pid, &format!("argv={argv}"))
}

#[cfg(target_os = "macos")]
pub(crate) fn clear_registration(pid: i32) -> Vec<u8> {
    signed_report(pid, "clear=1")
}

#[cfg(target_os = "macos")]
fn signed_report(pid: i32, data: &str) -> Vec<u8> {
    use sha2::{Digest, Sha256};

    let token = crate::process::env(pid)
        .into_iter()
        .find(|(key, _)| key == "OSC7577_TOKEN")
        .expect("the native client has its pane's token")
        .1;
    let at = std::time::UNIX_EPOCH.elapsed().expect("Unix seconds").as_secs();
    let body = format!("pid={pid}:time={at}:{data}");
    let mac = crate::text::hex(&Sha256::digest(format!("{body}:{token}")));
    format!("\x1b]7577;{body}:mac={mac}\x1b\\").into_bytes()
}
