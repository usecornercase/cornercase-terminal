use std::io::BufRead as _;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

mod follow;

use super::args::terminal::{
    InputArgs, LinkArgs, PasteFileArgs, RatioArgs, RedrawArgs, ResizeArgs, ScrollArgs, SelectionArgs, Side,
};
use super::{line, note, print_json, print_out, read_capped};
use crate::client::{self, answer, ask};
use crate::control::terminal::{End, InputEvent, Linked, Pasted, Scrolled, Selection, Sent, Stays, Unpasted, Why};
use crate::control::{self, Done};
use crate::error::{Error, Result};
use crate::files::pasted::MAX_BYTES;

fn events(args: &[String]) -> Result<Vec<InputEvent>> {
    let mut events = Vec::new();
    for text in args {
        if text == "-" {
            events.extend(events_from_stdin()?);
        } else {
            events.push(event(text)?);
        }
    }
    Ok(events)
}

fn events_from_stdin() -> Result<Vec<InputEvent>> {
    let mut events = Vec::new();
    for line in line::input().lines() {
        let line = line?;
        if !line.trim().is_empty() {
            events.push(event(&line)?);
        }
    }
    Ok(events)
}

fn event(text: &str) -> Result<InputEvent> {
    serde_json::from_str(text).map_err(|e| Error::WrongUsage(not_an_event(e, text)))
}

fn not_an_event(error: impl std::fmt::Display, text: &str) -> String {
    format!("not an input event: {error}: {text}")
}

fn skipped(why: Why) -> &'static str {
    match why {
        Why::Mouse => "the program does not read the mouse that way",
        Why::Release => "the program does not take key releases",
        Why::Key => "cornercase has no encoding for this key",
    }
}

pub(super) fn input(args: &InputArgs) -> Result<()> {
    if args.follow {
        return follow::run(args);
    }
    if args.popup {
        client::use_popup_terminal()?;
    }
    let request = control::Input { pane: args.pane, popup: args.popup, size: None, events: events(&args.events)? };
    let value = ask("input", control::Command::Input(request))?;
    if args.print.json {
        return print_json(&value);
    }
    for skip in answer::<Sent>(value)?.skipped {
        note(&format!("warning: event {} was not sent: {}\n", skip.event + 1, skipped(skip.why)));
    }
    Ok(())
}

pub(super) fn scroll(args: &ScrollArgs) -> Result<()> {
    let lines = args.up.map(|rows| -rows).or(args.down);
    let to = if args.top {
        Some(End::Top)
    } else if args.bottom {
        Some(End::Bottom)
    } else {
        None
    };
    let value = ask("scroll", control::Command::Scroll(control::Scroll { pane: Some(args.pane), lines, to }))?;
    if args.print.json {
        return print_json(&value);
    }
    answer::<Scrolled>(value).map(drop)
}

pub(super) fn selection(args: &SelectionArgs) -> Result<()> {
    let request = Selection {
        pane: Some(args.pane),
        size: None,
        from: args.from,
        to: args.to,
        rectangle: args.rectangle,
        clear: args.clear,
        copy: args.copy,
    };
    let value = ask("selection", control::Command::Selection(request))?;
    if args.print.json {
        return print_json(&value);
    }
    match answer::<Done>(value)?.text {
        Some(text) => print_out(&format!("{text}\n")),
        None => Ok(()),
    }
}

pub(super) fn resize(args: &ResizeArgs) -> Result<()> {
    let probe = control::Surface { cols: args.cols, rows: args.rows, ..control::Surface::default() };
    probe.area().map_err(Error::Control)?;
    let request = control::Resize { surface: Some(args.surface), cols: args.cols, rows: args.rows };
    let value = ask("resize", control::Command::Resize(request))?;
    if args.print.json { print_json(&value) } else { Ok(()) }
}

pub(super) fn redraw(args: &RedrawArgs) -> Result<()> {
    let request = control::Redraw { surface: Some(args.surface) };
    let value = ask("redraw", control::Command::Redraw(request))?;
    if args.print.json { print_json(&value) } else { Ok(()) }
}

