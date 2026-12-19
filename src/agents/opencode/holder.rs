use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::NAME;
use crate::agents::context::discovery::{folder, named, variable};
use crate::{paths, process};

const SHARED_CHANNELS: [&str; 4] = ["latest", "dev", "beta", "next"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents) struct Held {
    pub(crate) client: i32,
    pub(crate) holder: i32,
    pub(crate) database: PathBuf,
}

#[derive(Deserialize)]
struct Registration {
    pid: i32,
}

pub(in crate::agents) fn held(pid: i32) -> Option<Held> {
    let mut family = vec![pid];
    family.extend(process::descendants(pid).into_iter().filter(|&child| is_opencode(child)));
    own(pid, &family).or_else(|| of_service(&family))
}

fn own(pid: i32, family: &[i32]) -> Option<Held> {
    let (holder, database) = family.iter().find_map(|&candidate| Some((candidate, database(candidate)?)))?;
    let client = if holder != pid && has_arg(holder, "serve") { process::parent(holder)? } else { holder };
    Some(Held { client, holder, database })
}

fn of_service(family: &[i32]) -> Option<Held> {
    let client = family.iter().copied().rev().find(|&candidate| !has_arg(candidate, "serve"))?;
    if elsewhere(&process::args(client)) {
        return None;
    }
    let file = File::open(registration(client)?).ok()?;
    let Registration { pid: holder } = serde_json::from_reader(BufReader::new(file)).ok()?;
    let database = (is_opencode(holder) && has_arg(holder, "serve")).then(|| database(holder))??;
    Some(Held { client, holder, database })
}

fn elsewhere(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--server" || arg.starts_with("--server="))
}

fn registration(client: i32) -> Option<PathBuf> {
    let env = process::env(client);
    let var = |name| variable(&env, name).map(PathBuf::from).filter(|path| path.is_absolute());
    let state = var("XDG_STATE_HOME").or_else(|| Some(var(paths::HOME_VAR)?.join(".local").join("state")))?;
    Some(state.join(NAME).join(registration_name(variable(&env, "OPENCODE_CHANNEL"))))
}

fn registration_name(channel: Option<&str>) -> String {
    match channel.filter(|channel| !SHARED_CHANNELS.contains(channel)) {
        Some(channel) => {
            let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
            format!("service-{}.json", channel.replace(|c| !safe(c), "-"))
        }
        None => "service.json".into(),
    }
}

fn database(pid: i32) -> Option<PathBuf> {
    let env = process::env(pid);
    let configured = variable(&env, "OPENCODE_DB").and_then(|value| Path::new(value).file_name()?.to_str());
    process::open_files(pid).into_iter().find(|path| is_database(path, configured))
}

fn is_database(path: &Path, named: Option<&str>) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    named.map_or_else(
        || name.starts_with(NAME) && Path::new(name).extension().is_some_and(|e| e == "db"),
        |named| name == named,
    )
}

fn is_opencode(pid: i32) -> bool {
    named(&process::args(pid), NAME)
}

fn has_arg(pid: i32, wanted: &str) -> bool {
    process::args(pid).iter().any(|arg| arg == wanted)
}

pub(in crate::agents) fn shared(pid: i32, own: &Held, cwd: &Path) -> bool {
    let others = process::all();
    let mut family = process::descendants(pid);
    family.extend(process::descendants(own.holder));
    family.extend([pid, own.holder]);
    others.into_iter().any(|other| {
        !family.contains(&other)
            && is_opencode(other)
            && folder(other).as_deref() == Some(cwd)
            && !serves_windows(other)
            && held(other).is_some_and(|held| held.database == own.database)
    })
}

fn serves_windows(pid: i32) -> bool {
    has_arg(pid, "--service") || has_arg(pid, "--stdio")
}

#[cfg(test)]
mod tests;
