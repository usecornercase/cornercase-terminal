use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use parking_lot::Mutex;

use super::event::AppEvent;
use super::overlay::Overlay;
use super::toast::Toast;
use super::{App, Streamed};
use crate::control::heavy::{ENDED, RUNNING, TurnInfo, TurnLine, TurnList, WAITING};
use crate::control::{Ids, What, streamed_line};
use crate::heavy::learned::{End, Learned, label};
use crate::heavy::measure::{self, Measure};
use crate::heavy::{Asked, REMIND, Reading, SAMPLE, SAMPLE_QUICK, Turn, Turns, about, lasted};
use crate::host::memory::shown;
use crate::log::{self, Job};
use crate::process::command_line;
use crate::processes::dialog::TurnRow;
use crate::project::Hierarchy;
use crate::text::truncate_left;

use crate::time::Stamp;
use crate::ui;

mod learning;

const OUTSIDE: &str = "outside cornercase";
const COMMAND_WIDTH: usize = 40;
const RUNNING_NAMED: usize = 2;
const FOLDER_WIDTH: usize = 40;

#[derive(Debug)]
pub(crate) enum HeavyEvent {
    Measured(Vec<(u64, Option<u64>)>),
    Saved(bool),
}

pub(super) struct HeavyState {
    pub(super) turns: Turns,
    pub(super) measure: Measure,
    measuring: bool,
    next_measure: Option<Instant>,
    next_decide: Option<Instant>,
    said: HashMap<u64, Instant>,
    learned: Learned,
    learned_path: Option<PathBuf>,
    saving: bool,
    unsaved: bool,
    generation: u64,
    written: Arc<Mutex<u64>>,
}

impl Default for HeavyState {
    fn default() -> Self {
        Self {
            turns: Turns::default(),
            measure: measure::measure,
            measuring: false,
            next_measure: None,
            next_decide: None,
            said: HashMap::new(),
            learned: Learned::default(),
            learned_path: None,
            saving: false,
            unsaved: false,
            generation: 0,
            written: Arc::default(),
        }
    }
}

impl App {
    fn heavy_reading(&self) -> Reading {
        let available = (self.machines.memory.read)().ok().map(|memory| memory.available);
        let pressure = self.here_pressure();
        Reading { available, memory: pressure.memory, cpu: pressure.cpu }
    }

    pub(super) fn drive_heavy(&mut self, now: Instant) {
        if self.machines.heavy.turns.is_empty() {
            return;
        }
        self.measure_heavy(now);
        if self.machines.heavy.next_decide.is_none_or(|next| now >= next) {
            self.machines.heavy.next_decide = Some(now + SAMPLE);
            self.decide_heavy(now, None);
        }
        self.remind_heavy(now);
    }

    pub(super) fn heavy_wake(&self, now: Instant) -> Option<Duration> {
        let state = &self.machines.heavy;
        let measure = state.next_measure.filter(|_| state.turns.sample_every(now).is_some());
        let remind = state.said.values().map(|said| *said + REMIND).min();
        let decide = state.next_decide.filter(|_| state.turns.waiting().next().is_some());
        [measure, remind, decide].into_iter().flatten().min().map(|at| at.saturating_duration_since(now))
    }

    fn measure_heavy(&mut self, now: Instant) {
        let state = &mut self.machines.heavy;
        let Some(every) = state.turns.sample_every(now) else { return };
        if state.measuring || state.next_measure.is_some_and(|next| now < next) {
            return;
        }
        state.measuring = true;
        state.next_measure = Some(now + every);
        let roots: Vec<(u64, i32)> = state.turns.running().map(|turn| (turn.id(), turn.asked().pid)).collect();
        let measure = state.measure;
        let job = Job::new(log::Level::Debug, "heavy", "measure").with("turns", roots.len());
        self.spawn_job(
            job,
            move || Ok(measure(&roots)),
            |result, _| Some(AppEvent::Heavy(HeavyEvent::Measured(result.unwrap_or_default()))),
        );
    }

