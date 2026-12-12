use std::time::{Instant, SystemTime};

use ratatui::layout::{Position, Rect};

use super::{Handled, conflict, json, malformed, no_popup, none};
use crate::agents;
use crate::app::App;
use crate::app::AppEvent;
use crate::app::files_panel::FilesEvent;
use crate::app::pasted_files::Kept;
use crate::control::contract::{Code, Refusal};
use crate::control::surface::{self, Size};
use crate::control::terminal::{
    End, FileLink, Input, InputEvent, Key, KeyKind, Lines, Link, Linked, Moved, PasteFile, Pasted, Point, Ratio,
    Scroll, Scrolled, Selection, Sent, Skipped, Stays, Unpasted, Why,
};
use crate::control::{Done, Layout};
use crate::files::link;
use crate::files::pasted::{self, Problem, Stored};
use crate::log::{self, Job, Level};
use crate::project::Hierarchy;
use crate::term::keys;
use crate::term::mouse::{self, MouseMode};
use crate::term::{self, Erase, Term};

fn explicit(pane: Option<u64>, request: &str) -> Result<u64, Refusal> {
    pane.ok_or_else(|| malformed(format!("`{request}` needs the pane to act on: pass --pane")))
}

fn fits(term: &Term, pane: u64, size: Option<Size>) -> Result<(u16, u16), Refusal> {
    let (rows, cols) = term.emulator.size().map_err(|e| Refusal::from(format!("cannot read pane {pane}: {e}")))?;
    if let Some(size) = size.filter(|size| (size.cols, size.rows) != (cols, rows)) {
        return Err(conflict(format!(
            "the request is for a {}×{} terminal, but pane {pane} is {cols}×{rows} now; read its latest frame and try again",
            size.cols, size.rows
        )));
    }
    Ok((cols, rows))
}

fn outside(pane: u64, at: Point, (cols, rows): (u16, u16)) -> Option<Refusal> {
    (at.x >= cols || at.y >= rows)
        .then(|| conflict(format!("({}, {}) is outside pane {pane}'s {cols}×{rows} terminal", at.x, at.y)))
}

fn busy(term: &Term, pane: u64) -> Refusal {
    if term.queue_full() {
        Refusal::new(
            Code::Busy,
            format!(
                "the program in pane {pane} is not reading its input: {} MiB are waiting for it, so nothing was sent",
                term::MAX_QUEUED / (1024 * 1024)
            ),
        )
    } else {
        Refusal::from(format!("cannot write to pane {pane}: its terminal is gone"))
    }
}

fn stored_or_refused(stored: crate::error::Result<Result<Stored, Problem>>) -> Result<Stored, Refusal> {
    match stored {
        Ok(Ok(stored)) => Ok(stored),
        Ok(Err(Problem::Unfit(message))) => Err(malformed(message)),
        Ok(Err(Problem::Disk(message))) => Err(Refusal::from(message)),
        Err(e) => Err(Refusal::from(e.to_string())),
    }
}

fn unsent(kind: KeyKind) -> Why {
    if kind == KeyKind::Release { Why::Release } else { Why::Key }
}

struct Encoded {
    bytes: Vec<u8>,
    skipped: Vec<Skipped>,
    typed: bool,
}

