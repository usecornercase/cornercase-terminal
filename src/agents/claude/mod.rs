use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use self::transcript::{Limits, Running, Subagents, Transcript, live, model_flag, transcript_path};
use crate::accounts::login::{Login, State};
use crate::agents::activity::{Activity, BRAILLE, glyph};
use crate::agents::breakdown::Target;
use crate::agents::context::counting::Ledger;
use crate::agents::context::discovery::{self, Job};
use crate::agents::context::{Compaction, Context, Look, Record, SessionState};

pub(in crate::agents) const NAME: &str = "claude";
pub(in crate::agents) const ACCOUNT: Option<crate::agents::AccountHome> = Some(crate::agents::AccountHome {
    env: "CLAUDE_CONFIG_DIR",
    default: &[".claude"],
    subdir: None,
    links: &[
        "settings.json",
        "settings.local.json",
        "CLAUDE.md",
        "agents",
        "commands",
        "skills",
        "plugins",
        "output-styles",
        "hooks",
        "keybindings.json",
        "statusline*",
    ],
    remove: &["CLAUDE_SECURESTORAGE_CONFIG_DIR"],
    login: &["auth", "login"],
    status: Some(&["auth", "status", "--json"]),
    tokens: &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"],
});
pub(in crate::agents) const TITLE: &str = "Claude Code";
pub(in crate::agents) const COMMAND: &str = "claude";
pub(in crate::agents) const MODEL_FLAG: &str = "--model";
pub(in crate::agents) const MODEL_ALIAS: Option<&str> = None;
pub(in crate::agents) const COMPACT: Option<crate::agents::Compact> =
    Some(crate::agents::Compact { command: "/compact", keeps: true });

pub(in crate::agents) const EFFORT: Option<crate::agents::Effort> = Some(crate::agents::Effort {
    levels: &["low", "medium", "high", "xhigh", "max"],
    flags: &["--effort"],
    config: None,
});
pub(in crate::agents) const ADD_DIR: Option<&str> = Some("--add-dir");
pub(in crate::agents) const SYSTEM_PROMPT_FILE: Option<&str> = Some("--append-system-prompt-file");
pub(in crate::agents) const UNATTENDED: &[&str] = &["--dangerously-skip-permissions"];
pub(in crate::agents) const NEVER_ASKS: crate::agents::ModeTable = &[
    ("bypass permissions (dangerous)", &["--permission-mode", "bypassPermissions"]),
    ("bypass permissions (dangerous)", &["--permission-mode=bypassPermissions"]),
];
pub(in crate::agents) const STATUS_BY_FOLDER: bool = false;
pub(in crate::agents) const RECORD_BY_FOLDER: bool = false;
pub(in crate::agents) const MODELS: &[&str] = &["opus", "sonnet", "haiku"];
pub(in crate::agents) const CATALOGUE: Option<fn() -> Vec<String>> = None;
pub(in crate::agents) const MODES: crate::agents::ModeTable = &[
    ("accept edits", &["--permission-mode", "acceptEdits"]),
    ("auto", &["--permission-mode", "auto"]),
    ("plan", &["--permission-mode", "plan"]),
    ("skip permissions (dangerous)", &["--dangerously-skip-permissions"]),
];
pub(in crate::agents) const HOLDS_PROMPTS: bool = false;
pub(in crate::agents) const BRACKETED_WHEN_READY: bool = true;
pub(in crate::agents) const CONFIRMS_PROMPT: bool = true;
const NPM_SCRIPT: [&str; 3] = ["@anthropic-ai", "claude-code", "cli.js"];
pub(in crate::agents) const LOCAL_COMMAND: bool = false;
pub(in crate::agents) const USAGE: Option<crate::agents::usage::Spec> = Some(crate::agents::usage::Spec {
    command: usage::command,
    requests: usage::requests,
    answer: usage::answer,
    no_limits: "no plan limits for this account (API key, Bedrock or Vertex)",
});
pub(in crate::agents) const HEADLESS: Option<crate::agents::headless::Spec> = Some(crate::agents::headless::Spec {
    command: headless::command,
    read: headless::read,
    bot: Some(BOT),
    recap: true,
    stderr: false,
    prepare: None,
    ended: None,
});
const BOT: crate::agents::headless::BotSupport = crate::agents::headless::BotSupport {
    accesses: &[crate::agents::headless::Access::Cornercase, crate::agents::headless::Access::Full],
    why: None,
    reads_anywhere: true,
    reads_git: true,
    effort_needs_model: false,
};
pub(in crate::agents) const BREAKDOWN: Option<crate::agents::breakdown::Spec> =
    Some(crate::agents::breakdown::Spec { probe: breakdown::probe });
pub(in crate::agents) const UNFOUND: &str = "Claude Code has not said yet which conversation it is in";
pub(in crate::agents) const TELLS_AWAITED: bool = true;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    logged_in: bool,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    subscription_type: Option<String>,
}