    pub(super) fn heavy_answered(&mut self, event: HeavyEvent) {
        match event {
            HeavyEvent::Measured(measured) => self.heavy_measured(measured),
            HeavyEvent::Saved(saved) => self.heavy_saved(saved),
        }
    }

    fn heavy_measured(&mut self, measured: Vec<(u64, Option<u64>)>) {
        let now = Instant::now();
        let state = &mut self.machines.heavy;
        state.measuring = false;
        for (turn, used) in measured {
            state.turns.measured(turn, used, now);
        }
        self.decide_heavy(now, None);
    }

    pub(super) fn decide_heavy(&mut self, now: Instant, answering: Option<u64>) -> bool {
        if self.machines.heavy.turns.waiting().next().is_none() {
            return false;
        }
        let reading = self.heavy_reading();
        let started = self.machines.heavy.turns.decide(&reading, now);
        let answered = answering.is_some_and(|turn| started.contains(&turn));
        for turn in started {
            self.heavy_started(turn, answering != Some(turn));
        }
        answered
    }

    pub(super) fn heavy_started(&mut self, turn: u64, push: bool) {
        self.machines.heavy.said.remove(&turn);
        let quick = Instant::now() + SAMPLE_QUICK;
        let state = &mut self.machines.heavy;
        state.next_measure = Some(state.next_measure.map_or(quick, |next| next.min(quick)));
        let Some(found) = self.machines.heavy.turns.get(turn).cloned() else { return };
        log::info!("heavy", "turn started", turn = turn, client = found.asked().client);
        if push {
            let line = self.running_line(turn);
            self.push_turn_line(found.asked().client, &line);
        }
        self.publish_turn(&found, RUNNING, None);
        self.heavy_rows_changed();
    }

    pub(super) fn pane_turn(&self, pane: u64) -> Option<&Turn> {
        self.machines.heavy.turns.of_pane(pane)
    }

    pub(super) fn running_line(&self, turn: u64) -> TurnLine {
        TurnLine { turn, state: RUNNING.into(), lower: self.config.heavy_low_priority, ..TurnLine::default() }
    }

    fn remind_heavy(&mut self, now: Instant) {
        let due: Vec<(u64, u64)> = {
            let state = &self.machines.heavy;
            let late = |turn: &&Turn| state.said.get(&turn.id()).is_none_or(|said| now >= *said + REMIND);
            state.turns.waiting().filter(late).map(|turn| (turn.id(), turn.asked().client)).collect()
        };
        if due.is_empty() {
            return;
        }
        let reading = self.heavy_reading();
        for (turn, client) in due {
            let line = self.waiting_line(turn, &reading, now);
            self.push_turn_line(client, &line);
            self.machines.heavy.said.insert(turn, now);
        }
    }

    pub(super) fn waiting_line(&self, turn: u64, reading: &Reading, now: Instant) -> TurnLine {
        let waiting = self.machines.heavy.turns.why(turn, reading, now).map(|(position, why)| {
            let running = why.about_room().then(|| self.running_note()).flatten();
            let sentence = why.text(position);
            running.map_or_else(|| sentence.clone(), |running| format!("{sentence} ({running})"))
        });
        TurnLine { turn, state: WAITING.into(), waiting, ..TurnLine::default() }
    }

    pub(super) fn heavy_waits(&mut self, turn: u64, now: Instant) -> TurnLine {
        let reading = self.heavy_reading();
        let line = self.waiting_line(turn, &reading, now);
        self.machines.heavy.said.insert(turn, now);
        let short = self.machines.heavy.turns.why(turn, &reading, now).map(|(position, why)| why.text(position));
        if let Some(found) = self.machines.heavy.turns.get(turn).cloned() {
            self.publish_turn(&found, WAITING, short);
        }
        line
    }