fn encode(term: &mut Term, pane: u64, input: &Input, dims: (u16, u16)) -> Result<Encoded, Refusal> {
    let mut out = Encoded { bytes: Vec::new(), skipped: Vec::new(), typed: false };
    for (event, item) in input.events.iter().enumerate() {
        match item {
            InputEvent::Key(key) => {
                let bytes = term.emulator.encode_key(key.event().map_err(malformed)?);
                out.typed |= !bytes.is_empty();
                if bytes.is_empty() {
                    out.skipped.push(Skipped { event, why: unsent(key.kind) });
                }
                out.bytes.extend(bytes);
            }
            InputEvent::Text(text) => {
                if text.chars().any(char::is_control) {
                    return Err(malformed(
                        "text holds a control character; send Enter, Tab or Esc as keys, and use a paste for lines",
                    ));
                }
                out.typed |= !text.is_empty();
                out.bytes.extend(text.chars().flat_map(|c| term.emulator.encode_key(keys::typed(c))));
            }
            InputEvent::Paste(text) => {
                out.typed |= !text.is_empty();
                out.bytes.extend(term.pasted(text));
            }
            InputEvent::Mouse(at) => {
                if let Some(refusal) = outside(pane, Point { x: at.x, y: at.y }, dims) {
                    return Err(refusal);
                }
                let (mode, encoding) = (term.emulator.mouse_mode(), term.emulator.mouse_encoding());
                match mouse::encode(at.event(), at.x, at.y, mode, encoding) {
                    Some(bytes) => out.bytes.extend(bytes),
                    None => out.skipped.push(Skipped { event, why: Why::Mouse }),
                }
            }
        }
    }
    Ok(out)
}

fn note_typed(term: &mut Term, events: &[InputEvent]) {
    for event in events {
        match event {
            InputEvent::Key(key) => key.event().into_iter().for_each(|key| term.typed_key(key)),
            InputEvent::Text(text) => term.typed_text(text),
            InputEvent::Paste(text) => term.typed_paste(text),
            InputEvent::Mouse(_) => {}
        }
    }
}

fn type_into(term: &mut Term, pane: u64, input: &Input, sending: bool) -> Handled {
    let sent = written(term, pane, input, sending)?;
    if sent.typed {
        note_typed(term, &input.events);
    }
    Ok(Some(json(&Sent { pane, bytes: sent.bytes.len(), skipped: sent.skipped })))
}

fn written(term: &mut Term, pane: u64, input: &Input, sending: bool) -> Result<Encoded, Refusal> {
    let dims = fits(term, pane, input.size)?;
    if input.events.is_empty() {
        return Err(malformed("no events given"));
    }
    let sent = encode(term, pane, input, dims)?;
    if sent.typed && sending {
        return Err(Refusal::new(
            Code::Busy,
            format!(
                "a message sent with `cornercase send` is between its paste and its Enter in pane {pane}, and what \
                 you type would join it; nothing was sent: send again in a moment"
            ),
        ));
    }
    if !sent.bytes.is_empty() && !term.write(&sent.bytes) {
        return Err(busy(term, pane));
    }
    if sent.typed {
        term.emulator.scroll_to_bottom();
    }
    Ok(sent)
}

fn pasted_text(path: &str) -> String {
    format!("{} ", agents::quote(path))
}

fn erasing(term: &mut Term, paste: u64, typed: &str, now: Instant) -> Result<usize, Stays> {
    let files = term.pasted_files(now).ok_or(Stays::NotDraft)?.to_vec();
    if files.is_empty() {
        return Err(Stays::Typed);
    }
    if !files.contains(&paste) {
        return Err(Stays::NotDraft);
    }
    if files.last() != Some(&paste) {
        return Err(Stays::NotLast);
    }
    if term.followed(paste) {
        return Err(Stays::Typed);
    }
    match term.pasted_keys(typed, files.len()) {
        Erase::Keys(keys) => Ok(keys),
        Erase::NotShown => Err(Stays::NotShown),
        Erase::Unread if files.len() == 1 => Ok(typed.chars().count()),
        Erase::Unread => Err(Stays::NotAlone),
    }
}

fn kept(pane: u64, path: &str, why: Stays) -> serde_json::Value {
    log::info!("control", "paste kept", pane = pane, why = format!("{why:?}"));
    json(&Unpasted { pane, path: path.to_string(), removed: false, why: Some(why) })
}

impl App {
    fn pane_mut(&mut self, pane: u64) -> Result<&mut Term, Refusal> {
        self.projects.pane_by_mut(pane).ok_or_else(|| none("pane", pane))
    }

