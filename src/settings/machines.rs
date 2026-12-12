use crate::host::memory::free_of;
use crate::machines::memory::MemoryInfo;
use crate::machines::{self, HERE_ICON, Info, Machine, State};
use crate::text::{cells, pad_cells, truncate_cells_left};
use crate::version;

use super::{Action, Row, Settings};

const FOLDER_WIDTH: usize = 24;
const HINT: &str = "enter edits a machine · × removes it, and its server keeps running there";
const SHOWN_HINT: &str = "enter edits a machine · ✓ hides it here · × removes it; its server keeps running there";
const HERE_HINT: &str =
    "this computer runs the server you are using; enter names it, as the agents section tags its agents";
const HIDDEN_HINT: &str =
    "hidden: nothing is linked and its server keeps running there; its toggle shows it here again";
const UPDATE_NOTE: &str = "installs this version there with cornercase update; nothing restarts";
const ADD_NOTE: &str = "another computer you reach with ssh";
const MEMORY_NOTE: &str = "what auto, the queue and flows here count on, unless a flow says";
const HEAVY_MEMORY_NOTE: &str = "what cornercase heavy counts on, unless --memory says";
const HEAVY_PRIORITY_NOTE: &str = "below the window, the agents and the shells";
const HEAVY_FLOWS_NOTE: &str = "a flow's agents are told to put cornercase heavy before tests and builds";

pub(super) enum Picked {
    Machine { at: usize, machine: Machine, update: bool },
    Add,
}

