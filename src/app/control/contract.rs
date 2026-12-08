use serde_json::Value;

use crate::control::contract::{self, CONTRACT, Code, Descriptor, Refusal};
use crate::control::{self, Command, Request};
use crate::version;

const DEVELOPMENT: &str = "this is a development build, which never looks for updates";

pub(super) const NOT_LOOKING: &[(&str, &str)] = &[("update-check", DEVELOPMENT), ("update-install", DEVELOPMENT)];

const OPT_IN: [&str; 2] = ["contract", "boot"];

const NULLABLE: [&str; 5] = ["contract", "boot", "view", "bot", "bot_run"];

const ON_A_MACHINE: [&str; 6] = ["start", "start-with", "new-workspace", "flow-run", "stats", "usage"];

pub(super) struct Parsed {
    pub(super) structured: bool,
    pub(super) request: Result<Request, Refusal>,
}

fn opted_in(value: &Value) -> bool {
    OPT_IN.iter().any(|key| value.get(key).is_some_and(|v| !v.is_null()))
}

pub(super) fn parse(text: &str, unavailable: &[(&str, &str)]) -> Parsed {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(e) => {
            let refusal = Refusal::new(Code::Malformed, format!("the request is not JSON: {e}"));
            return Parsed { structured: false, request: Err(refusal) };
        }
    };
    let structured = opted_in(&value);
    Parsed { structured, request: read(value, structured, unavailable) }
}

fn without_null_opt_in(value: &Value) -> Value {
    let command = control::command_name(value).unwrap_or_default();
    let mut value = value.clone();
    if let Value::Object(map) = &mut value {
        map.retain(|key, inner| !(inner.is_null() && NULLABLE.contains(&key.as_str())));
        if let Some(Value::Object(args)) = map.get_mut("args") {
            args.retain(|key, inner| !left_out(command, key, inner));
        }
    }
    value
}

fn left_out(command: &str, key: &str, value: &Value) -> bool {
    if value == &Value::Bool(false) {
        return unset_flag(command, key);
    }
    match key {
        "machine" => value.is_null() && ON_A_MACHINE.contains(&command),
        "files" => command == "clone" && value.as_array().is_some_and(Vec::is_empty),
        "into" => value.is_null() && command == "open",
        "fresh" => value.is_null() && matches!(command, "start" | "start-with" | "new-workspace" | "flow-run"),
        "bot" => value.is_null() && matches!(command, "view" | "view-set"),
        "after_paste" => command == "send" && value.as_array().is_some_and(Vec::is_empty),
        "undo" => value.is_null() && command == "paste-file",
        "query" | "after" => value.is_null() && command == "issue-list",
        "tabs" | "stops" => value.is_null() && command == "close-agent",
        "item" | "section" => value.is_null() && matches!(command, "collapse" | "expand"),
        "machine_boot" => {
            value.is_null()
                && matches!(command, "start" | "start-with" | "new-workspace" | "flow-run" | "focus-machine")
        }
        "direction" => {
            value.is_null() && matches!(command, "tunnel-open" | "tunnel-close" | "tunnel-forget" | "tunnel-hold")
        }
        _ => false,
    }
}

fn unset_flag(command: &str, key: &str) -> bool {
    match key {
        "placed" => matches!(command, "start" | "start-with"),
        "folded" => matches!(command, "start" | "start-with" | "flow-run"),
        "cached" => command == "stats",
        "no_claim" => matches!(command, "view" | "view-set"),
        "seen" => command == "mark",
        "all_projects" => command == "issue-list",
        "keep" => command == "close-agent",
        "new_certificate" => command == "config-pair",
        "close_when_merged" | "ignore_memory" | "when_free" => command == "flow-run",
        "free_builds" => matches!(command, "flow-run" | "flow-close-when-merged"),
        "now" => command == "flow-account",
        _ => false,
    }
}

pub(super) fn read(value: Value, structured: bool, unavailable: &[(&str, &str)]) -> Result<Request, Refusal> {
    let name = control::command_name(&value).unwrap_or_default().to_string();
    if !Command::NAMES.contains(&name.as_str()) {
        return Err(Refusal::new(Code::Unsupported, control::unknown_command(&name)));
    }
    if let Some((_, why)) = unavailable.iter().find(|(off, _)| *off == name) {
        return Err(Refusal::new(Code::Unavailable, format!("`{name}` is not available on this server: {why}")));
    }
    if let Some(asked) = value.get("contract").and_then(Value::as_u64).filter(|asked| *asked > u64::from(CONTRACT)) {
        return Err(Refusal::new(
            Code::Unsupported,
            format!("this server speaks contract {CONTRACT}, not {asked}; update cornercase and restart the server"),
        ));
    }
    let raw = structured.then(|| without_null_opt_in(&value));
    let request: Request = serde_json::from_value(value).map_err(|e| {
        let server = version::CURRENT;
        Refusal::new(
            Code::Malformed,
            format!("the running cornercase server ({server}) cannot read this `{name}` request: {e}"),
        )
    })?;
    match raw.and_then(|raw| contract::unknown_fields(&raw, &request)) {
        Some(path) => {
            Err(Refusal::new(Code::UnknownField, format!("this `{name}` request has an unknown field `{path}`")))
        }
        None => Ok(request),
    }
}

pub(super) fn descriptor(unavailable: &[(&str, &str)]) -> Descriptor {
    contract::describe(control::server_token(), unavailable)
}