    pub(in crate::app) fn input_request(&mut self, input: &Input) -> Handled {
        if input.popup {
            return self.popup_input(input);
        }
        let pane = explicit(input.pane, "input")?;
        let typed = input.events.iter().any(|event| !matches!(event, InputEvent::Mouse(_)));
        if self.dozing(pane) {
            return Err(self.wake_typed(pane, typed));
        }
        let sending = self.sending(pane);
        let term = self.pane_mut(pane)?;
        type_into(term, pane, input, sending)
    }

    pub(in crate::app) fn paste_file_request(&mut self, client: u64, paste: PasteFile) -> Handled {
        let pane = explicit(paste.pane, "paste-file")?;
        self.pane_mut(pane)?;
        if let Some(path) = &paste.undo {
            if !paste.data.is_empty() || !paste.name.is_empty() || path.is_empty() {
                return Err(malformed("`paste-file` takes the file or `undo`, the path a paste answered, not both"));
            }
            return self.undo_paste(pane, path);
        }
        if paste.data.is_empty() {
            return Err(malformed("`paste-file` needs the file: `data` holds its bytes in base64"));
        }
        let dir = self.clients.pasted.folder().ok_or_else(|| Refusal::from("this server keeps no pasted files"))?;
        let keep = self.clients.pasted.folders();
        let key = self.clients.requests.key();
        let job =
            Job::new(Level::Info, "files", "paste stored").with("pane", pane).with("data_bytes", paste.data.len());
        self.spawn_job(
            job,
            move || Ok(pasted::store(&dir, &paste.name, &paste.data, &keep, SystemTime::now())),
            move |stored, _| {
                let stored = stored_or_refused(stored);
                Some(AppEvent::Files(FilesEvent::Stored { request: key, pane, stored }))
            },
        );
        self.pend_reading(client, key);
        Ok(None)
    }

    pub(in crate::app) fn file_stored(&mut self, key: u64, pane: u64, stored: Result<Stored, Refusal>) {
        let Some(pending) = self.clients.requests.take(key) else {
            if let Ok(stored) = stored {
                self.drop_pasted(vec![stored.dir]);
            }
            return;
        };
        let allowed = self.bot_still_writes(pending.client, pending.key, pane);
        let reply = stored.and_then(|stored| match allowed {
            Ok(()) => self.paste_stored(pane, key, stored),
            Err(refusal) => {
                self.drop_pasted(vec![stored.dir]);
                Err(refusal)
            }
        });
        self.refuse_or_answer(pending.client, reply);
    }

    fn paste_stored(&mut self, pane: u64, paste: u64, stored: Stored) -> Result<serde_json::Value, Refusal> {
        if self.dozing(pane) {
            self.drop_pasted(vec![stored.dir]);
            return Err(self.wake_typed(pane, true));
        }
        let path = stored.path.to_string_lossy().into_owned();
        let input = Input { pane: Some(pane), events: vec![InputEvent::Paste(pasted_text(&path))], ..Input::default() };
        let sending = self.sending(pane);
        let typed =
            self.pane_mut(pane).and_then(|term| written(term, pane, &input, sending).map(|_| term.typed_file(paste)));
        if let Err(refusal) = typed {
            self.drop_pasted(vec![stored.dir]);
            return Err(refusal);
        }
        self.clients.pasted.keep(Kept { pane, paste, path: path.clone(), dir: stored.dir });
        Ok(json(&Pasted { pane, path, bytes: stored.bytes, paste }))
    }

    fn wake_typed(&mut self, pane: u64, typed: bool) -> Refusal {
        if typed && let Err(why) = self.wake_pane(pane, Instant::now()) {
            return Refusal::new(Code::Busy, format!("pane {pane} is asleep and could not be woken: {why}"));
        }
        let state = if self.dozing(pane) && self.agents.sleeps.waking(pane) { "is waking" } else { "is asleep" };
        Refusal::new(
            Code::Busy,
            format!("pane {pane} {state}, so nothing was typed: type again once its agent is back"),
        )
    }