impl Settings {
    pub(super) fn machine_rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Here];
        for at in 0..self.config.machines.len() {
            rows.push(Row::Machine(at));
            if self.machine_info(at).is_some_and(|info| info.problem.is_none() && info.state == State::Older) {
                rows.push(Row::UpdateMachine(at));
            }
        }
        rows.extend([Row::AddMachine, Row::DefaultMemory, Row::HeavyMemory, Row::HeavyPriority, Row::HeavyFlows]);
        rows
    }

    pub(super) fn picked_machine(&self) -> Option<Picked> {
        let machine = |at: usize, update: bool| {
            self.config.machines.get(at).map(|machine| Picked::Machine { at, machine: machine.clone(), update })
        };
        match self.row()? {
            Row::Machine(at) => machine(at, false),
            Row::UpdateMachine(at) => machine(at, true),
            Row::AddMachine => Some(Picked::Add),
            _ => None,
        }
    }

    pub(super) fn pick_machine_again(&mut self, picked: Picked) {
        let wanted = match picked {
            Picked::Add => Row::AddMachine,
            Picked::Machine { at, machine, update } => {
                let machines = &self.config.machines;
                let same = |listed: &Machine| Machine { shown: machine.shown, ..listed.clone() } == machine;
                let kept = machines.get(at).is_some_and(same).then_some(at);
                match kept.or_else(|| machines.iter().position(same)) {
                    Some(at) if update => Row::UpdateMachine(at),
                    Some(at) => Row::Machine(at),
                    None => Row::Here,
                }
            }
        };
        let rows = self.rows();
        let found = rows.iter().position(|row| *row == wanted).or_else(|| match wanted {
            Row::UpdateMachine(at) => rows.iter().position(|row| *row == Row::Machine(at)),
            _ => None,
        });
        if let Some(i) = found {
            self.cursor = i;
        }
    }

    pub(crate) fn take_machines(&mut self, infos: Vec<Info>) {
        let was = self.row();
        self.machines = infos;
        let rows = self.rows();
        let kept = was.and_then(|was| {
            let same = rows.iter().position(|row| *row == was);
            same.or_else(|| match was {
                Row::UpdateMachine(at) => rows.iter().position(|row| *row == Row::Machine(at)),
                _ => None,
            })
        });
        if let Some(at) = kept {
            self.cursor = at;
        }
    }

    pub(crate) fn machine_info(&self, at: usize) -> Option<Info> {
        let machine = self.config.machines.get(at)?;
        let listed =
            self.machines.get(at).filter(|info| info.name == machine.name && info.destination == machine.destination);
        Some(listed.cloned().unwrap_or_else(|| {
            let problem = machine.problem(&self.config.machines[..at]);
            Info::of(machine, None, problem, None)
        }))
    }

    pub(super) fn machine_row(&self, row: &Row) -> (String, String, String, bool) {
        match row {
            Row::Here => {
                let name = self.on.as_deref().unwrap_or(machines::HERE);
                let own = machines::own_name(&self.config.computer_name, self.host_name.clone()).unwrap_or_default();
                (format!("  {HERE_ICON} {name}"), own, self.here_note(), false)
            }
            Row::Machine(at) => self.machine_text(*at),
            Row::UpdateMachine(at) => {
                let updating = self.machine_info(*at).is_some_and(|info| info.updating);
                let note = if updating { "updating…" } else { UPDATE_NOTE };
                ("    update…".into(), String::new(), note.into(), false)
            }
            Row::DefaultMemory => {
                ("a start needs".into(), self.config.default_memory.clone(), MEMORY_NOTE.into(), false)
            }
            Row::HeavyMemory => {
                ("a command needs".into(), self.config.heavy_memory.clone(), HEAVY_MEMORY_NOTE.into(), false)
            }
            Row::HeavyPriority => {
                let value = if self.config.heavy_low_priority { "[x] on" } else { "[ ] off" };
                ("at low priority".into(), value.into(), HEAVY_PRIORITY_NOTE.into(), false)
            }
            Row::HeavyFlows => {
                let value = if self.config.heavy_flows { "[x] on" } else { "[ ] off" };
                ("flows take turns".into(), value.into(), HEAVY_FLOWS_NOTE.into(), false)
            }
            _ => ("+ add machine".into(), String::new(), ADD_NOTE.into(), false),
        }
    }

    fn here_note(&self) -> String {
        let memory = self.here_memory.as_ref().and_then(MemoryInfo::memory);
        let free = memory.map(|memory| free_of(memory.available, memory.total));
        let parts: Vec<String> =
            std::iter::once(version::CURRENT.to_string()).chain(free).chain(self.here_pressure.note()).collect();
        parts.join(" · ")
    }

    fn machine_text(&self, at: usize) -> (String, String, String, bool) {
        let (Some(machine), Some(info)) = (self.config.machines.get(at), self.machine_info(at)) else {
            return (String::new(), String::new(), String::new(), false);
        };
        let label = format!("{} {}", machines::known_icon(&machine.icon), machine.name);
        (label, self.place(machine), info.note(self.now), info.problem.is_some())
    }

    fn longest(&self, text: fn(&Machine) -> &str, most: usize) -> usize {
        self.config.machines.iter().map(|machine| cells(text(machine))).max().unwrap_or_default().min(most)
    }

    fn place(&self, machine: &Machine) -> String {
        let width = self.longest(|machine| &machine.destination, usize::MAX);
        pad_cells(&machine.destination, width)
    }

    pub(super) fn machine_tail(&self, row: &Row) -> String {
        let Some(machine) = (match row {
            Row::Machine(at) => self.config.machines.get(*at),
            _ => None,
        }) else {
            return String::new();
        };
        let width = self.longest(|machine| &machine.folder, FOLDER_WIDTH);
        pad_cells(&truncate_cells_left(&machine.folder, width), width)
    }

    pub(super) fn machine_mark(&self, row: &Row) -> Option<State> {
        let Row::Machine(at) = row else { return None };
        self.machine_info(*at).map(|info| match (info.problem.is_some(), info.shown) {
            (true, _) => State::Unreachable,
            (false, false) => State::Connecting,
            (false, true) => info.state,
        })
    }

    pub(super) fn machine_toggle(&self, row: &Row) -> Option<bool> {
        let Row::Machine(at) = row else { return None };
        let accepted = self.machine_info(*at).is_some_and(|info| info.problem.is_none());
        self.config.machines.get(*at).filter(|_| accepted).map(|machine| machine.shown)
    }

    pub(crate) fn toggling(&self, row: usize) -> Option<Action> {
        let row = self.rows().get(row)?.clone();
        let shown = self.machine_toggle(&row)?;
        let Row::Machine(at) = row else { return None };
        Some(Action::ShowMachine(at, !shown))
    }

    pub(super) fn activate_machine(&mut self, row: &Row) -> Action {
        match row {
            Row::Here => self.start_edit(row.clone(), self.config.computer_name.clone()),
            Row::DefaultMemory => self.start_edit(row.clone(), self.config.default_memory.clone()),
            Row::HeavyMemory => self.start_edit(row.clone(), self.config.heavy_memory.clone()),
            Row::HeavyPriority => self.flip(
                |c| &mut c.heavy_low_priority,
                [
                    "commands run with cornercase heavy get a lower CPU priority",
                    "commands run with cornercase heavy keep the normal CPU priority",
                ],
            ),
            Row::HeavyFlows => self.flip(
                |c| &mut c.heavy_flows,
                [
                    "flows tell their agents to take turns for tests and builds",
                    "flows no longer tell their agents about cornercase heavy",
                ],
            ),
            Row::Machine(at) => Action::EditMachine(*at),
            Row::UpdateMachine(at) => Action::UpdateMachine(*at),
            Row::AddMachine => Action::AddMachine,
            _ => Action::None,
        }
    }

    pub(super) fn machine_removal(row: &Row) -> Option<Action> {
        match row {
            Row::Machine(at) => Some(Action::RemoveMachine(*at)),
            _ => None,
        }
    }

    pub(super) fn machine_hint(&self) -> String {
        match self.row() {
            Some(row @ (Row::Machine(at) | Row::UpdateMachine(at))) => {
                let Some(info) = self.machine_info(at) else { return HINT.into() };
                if !info.shown && info.problem.is_none() {
                    return HIDDEN_HINT.into();
                }
                let hint = if self.machine_toggle(&row) == Some(true) { SHOWN_HINT } else { HINT };
                info.error.unwrap_or_else(|| hint.into())
            }
            Some(Row::Here) => match &self.on {
                Some(on) => format!(
                    "{on} runs the server this window is on, and enter names it: these are its machines; the machine button lists your computer's"
                ),
                None => HERE_HINT.into(),
            },
            _ => HINT.into(),
        }
    }
}
