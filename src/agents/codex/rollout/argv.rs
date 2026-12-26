use super::super::{options, thread_id};
use crate::agents::is_program;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Launch<'a> {
    Unnamed,
    Exact(&'a str),
    Other,
}

pub(super) fn native(args: &[String]) -> Option<&[String]> {
    let (binary, rest) = args.split_first()?;
    is_program(binary, "codex").then_some(rest)
}

pub(super) fn launch(mut args: &[String]) -> Launch<'_> {
    let Some(rest) = skip_flags(&mut args) else { return Launch::Other };
    match rest {
        [command, rest @ ..] if command == "resume" => resume(rest),
        [command, ..] if command == "fork" => Launch::Unnamed,
        [command, ..] if command == "agents" || subcommand(command) => Launch::Other,
        _ if optional_prompt(rest) => Launch::Unnamed,
        _ => Launch::Other,
    }
}

pub(super) fn chats(mut args: &[String]) -> bool {
    !helper(args) && !skip_flags(&mut args).is_some_and(|rest| rest.first().is_some_and(|word| subcommand(word)))
}

fn helper(args: &[String]) -> bool {
    args.first().is_some_and(|mode| {
        mode.starts_with("--codex-run-as-")
            || ["--run-as-windows-sandbox", "--__codex-windows-mxc"].contains(&mode.as_str())
    })
}

pub(super) fn may_leave_its_folder(args: &[String]) -> bool {
    launch(args) == Launch::Other || options(args).iter().any(|arg| matches!(flag(arg).0, "-C" | "--cd" | "--all"))
}

fn subcommand(word: &str) -> bool {
    matches!(
        word,
        "tcp-tunnel"
            | "exec"
            | "e"
            | "review"
            | "login"
            | "git-credential"
            | "logout"
            | "mcp"
            | "mcp-server"
            | "plugin"
            | "app-server"
            | "remote-control"
            | "app"
            | "completion"
            | "update"
            | "doctor"
            | "sandbox"
            | "debug"
            | "execpolicy"
            | "queue"
            | "archive"
            | "delete"
            | "migrate-rollouts"
            | "migrate-nfs-db"
            | "unarchive"
            | "responses-api-proxy"
            | "exec-server"
            | "features"
            | "help"
    )
}

pub(super) fn app_server(mut args: &[String]) -> bool {
    skip_flags(&mut args).is_some_and(|rest| rest.first().is_some_and(|word| word == "app-server"))
}

pub(super) fn daemon_compatible(args: &[String]) -> bool {
    !options(args).iter().any(|arg| {
        matches!(
            flag(arg).0,
            "-p" | "--profile"
                | "--strict-config"
                | "-C"
                | "--cd"
                | "-c"
                | "--config"
                | "--oss"
                | "--local-provider"
                | "--no-daemon"
        )
    })
}

fn resume(mut args: &[String]) -> Launch<'_> {
    if options(args).iter().any(|arg| arg == "--last") {
        return Launch::Unnamed;
    }
    match skip_flags(&mut args) {
        Some([]) => Launch::Unnamed,
        Some([separator, id] | [separator, id, _]) if separator == "--" && thread_id(id) => Launch::Exact(id),
        Some([id, rest @ ..]) if id != "--" && optional_prompt(rest) => {
            if thread_id(id) {
                Launch::Exact(id)
            } else {
                Launch::Unnamed
            }
        }
        _ => Launch::Other,
    }
}

fn optional_prompt(mut args: &[String]) -> bool {
    match skip_flags(&mut args) {
        Some([]) => true,
        Some([separator, literal @ ..]) if separator == "--" => literal.len() <= 1,
        Some([_, tail @ ..]) => {
            let mut tail = tail;
            matches!(skip_flags(&mut tail), Some([])) || matches!(tail, [separator] if separator == "--")
        }
        None => false,
    }
}

fn flag(arg: &str) -> (&str, Option<&str>) {
    arg.split_once('=').map_or((arg, None), |(name, value)| (name, Some(value)))
}

fn images<'a>(value: Option<&str>, rest: &'a [String]) -> Option<&'a [String]> {
    let words = rest.iter().take_while(|word| !word.starts_with('-')).count();
    match value {
        Some(value) => (!value.is_empty()).then_some(rest),
        None => rest.get(words..).filter(|_| words > 0),
    }
}

fn skip_flags<'a>(args: &mut &'a [String]) -> Option<&'a [String]> {
    while let [flag, rest @ ..] = *args {
        let (name, value) = self::flag(flag);
        *args = match name {
            "-i" | "--image" => images(value, rest)?,
            "-m" | "--model" | "-c" | "--config" | "-s" | "--sandbox" | "-a" | "--ask-for-approval" | "-C" | "--cd"
            | "--add-dir" | "-p" | "--profile" | "--enable" | "--disable" | "--local-provider" => match (value, rest) {
                (Some(value), _) if !value.is_empty() => rest,
                (None, [value, rest @ ..]) if !value.starts_with('-') => rest,
                _ => return None,
            },
            "--no-daemon"
            | "--search"
            | "--no-alt-screen"
            | "--strict-config"
            | "--oss"
            | "--all"
            | "--include-non-interactive"
            | "--dangerously-bypass-approvals-and-sandbox"
            | "--yolo"
            | "--approve-for-me"
            | "--not-so-yolo"
            | "--full-auto"
                if value.is_none() =>
            {
                rest
            }
            "--" if value.is_none() => return Some(args),
            _ if name.starts_with('-') => return None,
            _ => return Some(args),
        };
    }
    Some(args)
}

#[cfg(test)]
mod tests;