pub(in crate::agents) fn login(text: &str) -> Login {
    let start = text.find('{').unwrap_or(0);
    let Ok(status) = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Status>().next().transpose() else {
        return Login::default();
    };
    match status {
        Some(Status { logged_in: true, email, subscription_type }) => {
            Login { state: State::SignedIn, email: clean(email), plan: clean(subscription_type) }
        }
        Some(_) => Login::of(State::SignedOut),
        None => Login::default(),
    }
}

fn clean(text: Option<String>) -> Option<String> {
    text.map(|text| crate::text::one_line(&text)).filter(|text| !text.is_empty())
}

pub(in crate::agents) fn normalized(args: &[String]) -> Vec<String> {
    args.to_vec()
}

pub(in crate::agents) fn runs_as(arg: &str) -> bool {
    cfg!(windows) && discovery::npm_script(arg, &NPM_SCRIPT)
}

#[expect(clippy::unnecessary_wraps, reason = "Known dispatch shares an optional resume signature across agents")]
pub(in crate::agents) fn resume(args: Vec<String>, conversation: String) -> Option<Vec<String>> {
    Some([args, vec!["--resume".into(), conversation]].concat())
}

pub const CLAUDE_DIR_ENV: &str = "CLAUDE_CONFIG_DIR";
pub const CLAUDE_SESSION_ENV: [&str; 10] = [
    "CLAUDECODE",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
];
const SPINNER: [char; 4] = ['◐', '◓', '◑', '◒'];
const IDLE: char = '✳';
#[derive(Debug, Deserialize)]
struct Session {
    pid: Option<i64>,
    status: Option<String>,
    #[serde(rename = "sessionId")]
    id: Option<String>,
    cwd: Option<PathBuf>,
    #[serde(rename = "startedAt")]
    started_at: Option<u64>,
}

impl Session {
    fn read(dir: Option<&Path>, pid: i32, last: Option<Self>) -> Option<Self> {
        let text = std::fs::read_to_string(dir?.join("sessions").join(format!("{pid}.json"))).ok()?;
        Self::parse(&text, pid).or_else(|| last.filter(|last| last.pid == Some(i64::from(pid))))
    }

    fn parse(text: &str, pid: i32) -> Option<Self> {
        let session: Self = serde_json::from_str(text).ok()?;
        session.pid.is_none_or(|p| p == i64::from(pid)).then_some(session)
    }