    fn running_note(&self) -> Option<String> {
        let running: Vec<String> = self
            .machines
            .heavy
            .turns
            .running()
            .map(|turn| {
                format!("{}, {}", self.turn_place(turn), command_line(None, &turn.asked().command, COMMAND_WIDTH))
            })
            .collect();
        let (named, rest) = running.split_at(running.len().min(RUNNING_NAMED));
        let more = if rest.is_empty() { String::new() } else { format!(" and {} more", rest.len()) };
        (!named.is_empty()).then(|| format!("running: {}{more}", named.join("; ")))
    }

    fn push_turn_line(&mut self, client: u64, line: &TurnLine) {
        if let Some(text) = streamed_line(line) {
            self.clients.events.push(client, Streamed::Event(text));
        }
    }

    fn publish_turn(&mut self, turn: &Turn, state: &str, waiting: Option<String>) {
        let asked = turn.asked();
        let ids = asked.pane.map_or_else(Ids::default, |pane| self.message_ids(None, &[pane]));
        let what = What::Heavy {
            turn: turn.id(),
            state: state.into(),
            command: asked.command.clone(),
            needs: asked.needs,
            waiting,
        };
        self.publish_what(what, ids);
    }

    pub(super) fn forget_heavy(&mut self, client: u64) {
        self.heavy_left(client, End::Cut, Instant::now());
    }

    pub(super) fn end_heavy(&mut self, client: u64, ok: bool, now: Instant) -> Option<u64> {
        self.heavy_left(client, if ok { End::Ok } else { End::Failed }, now)
    }

    fn heavy_left(&mut self, client: u64, end: End, now: Instant) -> Option<u64> {
        let found = self.machines.heavy.turns.of_client(client).cloned()?;
        let recorded = self.record_heavy(&found, end, now);
        self.machines.heavy.turns.leave(client);
        if recorded {
            self.refigure_waiting();
        }
        self.machines.heavy.said.remove(&found.id());
        log::info!("heavy", "turn ended", turn = found.id(), client = client, ran = found.running(), end = end.name());
        self.publish_turn(&found, ENDED, None);
        self.decide_heavy(now, None);
        self.heavy_rows_changed();
        Some(found.id())
    }

    pub(super) fn turn_place(&self, turn: &Turn) -> String {
        match (self.turn_pane(turn), &turn.asked().folder) {
            (Some(pane), _) => self.process_place(pane),
            (None, Some(folder)) => folder.clone(),
            (None, None) => OUTSIDE.into(),
        }
    }

    fn turn_pane(&self, turn: &Turn) -> Option<u64> {
        turn.asked().pane.filter(|pane| self.projects.tab_of_pane(*pane).is_some())
    }

    pub(super) fn turn_list(&self, now: Instant) -> TurnList {
        let state = &self.machines.heavy;
        let reading = state.turns.waiting().next().map(|_| self.heavy_reading()).unwrap_or_default();
        let turns = state.turns.running().chain(state.turns.waiting()).map(|turn| self.turn_info(turn, &reading, now));
        TurnList { turns: turns.collect() }
    }

    pub(super) fn turn_info(&self, turn: &Turn, reading: &Reading, now: Instant) -> TurnInfo {
        let asked = turn.asked();
        let why = self.machines.heavy.turns.why(turn.id(), reading, now);
        TurnInfo {
            turn: turn.id(),
            state: if turn.running() { RUNNING } else { WAITING }.into(),
            command: asked.command.clone(),
            needs: asked.needs,
            source: asked.source.name().into(),
            takes: asked.takes.map(|takes| about(takes).as_secs()),
            memory: turn.used().filter(|used| *used > 0),
            since: stamp(turn.arrived(), now),
            started: turn.started().map(|at| stamp(at, now)),
            waiting: why.map(|(position, why)| why.text(position)),
            position: why.map(|(position, _)| position),
            place: self.turn_place(turn),
            folder: asked.folder.clone(),
            ids: asked.pane.map_or_else(Ids::default, |pane| self.message_ids(None, &[pane])),
        }
    }

