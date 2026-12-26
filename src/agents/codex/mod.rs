use std::path::PathBuf;
use std::time::SystemTime;

use crate::accounts::login::{Login, State};
use crate::agents::activity::{Activity, BRAILLE, glyph};
use crate::agents::context::counting::Ledger;
use crate::agents::context::discovery::{self, Job};
use crate::agents::context::{CodexAccount, CodexResume, Compaction, Context, Look, Record};

const ACTION_REQUIRED: [&str; 2] = ["[ ! ] Action Required", "[ . ] Action Required"];

pub(in crate::agents) const NAME: &str = "codex";
pub(in crate::agents) const ACCOUNT: Option<crate::agents::AccountHome> = Some(crate::agents::AccountHome {
    env: "CODEX_HOME",
    default: &[".codex"],
    subdir: None,
    links: &["config.toml", "AGENTS.md", "prompts", "skills", "rules"],
    remove: &[],
    login: &["login"],
    status: Some(&["login", "status"]),
    tokens: &["CODEX_API_KEY", "OPENAI_API_KEY"],
});
pub(in crate::agents) const TITLE: &str = "Codex";
pub(in crate::agents) const COMMAND: &str = "codex";
pub(in crate::agents) const MODEL_FLAG: &str = "--model";
pub(in crate::agents) const MODEL_ALIAS: Option<&str> = Some("-m");
pub(in crate::agents) const COMPACT: Option<crate::agents::Compact> =
    Some(crate::agents::Compact { command: "/compact", keeps: false });

pub(in crate::agents) const EFFORT: Option<crate::agents::Effort> = Some(crate::agents::Effort {
    levels: &["minimal", "low", "medium", "high", "xhigh"],
    flags: &[],
    config: Some("model_reasoning_effort"),
});
pub(in crate::agents) const ADD_DIR: Option<&str> = Some("--add-dir");
pub(in crate::agents) const SYSTEM_PROMPT_FILE: Option<&str> = None;
pub(in crate::agents) const UNATTENDED: &[&str] = &["--dangerously-bypass-approvals-and-sandbox"];
pub(in crate::agents) const STATUS_BY_FOLDER: bool = false;
pub(in crate::agents) const RECORD_BY_FOLDER: bool = true;
pub(in crate::agents) const MODELS: &[&str] = &[];
pub(in crate::agents) const CATALOGUE: Option<fn() -> Vec<String>> = None;
pub(in crate::agents) const MODES: crate::agents::ModeTable = &[
    ("read only", &["--sandbox", "read-only"]),
    ("workspace write", &["--sandbox", "workspace-write"]),
    ("no sandbox, no approvals (dangerous)", &["--dangerously-bypass-approvals-and-sandbox"]),
];
pub(in crate::agents) const HOLDS_PROMPTS: bool = true;
pub(in crate::agents) const BRACKETED_WHEN_READY: bool = false;
pub(in crate::agents) const CONFIRMS_PROMPT: bool = false;
pub(in crate::agents) const LOCAL_COMMAND: bool = false;
pub(in crate::agents) const INPUT_BOX: Option<bool> = None;
pub(in crate::agents) const SURVEY: bool = false;
pub(in crate::agents) const HEADLESS: Option<crate::agents::headless::Spec> = Some(crate::agents::headless::Spec {
    command: headless::command,
    read: headless::read,
    bot: Some(BOT),
    recap: true,
    stderr: false,
    prepare: None,
    ended: None,
});
#[cfg(target_os = "linux")]
const BOT_WHY: &str = "its sandbox cannot reach cornercase";
#[cfg(not(target_os = "linux"))]
const BOT_WHY: &str = "its sandbox is not known to reach cornercase on this system";
const BOT: crate::agents::headless::BotSupport = crate::agents::headless::BotSupport {
    accesses: &[crate::agents::headless::Access::Full],
    why: Some(BOT_WHY),
    reads_anywhere: true,
    reads_git: false,
    effort_needs_model: false,
};
pub(in crate::agents) const BREAKDOWN: Option<crate::agents::breakdown::Spec> = None;
pub(in crate::agents) const USAGE: Option<crate::agents::usage::Spec> = Some(crate::agents::usage::Spec {
    command: usage::command,
    requests: usage::requests,
    answer: usage::answer,
    no_limits: "no plan limits for this account",
});
pub(in crate::agents) const UNFOUND: &str = "Codex needs a saved rollout that cornercase can identify for this pane";
pub(in crate::agents) const TELLS_AWAITED: bool = false;

pub(in crate::agents) fn login(text: &str) -> Login {
    let line =
        text.lines().map(str::trim).find(|line| line.starts_with("Logged in") || line.starts_with("Not logged in"));
    match line {
        Some(line) if line.starts_with("Not") => Login::of(State::SignedOut),
        Some(line) => {
            let plan = if line.contains("ChatGPT") {
                Some("chatgpt")
            } else if line.contains("API key") {
                Some("api key")
            } else {
                None
            };
            Login { state: State::SignedIn, email: None, plan: plan.map(str::to_string) }
        }
        None => Login::default(),
    }
}

pub(in crate::agents) fn normalized(args: &[String]) -> Vec<String> {
    args.to_vec()
}

pub(in crate::agents) fn options(args: &[String]) -> &[String] {
    args.split(|arg| arg == "--").next().unwrap_or_default()
}

#[expect(clippy::unnecessary_wraps, reason = "Known dispatch shares an optional resume signature across agents")]
pub(in crate::agents) fn resume(args: Vec<String>, conversation: String) -> Option<Vec<String>> {
    Some([vec!["resume".into()], args, vec![conversation]].concat())
}

