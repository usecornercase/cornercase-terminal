use crossterm::event::{KeyCode, KeyEvent};

use super::Place;
use crate::accounts::AgentAccounts;
use crate::editor::Editor;
use crate::list::Combo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
    Prompt,
    When,
    Clock,
    Date,
    Amount,
    Unit,
    Day,
    Place,
    OpenIn,
    Branch,
    Agent,
    Account,
    Mode,
    Cleanup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    At,
    Tomorrow,
    On,
    In,
    Every,
    Daily,
    Weekdays,
    Weekly,
    ClaudeReset,
    CodexReset,
    Free,
}

impl When {
    pub(crate) const ALL: [Self; 11] = [
        Self::At,
        Self::Tomorrow,
        Self::On,
        Self::In,
        Self::Every,
        Self::Daily,
        Self::Weekdays,
        Self::Weekly,
        Self::ClaudeReset,
        Self::CodexReset,
        Self::Free,
    ];

    pub(crate) fn repeats(self) -> bool {
        matches!(self, Self::Every | Self::Daily | Self::Weekdays | Self::Weekly)
    }

    pub(crate) fn takes_flows(self) -> bool {
        self.repeats() || self == Self::Free
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::At => "at",
            Self::Tomorrow => "tomorrow at",
            Self::On => "on",
            Self::In => "in",
            Self::Every => "every",
            Self::Daily => "every day at",
            Self::Weekdays => "every weekday at",
            Self::Weekly => "every week on",
            Self::ClaudeReset => "Claude reset",
            Self::CodexReset => "Codex reset",
            Self::Free => "when there is room",
        }
    }

    pub(crate) fn combo(self) -> Combo {
        Combo::new(
            Self::ALL.iter().map(|when| when.label().to_string()).collect(),
            Self::ALL.iter().position(|w| *w == self),
        )
    }
}

pub(crate) const UNITS: [(&str, char); 4] = [("minutes", 'm'), ("hours", 'h'), ("days", 'd'), ("weeks", 'w')];

pub(crate) const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

pub(crate) const OPEN_IN: [&str; 2] = ["new tab", "new worktree"];