    fn undo_paste(&mut self, pane: u64, path: &str) -> Handled {
        let Some(paste) = self.clients.pasted.find(pane, path) else {
            return Ok(Some(kept(pane, path, Stays::Unknown)));
        };
        let now = Instant::now();
        let sending = self.sending(pane);
        let term = self.pane_mut(pane)?;
        term.settle_draft(now);
        let keys = match erasing(term, paste, &pasted_text(path), now) {
            Ok(keys) => keys,
            Err(why) => return Ok(Some(kept(pane, path, why))),
        };
        let backspace = InputEvent::Key(Key { code: "backspace".into(), ..Key::default() });
        let input = Input { pane: Some(pane), events: vec![backspace; keys], ..Input::default() };
        written(term, pane, &input, sending)?;
        term.took_back(paste);
        if let Some(dir) = self.clients.pasted.forget(paste) {
            self.drop_pasted(vec![dir]);
        }
        log::info!("control", "paste undone", pane = pane, keys = keys);
        Ok(Some(json(&Unpasted { pane, path: path.to_string(), removed: true, why: None })))
    }

    fn popup_input(&mut self, input: &Input) -> Handled {
        let term = &mut self.popup_mut().ok_or_else(no_popup)?.term;
        if let Some(wanted) = input.pane.filter(|wanted| *wanted != term.id) {
            return Err(Refusal::new(
                Code::NotFound,
                format!(
                    "the open popup is not {wanted}, so nothing was sent; read `popup.pane` from its surface lines"
                ),
            ));
        }
        let pane = term.id;
        type_into(term, pane, input, false)
    }

    pub(in crate::app) fn scroll_request(&mut self, scroll: &Scroll) -> Handled {
        let pane = explicit(scroll.pane, "scroll")?;
        let (lines, to) = match (scroll.lines, scroll.to) {
            (Some(0), _) => return Err(malformed("`lines` is a number of rows other than 0")),
            (Some(lines), None) => (Some(lines), None),
            (None, Some(end)) => (None, Some(end)),
            _ => return Err(malformed("`scroll` takes either `lines` or `to` (top or bottom), and one of them")),
        };
        let term = self.pane_mut(pane)?;
        if term.emulator.alternate_screen() {
            return Err(conflict(format!(
                "pane {pane} shows its alternate screen, which has no history: its program scrolls itself; send it \
                 keys or the wheel with `cornercase input`"
            )));
        }
        if term.emulator.mouse_mode() != MouseMode::None {
            return Err(conflict(format!(
                "the program in pane {pane} reads the mouse, so its view stays at the bottom; send it the wheel with \
                 `cornercase input`"
            )));
        }
        match (lines, to) {
            (Some(lines), _) => {
                let rows = isize::try_from(lines).unwrap_or(if lines < 0 { isize::MIN } else { isize::MAX });
                term.emulator.scroll(rows);
            }
            (None, Some(End::Top)) => term.emulator.scroll_to_top(),
            (None, _) => term.emulator.scroll_to_bottom(),
        }
        let bar = term.emulator.scrollbar();
        let scroll = surface::Scroll { total: bar.total, offset: bar.offset, rows: bar.rows };
        Ok(Some(json(&Scrolled { pane, scroll })))
    }