const NPM_SCRIPT: [&str; 3] = ["codex", "bin", "codex.js"];

pub(in crate::agents) fn runs_as(arg: &str) -> bool {
    discovery::npm_script(arg, &NPM_SCRIPT)
}

fn activity(title: &str, turn: bool) -> Activity {
    if ACTION_REQUIRED.iter().any(|prefix| title.starts_with(prefix)) {
        Activity::Waiting
    } else if turn || glyph(title).is_some_and(|g| BRAILLE.contains(&g)) {
        Activity::Working
    } else {
        Activity::Idle
    }
}

pub(crate) fn thread_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

type Discovery = (u64, rollout::Fallback, Option<rollout::Selected>);

#[derive(Debug, Default)]
pub(in crate::agents) struct Reader {
    rollout: Option<rollout::Rollout>,
    account: Option<CodexAccount>,
    revision: Option<std::sync::Arc<()>>,
    finding: Job<Discovery>,
    lookup: rollout::Lookup,
    fallback: rollout::Fallback,
    args: Vec<String>,
    generation: u64,
}

impl Reader {
    pub(in crate::agents) fn update(
        &mut self,
        look: &Look<'_>,
        since: SystemTime,
        shown: &mut Option<Context>,
        ledger: &mut Ledger,
    ) -> Option<SystemTime> {
        self.request(look, shown);
        self.poll();
        if !self.finding.running() {
            let (pid, generation, lookup) = (look.pid, self.generation, self.lookup.clone());
            let mut fallback = self.fallback.clone();
            self.finding.start(move || {
                let selected = lookup.find(pid, since, &mut fallback);
                (generation, fallback, selected)
            });
        }
        *shown = None;
        if let Some(rollout) = &mut self.rollout {
            rollout.update();
            if rollout.id().is_some() {
                self.revision.get_or_insert_with(std::sync::Arc::default);
            } else {
                self.revision = None;
            }
            *shown = rollout.context();
            ledger.apply(&rollout.path.to_string_lossy(), since, std::mem::take(&mut rollout.counted));
            return rollout.prompted();
        }
        None
    }

    fn poll(&mut self) {
        if let Some((generation, fallback, found)) = self.finding.take()
            && generation == self.generation
        {
            self.fallback = fallback;
            self.select(found);
        }
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(in crate::agents) fn alone_after_conflict(&self) -> Option<bool> {
        self.fallback.alone_after_conflict()
    }

    fn request(&mut self, look: &Look<'_>, shown: &mut Option<Context>) {
        let report = look
            .codex
            .as_ref()
            .filter(|_| rollout::native_reporter(&look.args))
            .map(|codex| codex.report.clone())
            .unwrap_or_default();
        let report = match (&self.lookup.report, report) {
            (CodexResume::Registered(_) | CodexResume::Cleared, CodexResume::Unknown) => CodexResume::Cleared,
            (_, report) => report,
        };
        let lookup = rollout::Lookup {
            report,
            assigned: look.account_dir.map(PathBuf::from),
            assigned_name: look.codex.as_ref().and_then(|codex| codex.assigned_name).map(str::to_string),
            system: look.codex.as_ref().and_then(|codex| codex.system_home).map(PathBuf::from),
            accounts: look.codex.as_ref().map(|codex| codex.accounts_root.to_path_buf()),
            direct_only: self.lookup.direct_only,
        };
        if lookup != self.lookup || look.args != self.args {
            self.generation += 1;
            self.lookup = lookup;
            self.args.clone_from(&look.args);
            self.select(None);
            *shown = None;
        }
    }

    fn select(&mut self, selected: Option<rollout::Selected>) {
        let path = selected.as_ref().map(|found| &found.path);
        let account = selected.as_ref().and_then(|found| found.account.as_ref());
        if path != self.rollout.as_ref().map(|rollout| &rollout.path) || account != self.account.as_ref() {
            self.revision = None;
            self.rollout = path.cloned().map(rollout::Rollout::new);
        }
        self.account = selected.and_then(|found| {
            self.lookup.direct_only |= found.supersedes_launch;
            found.account
        });
    }

    pub(in crate::agents) fn revision(&self) -> Option<std::sync::Weak<()>> {
        self.revision.as_ref().map(std::sync::Arc::downgrade)
    }

    pub(in crate::agents) fn account(&self) -> Option<&CodexAccount> {
        self.account.as_ref()
    }

    pub(in crate::agents) fn keeps_resume(&self, saved: &str) -> bool {
        match &self.lookup.report {
            CodexResume::Unknown => self.conversation().is_none() || self.account.is_some(),
            CodexResume::Registered(id) => id == saved && (self.conversation().is_none() || self.account.is_some()),
            CodexResume::Cleared => false,
        }
    }

    pub(in crate::agents) fn compaction(&self) -> Compaction {
        self.rollout.as_ref().map(rollout::Rollout::compaction).unwrap_or_default()
    }

    pub(in crate::agents) fn activity(&self, title: &str) -> Activity {
        activity(title, self.rollout.as_ref().is_some_and(rollout::Rollout::turn))
    }

    pub(in crate::agents) fn record(&self) -> Option<Record> {
        let rollout = self.rollout.as_ref()?;
        rollout.id()?;
        Some(Record::Codex(rollout.path.clone()))
    }

    pub(in crate::agents) fn conversation(&self) -> Option<&str> {
        self.rollout.as_ref()?.id()
    }
}

pub(in crate::agents) mod headless;
pub(in crate::agents) mod message;
pub(in crate::agents) mod rollout;
pub(crate) mod usage;

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
mod tests;