#[derive(Debug, Clone)]
pub(crate) struct Choice {
    pub(crate) label: String,
    pub(crate) place: Place,
    pub(crate) worktree: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    None,
    Submit,
    Cancel,
    Chose(Control),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Room {
    pub(crate) width: usize,
    pub(crate) list: usize,
    pub(crate) prompt: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct Choices {
    pub(crate) places: Vec<Choice>,
    pub(crate) place: Option<usize>,
    pub(crate) kinds: Vec<String>,
    pub(crate) agent: usize,
    pub(crate) flows: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Form {
    pub(crate) id: Option<u64>,
    pub(crate) label: Option<String>,
    pub(crate) machine: Option<String>,
    pub(crate) prompt: Editor,
    pub(crate) when: Combo,
    pub(crate) clock: Editor,
    pub(crate) date: Editor,
    pub(crate) amount: Editor,
    pub(crate) unit: Combo,
    pub(crate) day: Combo,
    pub(crate) places: Vec<Choice>,
    pub(crate) shown: Vec<usize>,
    pub(crate) place: Combo,
    pub(crate) open_in: Combo,
    pub(crate) branch: Editor,
    pub(crate) kinds: Vec<String>,
    pub(crate) flows: Vec<String>,
    pub(crate) agent: Combo,
    pub(crate) cleanup: bool,
    pub(crate) cleanup_off: Option<String>,
    pub(crate) account: Option<AgentAccounts>,
    pub(crate) mode: Combo,
    pub(crate) focus: Control,
    pub(crate) zone: String,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
}

impl Form {
    pub(crate) fn new(choices: Choices, zone: String, today: &str) -> Self {
        let Choices { places, place, kinds, agent, flows } = choices;
        Self {
            id: None,
            label: None,
            machine: None,
            prompt: Editor::default(),
            when: When::In.combo(),
            clock: Editor::new("09:00"),
            date: Editor::new(today),
            amount: Editor::new("2"),
            unit: Combo::new(UNITS.iter().map(|(name, _)| (*name).to_string()).collect(), Some(1)),
            day: Combo::new(DAYS.map(String::from).into(), Some(0)),
            place: Combo::new(places.iter().map(|choice| choice.label.clone()).collect(), place),
            shown: (0..places.len()).collect(),
            places,
            open_in: Combo::new(OPEN_IN.map(String::from).into(), Some(0)),
            branch: Editor::default(),
            agent: Combo::new(kinds.clone(), Some(agent)),
            kinds,
            flows,
            cleanup: false,
            cleanup_off: None,
            account: None,
            mode: Combo::new(vec![crate::agents::DEFAULT_MODE.into()], Some(0)),
            focus: Control::Prompt,
            zone,
            busy: false,
            error: None,
        }
    }

    pub(crate) fn chosen_account(&self) -> Option<(&str, &str)> {
        self.account.as_ref().map(|account| (account.kind.as_str(), account.chosen()))
    }

    pub(crate) fn kind(&self) -> When {
        self.when.chosen().and_then(|i| When::ALL.get(i)).copied().unwrap_or(When::In)
    }

    pub(crate) fn choice(&self) -> Option<&Choice> {
        self.place.chosen().and_then(|i| self.shown.get(i)).and_then(|i| self.places.get(*i))
    }

    pub(crate) fn bot(&self) -> Option<&str> {
        self.choice().and_then(|choice| choice.place.bot.as_deref())
    }

    pub(crate) fn flow(&self) -> Option<&str> {
        if self.bot().is_some() {
            return None;
        }
        let chosen = self.agent.chosen()?;
        let at = chosen.checked_sub(self.kinds.len())?;
        self.kind().takes_flows().then(|| self.flows.get(at)).flatten().map(String::as_str)
    }

    pub(crate) fn refit(&mut self) {
        let routine = self.kind().repeats();
        let place = self.choice().map(|choice| (choice.label.clone(), choice.place.project.clone()));
        self.shown = (0..self.places.len())
            .filter(|i| {
                !routine
                    || self.places.get(*i).is_some_and(|choice| {
                        choice.place.bot.is_some() || (choice.worktree && choice.place.workspace.is_none())
                    })
            })
            .collect();
        let labels: Vec<String> =
            self.shown.iter().filter_map(|i| self.places.get(*i)).map(|choice| choice.label.clone()).collect();
        let same_label = |(label, _): &(String, std::path::PathBuf)| labels.iter().position(|shown| shown == label);
        let same_project = |(_, project): &(String, std::path::PathBuf)| {
            self.shown.iter().position(|i| {
                self.places.get(*i).is_some_and(|choice| choice.place.bot.is_none() && choice.place.project == *project)
            })
        };
        let at = place
            .as_ref()
            .and_then(|place| same_label(place).or_else(|| same_project(place)))
            .or(usize::from(!labels.is_empty()).checked_sub(1));
        self.place = Combo::new(labels, at);
        let agent = self.agent.label().map(str::to_string);
        let mut options = self.kinds.clone();
        if self.kind().takes_flows() {
            options.extend(self.flows.iter().map(|flow| format!("{flow} (flow)")));
        }
        let at = agent.and_then(|agent| options.iter().position(|option| *option == agent)).unwrap_or_default();
        self.agent = Combo::new(options, Some(at));
    }

    pub(crate) fn can_branch(&self) -> bool {
        self.choice().is_some_and(|choice| choice.worktree)
    }

    pub(crate) fn worktree(&self) -> bool {
        self.can_branch() && self.open_in.chosen() == Some(1)
    }

    pub(crate) fn repeat(&self) -> Option<String> {
        let clock = self.clock.text().trim().to_string();
        match self.kind() {
            When::Every => Some(format!("{}{}", self.amount.text().trim(), self.unit_letter())),
            When::Daily => Some(format!("day {clock}")),
            When::Weekdays => Some(format!("weekday {clock}")),
            When::Weekly => {
                let day = self.day.chosen().and_then(|i| DAYS.get(i)).unwrap_or(&DAYS[0]);
                Some(format!("{day} {clock}"))
            }
            _ => None,
        }
    }

    fn unit_letter(&self) -> char {
        self.unit.chosen().and_then(|i| UNITS.get(i)).map_or('h', |(_, unit)| *unit)
    }

    pub(crate) fn at(&self) -> String {
        let clock = self.clock.text().trim().to_string();
        match self.kind() {
            When::At => clock,
            When::Tomorrow => format!("tomorrow {clock}"),
            When::On => format!("{} {clock}", self.date.text().trim()),
            When::In => format!("in {}{}", self.amount.text().trim(), self.unit_letter()),
            When::Every | When::Daily | When::Weekdays | When::Weekly | When::Free => String::new(),
            When::ClaudeReset => "claude reset".into(),
            When::CodexReset => "codex reset".into(),
        }
    }

    fn values(&self) -> &'static [Control] {
        match self.kind() {
            When::At | When::Tomorrow | When::Daily | When::Weekdays => &[Control::Clock],
            When::On => &[Control::Date, Control::Clock],
            When::In | When::Every => &[Control::Amount, Control::Unit],
            When::Weekly => &[Control::Day, Control::Clock],
            When::ClaudeReset | When::CodexReset | When::Free => &[],
        }
    }

    fn after_place(&self) -> Vec<Control> {
        if self.bot().is_some() {
            return Vec::new();
        }
        let routine = self.kind().repeats();
        let mut controls = Vec::new();
        if self.can_branch() && !routine {
            controls.push(Control::OpenIn);
        }
        if self.worktree() && !routine {
            controls.push(Control::Branch);
        }
        controls.push(Control::Agent);
        if self.account.is_some() && self.flow().is_none() {
            controls.push(Control::Account);
        }
        if self.flow().is_none() {
            controls.push(Control::Mode);
        }
        if routine && self.cleanup_off.is_none() {
            controls.push(Control::Cleanup);
        }
        controls
    }

    pub(crate) fn controls(&self) -> Vec<Control> {
        let mut controls = vec![Control::Prompt, Control::When];
        controls.extend(self.values());
        if self.bot().is_none() {
            controls.push(Control::Place);
        }
        controls.extend(self.after_place());
        controls
    }

    pub(crate) fn editor_of(&self, control: Control) -> Option<&Editor> {
        match control {
            Control::Prompt => Some(&self.prompt),
            Control::Clock => Some(&self.clock),
            Control::Date => Some(&self.date),
            Control::Amount => Some(&self.amount),
            Control::Branch => Some(&self.branch),
            _ => None,
        }
    }

    pub(crate) fn editor(&mut self, control: Control) -> Option<&mut Editor> {
        match control {
            Control::Prompt => Some(&mut self.prompt),
            Control::Clock => Some(&mut self.clock),
            Control::Date => Some(&mut self.date),
            Control::Amount => Some(&mut self.amount),
            Control::Branch => Some(&mut self.branch),
            _ => None,
        }
    }

    pub(crate) fn combo_of(&self, control: Control) -> Option<&Combo> {
        match control {
            Control::When => Some(&self.when),
            Control::Unit => Some(&self.unit),
            Control::Day => Some(&self.day),
            Control::Place => Some(&self.place),
            Control::OpenIn => Some(&self.open_in),
            Control::Agent => Some(&self.agent),
            Control::Account => self.account.as_ref().map(|account| &account.combo),
            Control::Mode => Some(&self.mode),
            _ => None,
        }
    }

    pub(crate) fn combo(&mut self, control: Control) -> Option<&mut Combo> {
        match control {
            Control::When => Some(&mut self.when),
            Control::Unit => Some(&mut self.unit),
            Control::Day => Some(&mut self.day),
            Control::Place => Some(&mut self.place),
            Control::OpenIn => Some(&mut self.open_in),
            Control::Agent => Some(&mut self.agent),
            Control::Account => self.account.as_mut().map(|account| &mut account.combo),
            Control::Mode => Some(&mut self.mode),
            _ => None,
        }
    }

    pub(crate) fn opened(&self) -> Option<Control> {
        self.controls().into_iter().find(|control| self.combo_of(*control).is_some_and(Combo::is_open))
    }

    pub(crate) fn close_lists(&mut self) {
        for control in [
            Control::When,
            Control::Unit,
            Control::Day,
            Control::Place,
            Control::OpenIn,
            Control::Agent,
            Control::Account,
            Control::Mode,
        ] {
            self.combo(control).into_iter().for_each(Combo::close);
        }
    }

    pub(crate) fn focus_on(&mut self, control: Control) {
        self.close_lists();
        self.focus = control;
    }

    fn step_focus(&mut self, forward: bool) {
        let controls = self.controls();
        let at = controls.iter().position(|control| *control == self.focus).unwrap_or_default();
        let next = (if forward { at + 1 } else { at + controls.len() - 1 }) % controls.len();
        self.focus_on(controls[next]);
    }

    pub(crate) fn key(&mut self, key: KeyEvent, room: Room) -> Step {
        self.error = None;
        if let Some(open) = self.opened().filter(|_| !matches!(key.code, KeyCode::Tab | KeyCode::BackTab)) {
            let changed = self.combo(open).is_some_and(|combo| combo.key(key, room.list));
            return if changed { self.chose(open) } else { Step::None };
        }
        match key.code {
            KeyCode::Esc => return Step::Cancel,
            KeyCode::Tab => self.step_focus(true),
            KeyCode::BackTab => self.step_focus(false),
            KeyCode::Enter if self.focus != Control::Prompt => return Step::Submit,
            KeyCode::Char(' ') if self.focus == Control::Cleanup => self.cleanup = !self.cleanup,
            _ => self.type_key(key, room),
        }
        Step::None
    }

    fn type_key(&mut self, key: KeyEvent, room: Room) {
        let focus = self.focus;
        if focus == Control::Prompt {
            self.prompt.key(key, room.width, room.prompt);
        } else if let Some(combo) = self.combo(focus) {
            combo.key(key, room.list);
        } else if let Some(editor) = self.editor(focus) {
            editor.one_line_key(key, room.width);
        }
    }

    pub(crate) fn scroll_prompt(&mut self, delta: isize, width: usize, rows: usize) {
        self.prompt.scroll_by(delta, width, rows);
    }

    pub(crate) fn chose(&mut self, control: Control) -> Step {
        if !self.controls().contains(&self.focus) {
            self.focus = control;
        }
        Step::Chose(control)
    }
}

#[cfg(test)]
mod tests;