pub(super) fn ratio(args: &RatioArgs) -> Result<()> {
    let path = args.path.iter().map(|side| *side == Side::Second).collect();
    let request = control::Ratio { tab: Some(args.tab), path, ratio: args.ratio };
    let value = ask("ratio", control::Command::Ratio(request))?;
    if args.print.json { print_json(&value) } else { Ok(()) }
}

pub(super) fn link(args: &LinkArgs) -> Result<()> {
    let request = control::Link { pane: Some(args.pane), size: None, cell: Some(args.cell) };
    let value = ask("link", control::Command::Link(request))?;
    if args.print.json {
        return print_json(&value);
    }
    match answer::<Linked>(value)?.link {
        Some(link) => print_out(&format!("{}\n", link.location())),
        None => Ok(()),
    }
}

fn default_name(file: &Path) -> String {
    file.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|_| file != Path::new("-"))
        .unwrap_or_default()
}

fn pasted_bytes(file: &Path) -> Result<Vec<u8>> {
    let limit = usize::try_from(MAX_BYTES).unwrap_or(usize::MAX);
    let bytes = read_capped(file, limit)?;
    let shown = if file == Path::new("-") { "standard input".to_string() } else { format!("`{}`", file.display()) };
    if bytes.len() > limit {
        return Err(Error::Control(format!(
            "{shown} is over {} MiB: `paste-file` takes files up to {} MiB",
            MAX_BYTES >> 20,
            MAX_BYTES >> 20
        )));
    }
    if bytes.is_empty() {
        return Err(Error::Control(format!("{shown} is empty: there is nothing to paste")));
    }
    Ok(bytes)
}

pub(super) fn paste_file(args: &PasteFileArgs) -> Result<()> {
    if args.undo {
        return undo_paste(args);
    }
    let file = args.file.clone().unwrap_or_else(|| "-".into());
    let bytes = pasted_bytes(&file)?;
    let name = args.name.clone().unwrap_or_else(|| default_name(&file));
    let request =
        control::PasteFile { pane: Some(args.pane), name, data: STANDARD.encode(&bytes), ..Default::default() };
    let value = ask("paste-file", control::Command::PasteFile(request))?;
    if args.print.json {
        return print_json(&value);
    }
    print_out(&format!("{}\n", answer::<Pasted>(value)?.path))
}

fn undo_paste(args: &PasteFileArgs) -> Result<()> {
    client::use_paste_undo()?;
    let path = args.file.as_deref().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let request = control::PasteFile { pane: Some(args.pane), undo: Some(path), ..Default::default() };
    let value = ask("paste-file", control::Command::PasteFile(request))?;
    if args.print.json {
        return print_json(&value);
    }
    let unpasted = answer::<Unpasted>(value)?;
    if unpasted.removed {
        return Ok(());
    }
    Err(Error::Control(format!("not removed: {}", kept(unpasted.why, args.pane))))
}

fn kept(why: Option<Stays>, pane: u64) -> String {
    match why {
        Some(Stays::Unknown) => format!(
            "no file with that path was pasted into pane {pane} since the server started, or it was already taken back"
        ),
        Some(Stays::NotDraft) => {
            format!("the pasted path is no longer pane {pane}'s draft: it was sent or cleared, or a minute passed")
        }
        Some(Stays::Typed) => format!("something was typed, sent or pressed in pane {pane} after it"),
        Some(Stays::NotLast) => "another file was pasted after it: take that one back first".to_string(),
        Some(Stays::NotAlone) => {
            "other pasted files are in the input, and cornercase cannot read this program's input \
                                  to erase only one"
                .to_string()
        }
        Some(Stays::NotShown) => "the agent's input does not end with the file, or it shows a dialog".to_string(),
        Some(Stays::Other) | None => "the server did not say why".to_string(),
    }
}

#[cfg(test)]
mod tests;
