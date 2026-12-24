use std::time::{Duration, Instant, SystemTime};

use super::activity::Status;
use super::claude;
use super::context::SessionState;
use super::{Known, names_program};
use crate::term::bracketed;
use crate::text::{one_line, without_whitespace};

const SHELL_QUIET: Duration = Duration::from_millis(300);
const SHELL_LATEST: Duration = Duration::from_secs(5);
const AGENT_QUIET: Duration = Duration::from_secs(1);
const AGENT_GONE: Duration = Duration::from_secs(3);
const AGENT_LATEST: Duration = Duration::from_secs(30);
const SUBMIT_QUIET: Duration = Duration::from_millis(300);
const SUBMIT_LATEST: Duration = Duration::from_secs(3);
pub(crate) const CONFIRM_EVERY: Duration = Duration::from_secs(3);
pub(crate) const MAX_ENTERS: u8 = 5;
const MAX_TRUSTS: u8 = 8;
const MARKERS: [&str; 5] = ["❯", "›", ">", "▸", "→"];
const MENU_REACH: usize = 6;
const PROMPT_ROWS: usize = 3;
const SETPGID: &str = ":childsetpgid(";
const NOT_PERMITTED: &str = "):Operationnotpermitted";

#[derive(Debug, Clone, Copy)]
pub(crate) struct Pace {
    pub(crate) shell: Duration,
    pub(crate) agent: Duration,
    pub(crate) submit: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self { shell: SHELL_QUIET, agent: AGENT_QUIET, submit: SUBMIT_QUIET }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Spec {
    pub(crate) command: String,
    pub(crate) prompt: Option<String>,
    pub(crate) submit: bool,
    pub(crate) trusted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parked {
    Trust,
    Consent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Shell,
    Agent,
    Submit,
    Confirm,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Pasted {
    pub(crate) bracketed: bool,
    pub(crate) box_seen: Option<bool>,
    pub(crate) after: Duration,
    pub(crate) waited: Duration,
}

#[derive(Debug, Clone, Copy)]
struct Entered {
    first: Instant,
    last: Instant,
    enters: u8,
}

#[derive(Debug)]
pub(crate) struct Launch {
    pub(crate) term: u64,
    pub(crate) key: Option<u64>,
    pub(crate) after: Vec<u64>,
    pub(crate) told: bool,
    pub(crate) trust: Option<Trust>,
    pub(crate) resume: Option<Instant>,
    pub(crate) restart: Option<String>,
    pub(crate) confirm: Option<Duration>,
    spec: Spec,
    agent: bool,
    stage: Stage,
    since: Instant,
    output: Option<Instant>,
    trusts: u8,
    trusted_screen: Option<String>,
    line: String,
    echo: String,
    undrawn: bool,
    parked: Option<Parked>,
    entered: Option<Entered>,
    pasted: Option<SystemTime>,
    unpasted: Option<Instant>,
    command_at: Option<Instant>,
    report: Option<Pasted>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Reaction {
    pub(crate) status: Option<Status>,
    pub(crate) prompted: Option<SystemTime>,
    pub(crate) worked: Option<Instant>,
    pub(crate) clock: SystemTime,
    pub(crate) dialog: bool,
}

pub(crate) struct Seen<'a> {
    pub(crate) pace: Pace,
    pub(crate) read: Option<Instant>,
    pub(crate) shell_in_foreground: bool,
    pub(crate) bracketed_paste: bool,
    pub(crate) agent: Option<Known>,
    pub(crate) session: SessionState,
    pub(crate) application_cursor: bool,
    pub(crate) screen: &'a mut dyn FnMut() -> String,
    pub(crate) trust_prompt: &'a dyn Fn(&str) -> bool,
    pub(crate) trust: Trust,
    pub(crate) typed: &'a dyn Fn(&str) -> Result<String, Refusal>,
    pub(crate) reaction: Reaction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) reason: &'static str,
    pub(crate) message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trust {
    LeftToYou,
    Accepted,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Wait,
    Write(Vec<u8>),
    Done(Vec<u8>),
    Abandon,
    Refuse(Refusal),
    Enter(u8),
    Taken { enters: u8, seen: &'static str },
    NotTaken(u8),
}

impl Launch {
    pub(crate) fn new(term: u64, spec: Spec, now: Instant) -> Self {
        let confirm = (spec.submit && spec.prompt.is_some()).then_some(CONFIRM_EVERY);
        Self {
            term,
            key: None,
            after: Vec::new(),
            told: false,
            trust: None,
            resume: None,
            restart: None,
            confirm,
            spec,
            agent: true,
            stage: Stage::Shell,
            since: now,
            output: None,
            trusts: 0,
            trusted_screen: None,
            line: String::new(),
            echo: String::new(),
            undrawn: false,
            parked: None,
            entered: None,
            pasted: None,
            unpasted: None,
            command_at: None,
            report: None,
        }
    }

    pub(crate) fn wait_from(&mut self, now: Instant) {
        self.since = now;
        self.output = Some(now);
    }

    pub(crate) fn command(term: u64, command: String, now: Instant) -> Self {
        Self { agent: false, ..Self::new(term, Spec { command, prompt: None, submit: false, trusted: false }, now) }
    }

    pub(crate) fn resume(term: u64, command: String, trusted: bool, now: Instant, until: Instant) -> Self {
        let spec = Spec { command, prompt: None, submit: false, trusted };
        Self { trust: Some(Trust::LeftToYou), resume: Some(until), ..Self::new(term, spec, now) }
    }

    pub(crate) fn restart(term: u64, command: String, label: String, now: Instant, until: Instant) -> Self {
        Self { restart: Some(label), ..Self::resume(term, command, false, now, until) }
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(crate) fn trusted(&self) -> bool {
        self.spec.trusted
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub(crate) fn prompt(&self) -> Option<&str> {
        self.spec.prompt.as_deref()
    }

    pub(crate) fn holds(&self, now: Instant) -> bool {
        self.resume.is_some_and(|until| now < until) && self.parked.is_none()
    }

    pub(crate) fn enter(term: u64, now: Instant) -> Self {
        Self { stage: Stage::Submit, ..Self::command(term, String::new(), now) }
    }

    pub(crate) fn output(&mut self, now: Instant) {
        if self.parked.is_some() {
            self.since = now;
        }
        self.output = Some(now);
        self.undrawn = false;
        self.parked = None;
    }

    pub(crate) fn stage(&self) -> &'static str {
        match self.stage {
            Stage::Shell => "shell",
            Stage::Agent => match self.parked {
                Some(Parked::Consent) => "consent",
                Some(Parked::Trust) => "trust prompt",
                None if self.unpasted.is_some() => "paste",
                None => "agent",
            },
            Stage::Submit => "submit",
            Stage::Confirm => "confirm",
        }
    }

    pub(crate) fn kind(&self) -> &'static str {
        match (self.agent, self.spec.command.is_empty()) {
            (true, _) => "agent",
            (false, false) => "command",
            (false, true) => "enter",
        }
    }

    pub(crate) fn waits_for_you(&self) -> bool {
        self.parked.is_some()
    }

    pub(crate) fn typed(&self) -> bool {
        self.stage != Stage::Shell
    }

    pub(crate) fn submits(&self) -> bool {
        matches!(self.stage, Stage::Submit | Stage::Confirm)
    }

    fn quiet(&self, now: Instant) -> Duration {
        now.duration_since(self.output.unwrap_or(self.since))
    }

    fn next(&mut self, stage: Stage, now: Instant) {
        self.stage = stage;
        self.since = now;
        self.output = None;
        self.undrawn = false;
        self.unpasted = None;
    }

    pub(crate) fn step(&mut self, now: Instant, seen: &mut Seen) -> Step {
        match self.stage {
            Stage::Shell => self.step_shell(now, seen),
            Stage::Agent if seen.shell_in_foreground => {
                if now.duration_since(self.since) >= AGENT_GONE && self.quiet(now) >= AGENT_GONE {
                    Step::Abandon
                } else {
                    Step::Wait
                }
            }
            Stage::Agent if self.parked.is_some() => Step::Wait,
            Stage::Agent => self.step_agent(now, seen),
            Stage::Submit => self.step_submit(now, seen),
            Stage::Confirm => self.step_confirm(now, seen),
        }
    }

    fn step_submit(&mut self, now: Instant, seen: &Seen) -> Step {
        if self.quiet(now) < seen.pace.submit && now.duration_since(self.since) < SUBMIT_LATEST {
            return Step::Wait;
        }
        if self.confirm.is_none() || seen.reaction.status.is_none() || !self.confirms(seen) {
            return Step::Done(b"\r".to_vec());
        }
        self.entered = Some(Entered { first: now, last: now, enters: 1 });
        self.next(Stage::Confirm, now);
        Step::Enter(1)
    }

    fn step_confirm(&mut self, now: Instant, seen: &Seen) -> Step {
        let (Some(every), Some(entered)) = (self.confirm, self.entered) else { return Step::Done(Vec::new()) };
        let reaction = &seen.reaction;
        if let Some(how) = taken(reaction, self.pasted, entered.first) {
            return Step::Taken { enters: entered.enters, seen: how };
        }
        let spent = now.duration_since(entered.first) >= every * u32::from(MAX_ENTERS);
        if seen.shell_in_foreground || spent {
            return Step::NotTaken(entered.enters);
        }
        let due = now.duration_since(entered.last) >= every && entered.enters < MAX_ENTERS;
        let safe = matches!(reaction.status, Some(Status::Idle | Status::Done | Status::Pending)) && !reaction.dialog;
        if !(due && safe) {
            return Step::Wait;
        }
        let enters = entered.enters + 1;
        self.entered = Some(Entered { last: now, enters, ..entered });
        Step::Enter(enters)
    }

    fn step_shell(&mut self, now: Instant, seen: &mut Seen) -> Step {
        let ready = self.output.is_some_and(|at| now.duration_since(at) >= seen.pace.shell)
            || now.duration_since(self.since) >= SHELL_LATEST;
        if !ready {
            return Step::Wait;
        }
        if !self.agent {
            return Step::Done(format!("{}\r", self.spec.command).into_bytes());
        }
        let line = match (seen.typed)(&self.spec.command) {
            Ok(line) => line,
            Err(refusal) => return Step::Refuse(refusal),
        };
        self.line = without_whitespace(&line);
        self.echo = without_whitespace(&(seen.screen)()) + &self.line;
        self.command_at = Some(now);
        self.next(Stage::Agent, now);
        Step::Write(format!("{line}\r").into_bytes())
    }

    fn step_agent(&mut self, now: Instant, seen: &mut Seen) -> Step {
        let latest = now.duration_since(self.since) >= AGENT_LATEST;
        let read = seen.read.is_some_and(|at| at >= self.output.unwrap_or(self.since));
        if (self.quiet(now) < seen.pace.agent || self.undrawn || !read) && !latest {
            return Step::Wait;
        }
        let screen = (seen.screen)();
        if !latest && only_echo(&screen, &self.echo, &self.line) {
            self.undrawn = true;
            return Step::Wait;
        }
        if let Some(step) = self.consent_or_trust(&screen, now, seen) {
            return step;
        }
        if self.awaits_paste(seen, &screen, latest) {
            self.unpasted.get_or_insert(now);
            return Step::Wait;
        }
        self.send_prompt(now, seen, &screen)
    }

    fn confirms(&self, seen: &Seen) -> bool {
        let Some(agent) = seen.agent.filter(|agent| agent.confirms_prompt()) else { return false };
        seen.session != SessionState::Unwatched && names_program(&self.spec.command, agent)
    }

    fn awaits_paste(&self, seen: &Seen, screen: &str, latest: bool) -> bool {
        let Some(agent) = seen.agent.filter(|agent| agent.bracketed_when_ready()) else { return false };
        !latest
            && self.spec.prompt.is_some()
            && names_program(&self.spec.command, agent)
            && seen.session != SessionState::Unwatched
            && (seen.session == SessionState::Pending
                || !seen.bracketed_paste
                || agent.input_box(|| screen.to_string()) == Some(false))
    }

    pub(crate) fn take_pasted(&mut self) -> Option<Pasted> {
        self.report.take()
    }

    fn consent_or_trust(&mut self, screen: &str, now: Instant, seen: &mut Seen) -> Option<Step> {
        if claude::screen::bypass_consent(screen) {
            self.next(Stage::Agent, now);
            self.parked = Some(Parked::Consent);
            return Some(Step::Wait);
        }
        if !asks_to_trust(screen, seen) {
            return None;
        }
        if seen.trust == Trust::LeftToYou && !self.spec.trusted {
            self.next(Stage::Agent, now);
            self.parked = Some(Parked::Trust);
            return Some(Step::Wait);
        }
        if self.trusts < MAX_TRUSTS && self.trusted_screen.as_deref() != Some(screen) {
            self.trusts += 1;
            let keys = answer_keys(screen, seen.application_cursor);
            self.trusted_screen = Some(screen.to_string());
            self.next(Stage::Agent, now);
            return Some(Step::Write(keys));
        }
        None
    }

    fn send_prompt(&mut self, now: Instant, seen: &Seen, screen: &str) -> Step {
        let Some(prompt) = &self.spec.prompt else { return Step::Done(Vec::new()) };
        let text = if self.spec.submit && seen.bracketed_paste { prompt.clone() } else { one_line(prompt) };
        let bytes = if seen.bracketed_paste { bracketed(&text) } else { text };
        self.pasted = Some(seen.reaction.clock);
        self.report = Some(Pasted {
            bracketed: seen.bracketed_paste,
            box_seen: seen.agent.and_then(|agent| agent.input_box(|| screen.to_string())),
            after: self.command_at.map_or(Duration::ZERO, |at| now.duration_since(at)),
            waited: self.unpasted.map_or(Duration::ZERO, |at| now.duration_since(at)),
        });
        if self.spec.submit {
            self.next(Stage::Submit, now);
            Step::Write(bytes.into_bytes())
        } else {
            Step::Done(bytes.into_bytes())
        }
    }
}

fn taken(reaction: &Reaction, pasted: Option<SystemTime>, first: Instant) -> Option<&'static str> {
    if reaction.prompted.is_some_and(|at| pasted.is_none_or(|pasted| at >= pasted)) {
        return Some("prompt");
    }
    if reaction.worked.is_some_and(|at| at >= first) {
        return Some(Status::Working.name());
    }
    reaction.status.filter(|status| !matches!(status, Status::Idle | Status::Done | Status::Pending)).map(Status::name)
}

fn asks_to_trust(screen: &str, seen: &Seen) -> bool {
    let past_questions = seen.agent.is_some_and(|agent| agent.input_box(|| screen.to_string()) == Some(true));
    claude::screen::adds_directory(screen) || (!past_questions && (seen.trust_prompt)(screen))
}

fn only_echo(screen: &str, echo: &str, line: &str) -> bool {
    let mut rows: Vec<String> = screen.lines().map(without_whitespace).filter(|row| !row.is_empty()).collect();
    let complaint = rows.iter().rposition(|row| row.contains(SETPGID));
    if let Some(at) = complaint.filter(|&at| rows[at..].concat().ends_with(NOT_PERMITTED)) {
        rows.truncate(at);
    }
    let shown = rows.concat();
    echo.starts_with(&shown) || echo.ends_with(&shown) || late_prompt(&rows, echo, line)
}

fn late_prompt(rows: &[String], echo: &str, line: &str) -> bool {
    let Some(last) = (0..rows.len()).rev().find(|&row| rows[row..].concat().ends_with(line)) else { return false };
    let before = echo.strip_suffix(line).unwrap_or(echo);
    (last.saturating_sub(PROMPT_ROWS - 1)..=last)
        .map(|row| rows[..row].concat())
        .any(|above| before.ends_with(&above) || echo.ends_with(&above))
}

fn option_text(line: &str) -> &str {
    line.trim_start_matches(|c: char| c.is_whitespace() || "│┃║|".contains(c))
}

pub(crate) fn answer_keys(screen: &str, application_cursor: bool) -> Vec<u8> {
    let lines: Vec<&str> = screen.lines().map(option_text).collect();
    let Some(marked) = lines.iter().rposition(|l| MARKERS.iter().any(|m| l.starts_with(m))) else {
        return b"\r".to_vec();
    };
    let near = marked.saturating_sub(MENU_REACH)..(marked + MENU_REACH + 1).min(lines.len());
    let yes = near
        .filter(|&i| lines[i].to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|word| word == "yes"))
        .min_by_key(|&i| i.abs_diff(marked));
    match yes {
        Some(target) if target != marked => {
            let key = match (target > marked, application_cursor) {
                (true, false) => "\x1b[B",
                (true, true) => "\x1bOB",
                (false, false) => "\x1b[A",
                (false, true) => "\x1bOA",
            };
            key.repeat(target.abs_diff(marked)).into_bytes()
        }
        _ => b"\r".to_vec(),
    }
}

#[cfg(test)]
mod tests;
