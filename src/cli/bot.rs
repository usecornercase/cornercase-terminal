use std::io::Read as _;

use serde_json::Value;

use super::args::bot::{BotAction, BotNameArgs, EditArgs, HistoryArgs, NewArgs, SayArgs};
use super::{line, note, partial_unless, print_json, print_out};
use crate::bots::MESSAGE_MAX;
use crate::bots::chat::{Kind, Line};
use crate::client::{
    answer, ask, use_bot_about, use_bot_about_read, use_bot_chat_apps, use_bot_follow, use_bot_look, use_bot_memory,
    use_bot_setup, use_bots,
};
use crate::control::Command;
use crate::control::bots::{AgentInfo, BotHistory, BotInfo, BotRequest, BotSay, BotTarget, EditBot, NewBot};
use crate::error::{Error, Result};
use crate::queue::clock;

pub(super) use text::event_text;

mod secret;
mod text;

fn target(bot: String) -> BotTarget {
    BotTarget { bot }
}

fn send(request: BotRequest) -> Result<Value> {
    ask("bot", Command::Bot(request))
}

pub(super) fn run(action: BotAction) -> Result<bool> {
    use_bots()?;
    match action {
        BotAction::Agents(print) => agents(print.json),
        BotAction::New(args) => made(&args),
        BotAction::List(print) => list(print.json),
        BotAction::Edit(args) => edited(&args),
        BotAction::About(args) => about(&args),
        BotAction::Memory(args) => memory(&args),
        BotAction::Remove(args) => removed(args),
        BotAction::Setup(args) => set_up(&args),
        BotAction::Say(args) => said(&args),
        BotAction::History(args) => history(&args),
        BotAction::Reset(args) => quiet(BotRequest::Reset(target(args.bot))),
        BotAction::Stop(args) => stopped(args.bot),
        BotAction::Seen(args) => quiet(BotRequest::Seen(target(args.bot))),
        BotAction::Secret(args) => secret::run(args.action),
    }
}

fn removed(args: BotNameArgs) -> Result<bool> {
    let value = send(BotRequest::Remove(target(args.bot)))?;
    if args.print.json {
        print_json(&value)?;
        return Ok(true);
    }
    let count = value["entries"].as_array().map_or(0, Vec::len);
    if let (true, Some(undo)) = (count > 0, value["undo"].as_u64()) {
        let (what, back) = if count == 1 {
            ("its queue entry".to_string(), "it")
        } else {
            (format!("its {count} queue entries"), "them")
        };
        print_out(&format!("removed {what}; cornercase queue restore {undo} puts {back} back\n"))?;
    }
    Ok(true)
}

fn about(args: &BotNameArgs) -> Result<bool> {
    use_bot_about_read()?;
    let value = send(BotRequest::About(target(args.bot.clone())))?;
    if args.print.json {
        print_json(&value)?;
    } else {
        print_out(&text::about(value["about"].as_str().unwrap_or_default()))?;
    }
    Ok(true)
}

fn memory(args: &BotNameArgs) -> Result<bool> {
    use_bot_memory()?;
    let value = send(BotRequest::Memory(target(args.bot.clone())))?;
    if args.print.json {
        print_json(&value)?;
    } else {
        print_out(&text::about(value["memory"].as_str().unwrap_or_default()))?;
    }
    Ok(true)
}

fn set_up(args: &BotNameArgs) -> Result<bool> {
    use_bot_setup()?;
    let value = send(BotRequest::Setup(target(args.bot.clone())))?;
    if args.print.json {
        print_json(&value)?;
    } else {
        print_out(&format!("{}\n", value["line"]["id"]))?;
    }
    Ok(true)
}

fn quiet(request: BotRequest) -> Result<bool> {
    send(request)?;
    Ok(true)
}

fn agents(json: bool) -> Result<bool> {
    let value = send(BotRequest::Agents)?;
    if json {
        print_json(&value)?;
        return Ok(true);
    }
    let found: Vec<AgentInfo> = answer(value["agents"].clone())?;
    print_out(&text::agents(&found))?;
    Ok(true)
}

fn follow_value(given: Option<&str>) -> Option<bool> {
    given.map(|given| given == "on")
}

fn follow_of(given: Option<&str>) -> Result<Option<bool>> {
    if given.is_some() {
        use_bot_follow()?;
    }
    Ok(follow_value(given))
}

fn chat_apps_of(given: Option<&String>) -> Result<Option<String>> {
    if given.is_some() {
        use_bot_chat_apps()?;
    }
    Ok(given.cloned())
}