    pub(in crate::app) fn selection_request(&mut self, selection: &Selection) -> Handled {
        let pane = explicit(selection.pane, "selection")?;
        let picking = selection.from.is_some() || selection.to.is_some();
        if selection.to.is_some() && selection.from.is_none() {
            return Err(malformed("`to` needs `from`"));
        }
        if selection.from.is_some() && selection.to.is_none() {
            return Err(malformed("`from` needs `to`"));
        }
        if selection.clear && (picking || selection.copy) {
            return Err(malformed("`clear` cannot come with `from`, `to` or `copy`"));
        }
        let term = self.pane_mut(pane)?;
        let dims = fits(term, pane, selection.size)?;
        let failed = |e| Refusal::from(format!("cannot select in pane {pane}: {e}"));
        let text = if let Some((from, to)) = selection.from.zip(selection.to) {
            if let Some(refusal) = outside(pane, from, dims).or_else(|| outside(pane, to, dims)) {
                return Err(refusal);
            }
            let at = |point: Point| Position::new(point.x, point.y);
            term.emulator.select(at(from), at(to), selection.rectangle).map_err(failed)?
        } else if selection.clear {
            term.emulator.clear_selection().map_err(failed)?;
            None
        } else {
            term.emulator.selection_text().map_err(failed)?
        };
        if selection.copy {
            let Some(text) = &text else {
                return Err(conflict(format!("nothing is selected in pane {pane}, so nothing was copied")));
            };
            self.copy(text);
        }
        Ok(Some(json(&Done { text, ..super::pane_ids(pane) })))
    }

    pub(in crate::app) fn link_request(&mut self, at: &Link) -> Handled {
        let pane = explicit(at.pane, "link")?;
        let cell = at.cell.ok_or_else(|| malformed("`link` needs the cell to look at: pass --cell X,Y"))?;
        let place = self.projects.tab_of_pane(pane).ok_or_else(|| none("pane", pane))?;
        let home = self.home.clone();
        let workspace = self.projects.workspace(place.workspace());
        let (root, id) = (workspace.path.clone(), workspace.id);
        let term = self.projects.tab_mut(place).pane_by_mut(pane).ok_or_else(|| none("pane", pane))?;
        let dims = fits(term, pane, at.size)?;
        if let Some(refusal) = outside(pane, cell, dims) {
            return Err(refusal);
        }
        let screen = term.emulator.snapshot().map_err(|e| Refusal::from(format!("cannot read pane {pane}: {e}")))?;
        let cwd = term.cwd();
        let found = screen
            .rows
            .get(usize::from(cell.y))
            .and_then(|row| link::under(row, cell.x, cwd.as_deref(), &root, home.as_deref()));
        let link = found.map(|(span, target)| {
            let inside = target.inside();
            FileLink {
                path: target.real.to_string_lossy().into_owned(),
                inside,
                workspace: id,
                relative: inside.then(|| target.path.clone()),
                lines: target.lines.map(|(first, last)| Lines { first, last }),
                row: cell.y,
                start: span.start,
                end: span.end,
            }
        });
        Ok(Some(json(&Linked { pane, link })))
    }

    pub(in crate::app) fn ratio_request(&mut self, ratio: &Ratio, area: Option<Rect>) -> Handled {
        let Some(id) = ratio.tab else {
            return Err(malformed("`ratio` needs the tab whose split to change: pass --tab"));
        };
        #[expect(clippy::cast_possible_truncation, reason = "a ratio between 0 and 1")]
        let share = ratio.ratio as f32;
        if !(share.is_finite() && share > 0.0 && share < 1.0) {
            return Err(malformed(format!(
                "the ratio is the first side's share, between 0 and 1, such as 0.5, not {}",
                ratio.ratio
            )));
        }
        let at = self.projects.tab_index(id).ok_or_else(|| none("tab", id))?;
        let tab = self.projects.tab_mut(at);
        let moved = tab.layout.set_ratio(&ratio.path, share);
        if !moved {
            return Err(Refusal::new(
                Code::NotFound,
                format!("tab {id} has no divider at that path; the `dividers` of a surface frame list them"),
            ));
        }
        let layout = Layout::from(&tab.layout);
        log::debug!("control", "divider moved", tab = id, depth = ratio.path.len(), ratio = ratio.ratio);
        if let Some(area) = area {
            self.resize(area);
        }
        Ok(Some(json(&Moved { tab: id, layout })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_release_is_skipped_as_a_release() {
        assert_eq!(unsent(KeyKind::Release), Why::Release);
        assert_eq!([unsent(KeyKind::Press), unsent(KeyKind::Repeat)], [Why::Key, Why::Key]);
    }
}