    fn started(&self) -> Option<SystemTime> {
        SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_millis(self.started_at?))
    }

    fn activity(&self) -> Option<Activity> {
        match self.status.as_deref()? {
            "busy" => Some(Activity::Working),
            "shell" => Some(Activity::Shell),
            "waiting" => Some(Activity::Waiting),
            "idle" => Some(Activity::Idle),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub(in crate::agents) struct Reader {
    transcript: Option<Transcript>,
    subagents: Subagents,
    following: Job<Subagents>,
    session: Option<Session>,
    children: Vec<Running>,
    live: usize,
    home: Option<(i32, Vec<String>, Option<PathBuf>)>,
    probe_model: Option<String>,
    reported: Option<Activity>,
    watching: bool,
}

impl Reader {
    pub(in crate::agents) fn update(
        &mut self,
        look: &Look<'_>,
        since: SystemTime,
        shown: &mut Option<Context>,
        ledger: &mut Ledger,
    ) -> Option<SystemTime> {
        let home = self.home(look);
        self.watching = home.is_some();
        self.session = Session::read(home.as_deref(), look.pid, self.session.take());
        let found = home.as_deref().zip(self.session.as_ref()).and_then(|(dir, session)| {
            let cwd = session.cwd.as_deref()?;
            Some((dir, cwd, transcript_path(dir, cwd, session.id.as_deref()?)?))
        });
        let Some((dir, cwd, path)) = found else { return self.lost(shown) };
        if self.transcript.as_ref().is_none_or(|t| t.path != path) {
            self.transcript = None;
            *shown = None;
            self.probe_model = None;
        }
        let started = self.session.as_ref().and_then(Session::started);
        let transcript = self.transcript.get_or_insert_with(|| Transcript::new(path));
        transcript.started = started;
        let before = transcript.shown_key();
        transcript.update();
        let prompted = transcript.prompted;
        ledger.apply(&transcript.path.to_string_lossy(), since, std::mem::take(&mut transcript.counted));
        if transcript.shown_key() != before {
            let limits = Limits::read(dir, cwd, look);
            (*shown, self.probe_model) = (transcript.shown(&limits), transcript.probe_model(&limits));
        }
        let parent = transcript.path.with_extension("").join("subagents");
        if let Some(mut found) = self.following.take() {
            for (path, records) in std::mem::take(&mut found.records) {
                ledger.apply(&path.to_string_lossy(), since, records);
            }
            self.children = found.running();
            self.subagents = found;
        }
        if !self.following.running() {
            let state = std::mem::take(&mut self.subagents);
            self.following.start(move || state.read(&parent, since));
        }
        let busy = matches!(self.activity(&look.title), Activity::Working | Activity::Waiting);
        let interrupted = self.transcript.as_ref().and_then(|t| t.interrupted);
        self.live = live(&self.children, since, busy, interrupted, SystemTime::now());
        prompted
    }

    fn lost(&mut self, shown: &mut Option<Context>) -> Option<SystemTime> {
        self.transcript = None;
        self.live = 0;
        *shown = None;
        self.probe_model = None;
        None
    }

    fn home(&mut self, look: &Look<'_>) -> Option<PathBuf> {
        if let Some(dir) = look.account_dir {
            return Some(dir.to_path_buf());
        }
        if self.home.as_ref().is_none_or(|(pid, args, _)| *pid != look.pid || *args != look.args) {
            let own = (look.pid > 0).then(|| own_dir(&crate::process::env(look.pid))).flatten();
            self.home = Some((look.pid, look.args.clone(), own));
        }
        self.home.as_ref().and_then(|(_, _, own)| own.clone()).or_else(|| look.claude_dir.map(Path::to_path_buf))
    }

    pub(in crate::agents) fn compaction(&self) -> Compaction {
        self.transcript.as_ref().map(|transcript| transcript.compaction).unwrap_or_default()
    }

    pub(in crate::agents) fn refine(&mut self, reported: Option<Activity>) -> Option<Activity> {
        let first = self.reported != reported;
        self.reported = reported;
        let own = self.session.as_ref().and_then(Session::activity);
        Some(match (reported?, own) {
            (Activity::Done | Activity::Ready | Activity::Failed, Some(Activity::Shell)) => Activity::Shell,
            (Activity::Done | Activity::Failed, Some(Activity::Working)) if first => Activity::Working,
            (reported, _) => reported,
        })
    }

    pub(in crate::agents) fn subagents(&self) -> usize {
        self.live
    }

    pub(in crate::agents) fn scheduled(&self, now: SystemTime) -> bool {
        self.transcript.as_ref().is_some_and(|transcript| transcript.scheduled.holds(now))
    }

    pub(in crate::agents) fn activity(&self, title: &str) -> Activity {
        let activity =
            self.session.as_ref().and_then(Session::activity).or_else(|| from_title(title)).unwrap_or(Activity::Idle);
        let failed = self.transcript.as_ref().is_some_and(|t| t.failed);
        match activity {
            Activity::Idle | Activity::Waiting if failed => Activity::Failed,
            other => other,
        }
    }

    pub(in crate::agents) fn record(&self) -> Option<Record> {
        Some(Record::Claude(self.transcript.as_ref()?.path.clone()))
    }

    pub(in crate::agents) fn session_state(&self) -> SessionState {
        match (self.session.is_some(), self.watching) {
            (true, _) => SessionState::Read,
            (false, true) => SessionState::Pending,
            (false, false) => SessionState::Unwatched,
        }
    }

    pub(in crate::agents) fn conversation(&self) -> Option<&str> {
        self.transcript.as_ref().filter(|t| t.len > 0).and_then(|t| t.path.file_stem()?.to_str())
    }

    pub(in crate::agents) fn target(&self, pid: i32, account: Option<PathBuf>) -> Option<Target> {
        let folder = self.session.as_ref()?.cwd.clone()?;
        let model = self.probe_model.clone().or_else(|| model_flag(&self.home.as_ref()?.1));
        Some(Target { pid, conversation: self.conversation().map(str::to_string), folder, model, account })
    }

    pub(in crate::agents) fn folder(&self) -> Option<&Path> {
        self.session.as_ref()?.cwd.as_deref()
    }
}

pub(crate) fn claude_dir(home: Option<&Path>) -> Option<PathBuf> {
    claude_dir_from(std::env::var_os(CLAUDE_DIR_ENV), home)
}

fn own_dir(env: &[(String, String)]) -> Option<PathBuf> {
    Some(PathBuf::from(discovery::variable(env, CLAUDE_DIR_ENV)?)).filter(|dir| dir.is_absolute())
}

fn claude_dir_from(env: Option<OsString>, home: Option<&Path>) -> Option<PathBuf> {
    match env {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => home.map(|home| home.join(".claude")),
    }
}
fn from_title(title: &str) -> Option<Activity> {
    let glyph = glyph(title)?;
    if SPINNER.contains(&glyph) || BRAILLE.contains(&glyph) {
        Some(Activity::Working)
    } else if glyph == IDLE {
        Some(Activity::Idle)
    } else {
        None
    }
}

pub(in crate::agents) mod awaited;
pub(in crate::agents) mod breakdown;
pub(in crate::agents) mod headless;
pub(in crate::agents) mod message;
pub(crate) mod screen;
pub(in crate::agents) mod transcript;
pub(crate) mod usage;

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
pub(in crate::agents) mod tests;
