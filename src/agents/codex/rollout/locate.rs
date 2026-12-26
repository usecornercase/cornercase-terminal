use std::fs::canonicalize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::super::options;
use super::argv::{self, Launch};
use super::{begun, metadata, native_reporter, session_id, subagent};
use crate::accounts;
use crate::agents::context::discovery::{folder, same_variable};
use crate::agents::context::{CodexAccount, CodexResume};
use crate::{paths, process};

const SEEN_WITHIN: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::agents::codex) struct Lookup {
    pub(in crate::agents::codex) report: CodexResume,
    pub(in crate::agents::codex) assigned: Option<PathBuf>,
    pub(in crate::agents::codex) assigned_name: Option<String>,
    pub(in crate::agents::codex) system: Option<PathBuf>,
    pub(in crate::agents::codex) accounts: Option<PathBuf>,
    pub(in crate::agents::codex) direct_only: bool,
}

#[derive(Debug)]
pub(in crate::agents::codex) struct Selected {
    pub(in crate::agents::codex) path: PathBuf,
    pub(in crate::agents::codex) account: Option<CodexAccount>,
    pub(in crate::agents::codex) supersedes_launch: bool,
}

#[derive(Debug, Clone, Default)]
pub(in crate::agents::codex) struct Fallback {
    overlap: bool,
    only_newer: bool,
    known: Option<(i32, PathBuf)>,
    #[cfg(test)]
    #[cfg(unix)]
    last_alone: bool,
}

impl Lookup {
    pub(in crate::agents::codex) fn find(
        &self,
        pid: i32,
        since: SystemTime,
        fallback: &mut Fallback,
    ) -> Option<Selected> {
        let processes = chain(pid);
        let first = processes.first()?;
        let foreground = &first.1;
        if self.report == CodexResume::Cleared || !self.matches_reporter(foreground) {
            return None;
        }
        let mut owners: Vec<_> = processes.iter().filter(|(_, args)| owns_rollout(args)).collect();
        if owners.is_empty() && local_client(foreground) {
            owners.push(first);
        }
        let holders = holders(&owners)?;
        if let Some((_, home, args)) = holders.last() {
            let mut files: Vec<_> = holders.iter().flat_map(|(held, ..)| held.0.clone()).collect();
            files.sort_unstable();
            files.dedup();
            return self.client_held(Held(files), home, argv::native(args));
        }
        let (client, args) = owners.last()?;
        let home = home(*client)?;
        self.check_home(&home)?;
        let scene = Scene { client: *client, args: argv::native(args)?, home: &home, processes: &processes };
        let path = self.served(&scene, since, fallback)?;
        Some(self.selected(path, &home, false))
    }

    fn matches_reporter(&self, args: &[String]) -> bool {
        !matches!(self.report, CodexResume::Registered(_)) || native_reporter(args)
    }

    fn client_held(&self, direct: Held, home: &Path, args: Option<&[String]>) -> Option<Selected> {
        let path = single(direct.0.into_iter().filter(|path| !subagent(path)))?;
        self.check_home(home)?;
        let (id, _) = metadata(&path)?;
        if matches!(&self.report, CodexResume::Registered(reported) if *reported != id) {
            return None;
        }
        let supersedes = matches!(args.map(argv::launch), Some(Launch::Exact(launched)) if launched != id);
        Some(self.selected(path, home, supersedes))
    }

    fn check_home(&self, home: &Path) -> Option<()> {
        self.assigned.as_ref().is_none_or(|assigned| canonicalize(assigned).as_deref().ok() == Some(home)).then_some(())
    }

    fn selected(&self, path: PathBuf, home: &Path, supersedes_launch: bool) -> Selected {
        let account = if let Some(name) = &self.assigned_name {
            Some(CodexAccount::Named(name.clone()))
        } else if self.assigned.is_none()
            && self.system.as_ref().and_then(|p| canonicalize(p).ok()).as_deref() == Some(home)
        {
            Some(CodexAccount::System)
        } else {
            named_account(self.accounts.as_deref(), home)
        };
        Selected { path, account, supersedes_launch }
    }

