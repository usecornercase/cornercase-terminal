use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::UNIX_EPOCH;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

use crate::agents::codex::thread_id;
use crate::agents::context::CodexResume;

const MAX_REPORT: usize = 2048;

pub(in crate::term) struct Credential(String);

impl Credential {
    pub(in crate::term) fn new() -> Option<Self> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let mut bytes = [0; 16];
        crate::os::random::fill(&mut bytes).ok()?;
        Some(Self(crate::text::hex(&bytes)))
    }

    pub(in crate::term) fn token(&self) -> &str {
        &self.0
    }

    fn accepts(&self, body: &str, digest: &str) -> bool {
        let hash = Sha256::new().chain_update(body).chain_update(":").chain_update(self.token()).finalize();
        let hex = crate::text::hex(&hash);
        digest.len() == hex.len() && digest.bytes().zip(hex.bytes()).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
    }
}

#[derive(Default)]
pub(in crate::term) struct Reports {
    token: Option<Credential>,
    foreground: Option<i32>,
    received: u64,
    registered: CodexResume,
    revision: Arc<()>,
}

impl Reports {
    pub(in crate::term) fn credential(&mut self, token: Credential) {
        *self = Self { token: Some(token), ..Self::default() };
    }

    pub(in crate::term) fn process(&mut self, foreground: Option<i32>) {
        if self.foreground != foreground {
            self.foreground = foreground;
            self.received = 0;
            self.reset();
        }
    }

    pub(super) fn reset(&mut self) {
        self.replace(CodexResume::Unknown);
    }

    fn replace(&mut self, resume: CodexResume) {
        if self.registered != resume {
            self.revision = Arc::default();
            self.registered = resume;
        }
    }

    pub(in crate::term) fn revision(&self) -> Weak<()> {
        Arc::downgrade(&self.revision)
    }

    pub(super) fn registered(&self) -> &CodexResume {
        &self.registered
    }

    pub(super) fn accept(&mut self, body: &str, length: usize) {
        if let (Ok(now), Some(token), Some(pid)) = (UNIX_EPOCH.elapsed(), &self.token, self.foreground)
            && length <= MAX_REPORT
            && let Some((at, registration)) = parse(body, token, pid, now.as_secs())
            && at >= self.received
        {
            self.received = at;
            self.replace(registration);
        }
    }
}

fn parse(text: &str, credential: &Credential, pid: i32, now: u64) -> Option<(u64, CodexResume)> {
    let (body, digest) = text.rsplit_once(":mac=")?;
    let (claimed, rest) = body.strip_prefix("pid=")?.split_once(":time=")?;
    let (at, data) = rest.split_once(':')?;
    let seconds = unsigned(at)?;
    let valid = pid > 0 && unsigned(claimed)? == u64::try_from(pid).ok()? && seconds > 0 && now.abs_diff(seconds) <= 60;
    if !valid || !credential.accepts(body, digest) {
        return None;
    }
    let registration = if data == "clear=1" { CodexResume::Cleared } else { argv(data)? };
    Some((seconds, registration))
}

fn unsigned(value: &str) -> Option<u64> {
    value.bytes().all(|byte| byte.is_ascii_digit()).then(|| value.parse().ok()).flatten()
}

fn argv(data: &str) -> Option<CodexResume> {
    let encoded = data.strip_prefix("argv=")?;
    let fields = if let Some((args, cwd)) = encoded.split_once(":cwd=") {
        absolute(&decode(cwd)?)?;
        args
    } else {
        encoded
    };
    let args: Vec<String> = fields.split(',').map(decode).collect::<Option<_>>()?;
    let [exe, command, id, rest @ ..] = args.as_slice() else { return None };
    let allowed = rest.is_empty() || matches!(rest, [flag] if flag == "--no-daemon");
    (allowed && command == "resume" && thread_id(id) && codex_executable(exe))
        .then(|| CodexResume::Registered(id.clone()))
}

fn codex_executable(text: &str) -> bool {
    matches!(
        absolute(text).and_then(Path::file_name).and_then(std::ffi::OsStr::to_str),
        Some("codex" | "codex-aarch64-apple-darwin" | "codex-x86_64-apple-darwin")
    )
}
fn absolute(text: &str) -> Option<&Path> {
    let path = Path::new(text);
    path.is_absolute().then_some(path)
}

fn decode(text: &str) -> Option<String> {
    let value = String::from_utf8(STANDARD.decode(text).ok()?).ok()?;
    (!value.chars().any(char::is_control)).then_some(value)
}

#[cfg(test)]
pub(super) mod tests;
