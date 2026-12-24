use std::fs::{File, OpenOptions};
use std::io::{BufRead, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::time::Stamp;

const POLL: Duration = Duration::from_millis(20);
const MISCAST: i32 = 70;

pub(crate) fn play(program: &Path, args: &[String]) -> Option<i32> {
    let text = std::fs::read_to_string(program.with_extension("plays")).ok()?;
    let (sets, lines): (Vec<&str>, Vec<&str>) = text.lines().partition(|line| line.starts_with("env "));
    let missing: Vec<(&str, &str)> = sets
        .iter()
        .filter_map(|line| line.strip_prefix("env ")?.split_once('='))
        .filter(|(key, _)| std::env::var_os(key).is_none_or(|set| set.is_empty()))
        .collect();
    if !missing.is_empty() {
        let _ = Command::new(program).args(args).envs(missing).exec();
        return Some(MISCAST);
    }
    let (part, own) = lines.split_first()?;
    Some(act(part, own, args))
}

fn act(part: &str, own: &[&str], args: &[String]) -> i32 {
    match (part, own) {
        ("holds", _) => holds(args),
        ("reads", _) => typed(|_| {}),
        ("runs", _) => runs(own, args, None),
        ("runs and moves to", &[folder, ref own @ ..]) => runs(own, args, Some(folder)),
        ("runs once there is", &[file, ref own @ ..]) => {
            waits_for(Path::new(file));
            runs(own, args, None)
        }
        ("sleeps", _) => sleeps(args),
        ("codex", _) => codex(args),
        ("gemini", _) => gemini(args),
        ("copilot", &[signals, id]) => copilot(args, signals, id),
        _ => MISCAST,
    }
}

fn watch(dir: &Path, mut each: impl FnMut()) {
    while dir.is_dir() && !dir.join("quit").exists() {
        each();
        std::thread::sleep(POLL);
    }
}

fn waits_for(file: &Path) {
    while file.parent().is_some_and(Path::is_dir) && !file.exists() {
        std::thread::sleep(POLL);
    }
}

fn taken(dir: &Path, signal: &str) -> Option<String> {
    let seen = dir.join(format!(".{signal}.seen"));
    std::fs::rename(dir.join(signal), &seen).ok()?;
    std::fs::read_to_string(seen).ok()
}

fn typed(mut each: impl FnMut(&str)) -> i32 {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        each(&line);
    }
    0
}

fn title(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "\x1b]0;{text}\x07").and_then(|()| out.flush());
}

fn shows_title(dir: &Path) {
    if let Some(text) = taken(dir, "title") {
        title(&text);
    }
}

fn shows_titles(dir: &str) {
    let dir = PathBuf::from(dir);
    std::thread::spawn(move || watch(&dir, || shows_title(&dir)));
}

fn holds(args: &[String]) -> i32 {
    let paths = || args.iter().map(Path::new);
    let Some(dir) = paths().find(|path| path.is_dir()) else { return MISCAST };
    let mut held: Vec<File> = paths().filter(|path| path.is_file()).filter_map(|path| File::open(path).ok()).collect();
    watch(dir, || {
        shows_title(dir);
        if let Some(next) = taken(dir, "switch") {
            held = next.lines().filter_map(|path| File::open(path).ok()).collect();
        }
        if let Some(program) = taken(dir, "start") {
            let _ = Command::new(program).arg(dir).env_clear().spawn();
        }
    });
    0
}

fn runs(own: &[&str], args: &[String], to: Option<&str>) -> i32 {
    let mut words = own.iter().copied().chain(args.iter().map(String::as_str));
    let Some(program) = words.next() else { return MISCAST };
    let Ok(mut child) = Command::new(program).args(words).spawn() else { return MISCAST };
    if let Some(folder) = to {
        let _ = std::env::set_current_dir(folder);
    }
    child.wait().ok().and_then(|status| status.code()).unwrap_or(1)
}

fn sleeps(args: &[String]) -> i32 {
    let Some(seconds) = args.first().and_then(|seconds| seconds.parse().ok()) else { return MISCAST };
    std::thread::sleep(Duration::from_secs(seconds));
    0
}

fn codex(args: &[String]) -> i32 {
    let [_, signals, ..] = args else { return MISCAST };
    title("project");
    shows_titles(signals);
    typed(|_| title("⠴ fix the login | project"))
}

fn gemini(args: &[String]) -> i32 {
    let [session, signals, ..] = args else { return MISCAST };
    title("◇  Ready (project)");
    shows_titles(signals);
    let mut prompts = 0;
    typed(|line| {
        if line.starts_with(['/', '?', '!']) {
            println!("local command");
            return;
        }
        records_prompt(Path::new(session), prompts);
        prompts += 1;
        title("✦  Working… (project)");
    })
}

fn records_prompt(session: &Path, count: usize) {
    let at = Stamp(SystemTime::now() + Duration::from_millis(1));
    let line = format!(
        "{{\"id\":\"prompt-{count}\",\"timestamp\":\"{at}\",\"type\":\"user\",\"content\":[{{\"text\":\"prompt\"}}]}}\n"
    );
    let file = OpenOptions::new().append(true).open(session);
    let _ = file.and_then(|mut file| {
        file.write_all(line.as_bytes())?;
        file.set_modified(SystemTime::now())
    });
}

fn copilot(args: &[String], signals: &str, id: &str) -> i32 {
    let Some(home) = std::env::var_os("COPILOT_HOME").map(PathBuf::from) else { return MISCAST };
    let signals = Path::new(signals);
    if !signals.is_dir() {
        return 0;
    }
    let resumed = args.iter().find_map(|arg| arg.strip_prefix("--resume="));
    let mut session = Session::of(&home, resumed.unwrap_or(id));
    if resumed.is_none() {
        session.hold();
    }
    watch(signals, || {
        if session.held.is_none() && signals.join("prompted").exists() {
            session.hold();
        }
        if let Some(next) = taken(signals, "clear") {
            session.release();
            session = Session::of(&home, &next);
            session.hold();
        }
    });
    0
}

struct Session {
    folder: PathBuf,
    held: Option<File>,
}

impl Session {
    fn of(home: &Path, id: &str) -> Self {
        let folder = home.join("session-state").join(id);
        let _ = std::fs::create_dir_all(&folder);
        Self { folder, held: None }
    }

    fn mark(&self, kind: &str) -> PathBuf {
        self.folder.join(format!("inuse.{}.{kind}", std::process::id()))
    }

    fn hold(&mut self) {
        let _ = std::fs::write(self.mark("lock"), std::process::id().to_string());
        self.held = File::create(self.mark("hold")).ok();
    }

    fn release(&mut self) {
        self.held = None;
        for kind in ["lock", "hold"] {
            let _ = std::fs::remove_file(self.mark(kind));
        }
    }
}

#[cfg(test)]
mod tests;