    fn served(&self, scene: &Scene<'_>, since: SystemTime, fallback: &mut Fallback) -> Option<PathBuf> {
        if options(scene.args).iter().any(|arg| arg == "--no-daemon") {
            return None;
        }
        let held = daemon(scene.home).and_then(|pid| Held::new(pid, scene.home, false));
        let started = match (&self.report, argv::launch(scene.args)) {
            (CodexResume::Registered(id), _) => return held?.exact(id),
            (_, Launch::Exact(id)) if !self.direct_only => Some(id),
            (_, Launch::Unnamed) if !self.direct_only => None,
            _ => return None,
        };
        let own = started.and_then(|id| held.as_ref()?.exact(id));
        if !daemon_compatible(scene.client, scene.args) {
            return own;
        }
        let Some(cwd) = folder(scene.client) else { return own };
        let recent = held.as_ref().map(|held| held.recent(&cwd, since)).unwrap_or_default();
        let alone = fallback.poll_peers(scene, &cwd, held.as_ref())?;
        fallback.only_newer |= started.is_some();
        fallback.select(scene.client, alone, own, (recent, since))
    }
}

struct Scene<'a> {
    client: i32,
    args: &'a [String],
    home: &'a Path,
    processes: &'a [(i32, Vec<String>)],
}

impl Fallback {
    fn poll_peers(&mut self, scene: &Scene<'_>, cwd: &Path, held: Option<&Held>) -> Option<bool> {
        let pids = process::all();
        if !pids.contains(&scene.client) {
            return None;
        }
        let mut alone = true;
        for pid in pids.into_iter().filter(|pid| scene.processes.iter().all(|(own, _)| own != pid)) {
            let args = process::args(pid);
            let Some(args) = argv::native(&args).filter(|args| argv::chats(args)) else { continue };
            let (home, folder) = (home(pid), folder(pid));
            if process::args(pid).is_empty() {
                continue;
            }
            if let Some(here) = peer_here(home.as_deref(), folder, (scene.home, cwd)) {
                alone &= !self.observe_peer(args, here, |id| held?.exact(id), cwd);
            }
        }
        self.observe(alone);
        Some(alone)
    }

    fn observe_peer(
        &mut self,
        args: &[String],
        here: bool,
        exact: impl Fn(&str) -> Option<PathBuf>,
        cwd: &Path,
    ) -> bool {
        self.only_newer = true;
        let mut brought = false;
        if let Launch::Exact(id) = argv::launch(args) {
            self.known.take_if(|(_, path)| session_id(path) == Some(id));
            brought = exact(id).is_some_and(|path| began_in(&path, cwd));
        }
        here || brought || argv::may_leave_its_folder(args)
    }

    fn observe(&mut self, alone: bool) {
        self.overlap |= !alone;
        #[cfg(test)]
        #[cfg(unix)]
        {
            self.last_alone = alone;
        }
    }