fn look_of(given: Option<&String>) -> Result<Option<String>> {
    if given.is_some() {
        use_bot_look()?;
    }
    Ok(given.cloned())
}

fn made(args: &NewArgs) -> Result<bool> {
    let follow = follow_of(args.follow.as_deref())?;
    let chat_apps = chat_apps_of(args.chat_apps.as_ref())?;
    let new = NewBot {
        name: args.name.clone(),
        agent: args.agent.clone(),
        model: args.model.clone(),
        effort: args.effort.clone(),
        account: args.account.clone(),
        access: args.access.clone(),
        follow,
        chat_apps,
        look: look_of(args.look.as_ref())?,
        about: args.about.clone().unwrap_or_default(),
    };
    let value = send(BotRequest::New(new))?;
    if args.print.json {
        print_json(&value)?;
    } else {
        print_out(&format!("{}\n", value["id"].as_str().unwrap_or_default()))?;
    }
    Ok(true)
}

fn edited(args: &EditArgs) -> Result<bool> {
    let follow = follow_of(args.follow.as_deref())?;
    let chat_apps = chat_apps_of(args.chat_apps.as_ref())?;
    let edit = EditBot {
        bot: args.bot.clone(),
        name: args.name.clone(),
        agent: args.agent.clone(),
        model: args.model.clone(),
        effort: args.effort.clone(),
        account: args.account.clone(),
        access: args.access.clone(),
        follow,
        chat_apps,
        look: look_of(args.look.as_ref())?,
        about: args.about.clone(),
        memory: args.memory.clone(),
    };
    if edit.about.is_some() {
        use_bot_about()?;
    }
    if edit.memory.is_some() {
        use_bot_memory()?;
    }
    let value = send(BotRequest::Edit(edit))?;
    if args.print.json {
        print_json(&value)?;
    }
    Ok(true)
}

fn list(json: bool) -> Result<bool> {
    let value = send(BotRequest::List)?;
    if json {
        print_json(&value)?;
        return Ok(true);
    }
    let bots: Vec<BotInfo> = answer(value["bots"].clone())?;
    print_out(&text::list(&bots, crate::time::now(), &clock::local_zone()))?;
    Ok(true)
}

fn stopped(bot: String) -> Result<bool> {
    let value = send(BotRequest::Stop(target(bot)))?;
    if value["stopped"] == false {
        print_out(&format!("{} was not answering\n", value["bot"].as_str().unwrap_or_default()))?;
    }
    Ok(true)
}

fn message(args: &SayArgs) -> Result<String> {
    let from = match (&args.file, &args.text) {
        (Some(file), _) => file.as_str(),
        (None, Some(text)) => text.as_str(),
        (None, None) => {
            return Err(Error::WrongUsage(String::from("what should the bot be told? give TEXT or --file FILE")));
        }
    };
    if from != "-" && args.file.is_none() {
        return Ok(from.to_string());
    }
    let mut text = String::new();
    if from == "-" {
        line::input().take(4 * MESSAGE_MAX as u64 + 1).read_to_string(&mut text)?;
    } else {
        std::fs::File::open(from)
            .and_then(|file| file.take(4 * MESSAGE_MAX as u64 + 1).read_to_string(&mut text))
            .map_err(|error| Error::WrongUsage(format!("cannot read {from}: {error}")))?;
    }
    Ok(text)
}

fn said(args: &SayArgs) -> Result<bool> {
    let say = BotSay { bot: args.bot.clone(), text: message(args)?, wait: args.wait };
    let value = send(BotRequest::Say(say))?;
    if args.print.json {
        print_json(&value)?;
    } else if !args.wait {
        print_out(&format!("{}\n", value["line"]["id"]))?;
    }
    let line: Line = answer(value["line"].clone())?;
    if !args.wait {
        return Ok(true);
    }
    if !args.print.json && line.kind == Kind::Bot {
        print_out(&format!("{}\n", line.text))?;
    } else if !args.print.json {
        note(&format!("{}\n", line.text));
    }
    partial_unless(line.kind == Kind::Bot)
}

fn history(args: &HistoryArgs) -> Result<bool> {
    let request = BotHistory { bot: args.bot.clone(), last: args.last, after: args.after };
    let value = send(BotRequest::History(request))?;
    if args.print.json {
        print_json(&value)?;
        return Ok(true);
    }
    let lines: Vec<Line> = answer(value["lines"].clone())?;
    let name = value["name"].as_str().unwrap_or(&args.bot);
    print_out(&text::chat(name, &lines, crate::time::now(), &clock::local_zone()))?;
    Ok(true)
}

#[cfg(test)]
mod tests;