    pub(super) fn forget_turn_from_processes(&mut self, turn: u64) {
        let Some(found) = self.machines.heavy.turns.get(turn) else { return };
        let command = command_line(None, &found.asked().command, COMMAND_WIDTH);
        let (key, origin) = (&found.asked().key, found.asked().origin.clone());
        let similar = origin.as_ref().is_some_and(|origin| origin != key);
        let forgotten = origin.map_or(0, |origin| self.forget_learned(Some(&origin)));
        let (text, icon) = match (forgotten, similar) {
            (0, _) => (format!("nothing was measured for {command}"), ui::ToastIcon::Bug),
            (_, true) => (format!("forgot what was measured for a command similar to {command}"), ui::ToastIcon::Check),
            (_, false) => (format!("forgot what was measured for {command}"), ui::ToastIcon::Check),
        };
        self.messages.toast = Some(Toast::new(text, icon));
    }

    pub(super) fn start_turn_from_processes(&mut self, turn: u64) {
        let (text, icon) = match self.start_turn_now(turn, Instant::now()) {
            Ok(()) => (format!("started turn {turn} now"), ui::ToastIcon::Check),
            Err(refusal) => (refusal.message, ui::ToastIcon::Bug),
        };
        self.messages.toast = Some(Toast::new(text, icon));
    }

    pub(super) fn heavy_rows_changed(&mut self) {
        if !matches!(self.overlay, Some(Overlay::Processes(_))) {
            return;
        }
        let rows = self.heavy_rows(Instant::now());
        if let Some(Overlay::Processes(dialog)) = &mut self.overlay {
            dialog.turns_listed(rows);
        }
    }

    pub(super) fn heavy_rows(&self, now: Instant) -> Vec<TurnRow> {
        let turns = &self.machines.heavy.turns;
        let reading = turns.waiting().next().map(|_| self.heavy_reading()).unwrap_or_default();
        turns.running().chain(turns.waiting()).map(|turn| self.turn_row(turn, &reading, now)).collect()
    }

    fn turn_row(&self, turn: &Turn, reading: &Reading, now: Instant) -> TurnRow {
        let asked = turn.asked();
        let place = match (self.turn_pane(turn), &asked.folder) {
            (None, Some(folder)) => truncate_left(folder, FOLDER_WIDTH),
            _ => self.turn_place(turn),
        };
        let why = self.machines.heavy.turns.why(turn.id(), reading, now);
        let needs = needs_text(asked);
        let text = match (why, turn.started()) {
            (Some((position, why)), _) => format!("{} · {place} · {needs}", why.brief(position)),
            (None, Some(at)) => format!("running {} · {place} · {needs}", lasted(now.saturating_duration_since(at))),
            (None, None) => place.clone(),
        };
        let why = why.map(|(position, why)| why.text(position));
        TurnRow {
            id: turn.id(),
            text,
            why,
            place,
            command: command_line(None, &asked.command, COMMAND_WIDTH),
            memory: if turn.running() { turn.used().unwrap_or_default() } else { asked.needs },
            waiting: !turn.running(),
            learned: asked.origin.as_ref().is_some_and(|origin| self.machines.heavy.learned.knows(origin)),
        }
    }
}

fn needs_text(asked: &Asked) -> String {
    let needs = format!("needs {} ({})", shown(asked.needs), label(asked.source.name()));
    asked.takes.map_or_else(|| needs.clone(), |takes| format!("{needs}, about {}", lasted(about(takes))))
}

fn stamp(at: Instant, now: Instant) -> String {
    let wall = SystemTime::now().checked_sub(now.saturating_duration_since(at)).unwrap_or_else(SystemTime::now);
    Stamp(wall).to_string()
}