    fn select(
        &mut self,
        client: i32,
        alone: bool,
        own: Option<PathBuf>,
        (recent, since): (Vec<PathBuf>, SystemTime),
    ) -> Option<PathBuf> {
        let known = self.known.as_ref().filter(|(pid, _)| *pid == client).map(|(_, path)| path.clone());
        let mut recent = recent.into_iter();
        let written = match (recent.next(), recent.next()) {
            (None, _) => own.clone(),
            (Some(path), None) => Some(path).filter(|path| {
                [&own, &known].into_iter().any(|proven| proven.as_ref() == Some(path))
                    || !self.only_newer
                    || begun(path).is_some_and(|at| at + SEEN_WITHIN >= since)
            }),
            _ => None,
        };
        let path = match known {
            _ if !self.overlap => written,
            Some(known) if own.as_ref() != Some(&known) => written.filter(|path| alone && *path == known),
            _ => own,
        }?;
        self.known = Some((client, path.clone()));
        Some(path)
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(in crate::agents::codex) fn alone_after_conflict(&self) -> Option<bool> {
        self.overlap.then_some(self.last_alone)
    }
}

fn peer_here(home: Option<&Path>, folder: Option<PathBuf>, (shared, cwd): (&Path, &Path)) -> Option<bool> {
    if home.is_some_and(|home| home != shared) {
        return None;
    }
    let here = folder.or_else(|| home.map(|_| cwd.to_path_buf()))? == cwd;
    (home.is_some() || here).then_some(here)
}

fn named_account(root: Option<&Path>, home: &Path) -> Option<CodexAccount> {
    let root = root?;
    let parent = canonicalize(root.join("codex")).ok()?;
    let name = home.strip_prefix(parent).ok()?.to_str()?;
    accounts::valid(name).then(|| CodexAccount::Named(name.to_string()))
}

fn chain(pid: i32) -> Vec<(i32, Vec<String>)> {
    let mut found = vec![(pid, process::args(pid))];
    while let Some((pid, args)) = found.last().filter(|_| found.len() < 16) {
        if !client_branch(*pid, args) {
            break;
        }
        let children = process::children(*pid).into_iter().map(|child| (child, process::args(child)));
        let Some(child) = single(children.filter(|(child, args)| client_branch(*child, args))) else { break };
        found.push(child);
    }
    found
}

fn holders<'a>(owners: &[&'a (i32, Vec<String>)]) -> Option<Vec<(Held, PathBuf, &'a [String])>> {
    let mut found = Vec::new();
    for (pid, args) in owners {
        let Some(home) = home(*pid) else { continue };
        let held = Held::new(*pid, &home, true)?;
        if !held.0.is_empty() {
            found.push((held, home, args.as_slice()));
        }
    }
    Some(found)
}

fn client_branch(pid: i32, args: &[String]) -> bool {
    owns_rollout(args) || wrapper(pid, args)
}

fn wrapper(pid: i32, args: &[String]) -> bool {
    let runs_as = super::super::runs_as;
    match args {
        [first, script, ..] => {
            runs_as(first)
                || shell(first) && runs_as(script)
                || crate::agents::is_program(first, "node") && (runs_as(script) || linked_npm_script(pid, script))
        }
        [first] => runs_as(first),
        [] => false,
    }
}

fn linked_npm_script(pid: i32, script: &str) -> bool {
    let script = Path::new(script);
    let path = if script.is_absolute() {
        canonicalize(script).ok()
    } else {
        process::cwd(pid).and_then(|cwd| canonicalize(cwd.join(script)).ok())
    };
    path.as_deref().and_then(Path::to_str).is_some_and(super::super::runs_as)
}

fn shell(arg: &str) -> bool {
    Path::new(arg).file_name().and_then(|name| name.to_str()).is_some_and(process::is_shell)
}

fn local_client(args: &[String]) -> bool {
    let Some((exe, args)) = args.split_first() else { return false };
    let rest = if shell(exe) { args.get(1..).unwrap_or_default() } else { args };
    !argv::app_server(rest)
}

fn owns_rollout(args: &[String]) -> bool {
    native_reporter(args)
        || matches!(args, [interpreter, script, rest @ ..] if shell(interpreter) && is_codex(script) && !argv::app_server(rest))
}

pub(in crate::agents::codex) const DAEMON_EXCLUDED_ENV: [&str; 6] = [
    "CODEX_EXEC_SERVER_URL",
    "OPENAI_FEDERATION_RULE_ID",
    "OPENAI_IDENTITY_TOKEN_FILE",
    "OPENAI_IDENTITY_TOKEN_SOURCE",
    "OPENAI_SPIFFE_AUDIENCE",
    "OPENAI_SPIFFE_ID",
];

fn daemon_compatible(pid: i32, args: &[String]) -> bool {
    argv::daemon_compatible(args)
        && !process::env(pid).iter().any(|(key, _)| DAEMON_EXCLUDED_ENV.iter().any(|name| same_variable(key, name)))
}

fn daemon(home_dir: &Path) -> Option<i32> {
    let state = canonicalize(home_dir.join("app-server-daemon")).ok()?;
    if !state.starts_with(home_dir) {
        return None;
    }
    let mut pids: Vec<_> =
        ["daemon.pid", "app-server.pid"].iter().filter_map(|name| daemon_pid(&state, name)).collect();
    pids.sort_unstable();
    pids.dedup();
    let pid = single(pids.into_iter())?;
    (home(pid).as_deref() == Some(home_dir) && argv::native(&process::args(pid)).is_some_and(argv::app_server))
        .then_some(pid)
}

fn daemon_pid(state: &Path, name: &str) -> Option<i32> {
    let path = state.join(name);
    if !std::fs::symlink_metadata(&path).ok()?.is_file() {
        return None;
    }
    let file = std::fs::read_to_string(path).ok()?;
    let pid = i32::try_from(serde_json::from_str::<Value>(&file).ok()?.get("pid")?.as_i64()?).ok()?;
    (pid > 0 && process::alive(pid)).then_some(pid)
}

fn is_codex(arg: &str) -> bool {
    crate::agents::is_program(arg, "codex")
}

pub(super) fn home(pid: i32) -> Option<PathBuf> {
    let env = process::env(pid);
    let path = variable(&env, "CODEX_HOME").ok()?.map_or_else(
        || variable(&env, paths::HOME_VAR).ok()?.map(|value| Path::new(value).join(".codex")),
        |value| Some(PathBuf::from(value)),
    )?;
    let path = if path.is_absolute() { path } else { process::cwd(pid)?.join(path) };
    canonicalize(path).ok().filter(|path| path.is_dir())
}

fn variable<'a>(env: &'a [(String, String)], name: &str) -> Result<Option<&'a str>, ()> {
    let mut values = env.iter().filter_map(|(key, value)| same_variable(key, name).then_some(value.as_str()));
    let first = values.next();
    values.all(|other| Some(other) == first).then_some(first.filter(|v| !v.is_empty())).ok_or(())
}

fn single<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let item = items.next()?;
    items.next().is_none().then_some(item)
}

struct Held(Vec<PathBuf>);

impl Held {
    fn new(pid: i32, home: &Path, direct: bool) -> Option<Self> {
        let lexical = home.join("sessions");
        let sessions = canonicalize(&lexical).ok().filter(|path| path.starts_with(home) && path != home);
        let mut files = Vec::new();
        for path in process::open_files(pid).into_iter().filter(|p| rollout_name(p)) {
            let within = sessions.as_ref().filter(|root| path.starts_with(root));
            if !direct && within.is_none() && !path.starts_with(&lexical) {
                continue;
            }
            let resolved = canonicalize(&path).ok()?;
            if !resolved.starts_with(within?) || resolved.file_name() != path.file_name() {
                return None;
            }
            files.push(resolved);
        }
        files.sort_unstable();
        files.dedup();
        Some(Self(files))
    }

    fn exact(&self, id: &str) -> Option<PathBuf> {
        let path = single(self.0.iter().filter(|path| session_id(path) == Some(id)))?;
        metadata(path).map(|_| path.clone())
    }

    fn recent(&self, cwd: &Path, since: SystemTime) -> Vec<PathBuf> {
        let recent = |path: &Path| path.metadata().and_then(|m| m.modified()).is_ok_and(|modified| modified >= since);
        self.0.iter().filter(|path| recent(path) && began_in(path, cwd)).cloned().collect()
    }
}

fn began_in(path: &Path, cwd: &Path) -> bool {
    metadata(path).is_some_and(|(_, dir)| dir.and_then(|dir| canonicalize(dir).ok()).as_deref() == Some(cwd))
}

fn rollout_name(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "jsonl")
        && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("rollout-"))
}

#[cfg(test)]
mod tests;
