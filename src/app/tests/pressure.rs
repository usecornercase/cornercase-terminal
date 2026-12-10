use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::style::Color;
use serde_json::Value;

use super::*;
use crate::app::processes_dialog::ProcessesEvent;
use crate::control::{Response, What};
use crate::host::pressure::{Reader, Readings};
use crate::os::pressure::{CpuSignal, MemorySignal, Signals};
use crate::pressure::{Level, Resource};
use crate::processes::dialog::Sort;

type Told = (String, Vec<u64>, Option<Resource>, Option<Level>);

const NOTICES: u64 = 9;

const CRITICAL: &str = "memory is critical on this computer";

fn measured(memory: MemorySignal, cpu: CpuSignal) -> Readings {
    Readings::Measured(Signals { memory: Some(memory), cpu: Some(cpu) })
}

fn at_rest(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    measured(MemorySignal::Stall { some10: 0.0, full10: 0.0 }, CpuSignal::Stall { some10: 0.5 })
}

fn memory_high(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    measured(MemorySignal::Stall { some10: 20.0, full10: 0.0 }, CpuSignal::Stall { some10: 0.5 })
}

fn memory_critical(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    measured(MemorySignal::Stall { some10: 40.0, full10: 20.0 }, CpuSignal::Stall { some10: 0.5 })
}

fn cpu_high(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    measured(MemorySignal::Stall { some10: 0.0, full10: 0.0 }, CpuSignal::Stall { some10: 60.0 })
}

#[cfg(unix)]
fn cpu_critical(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    measured(MemorySignal::Stall { some10: 0.0, full10: 0.0 }, CpuSignal::Stall { some10: 95.0 })
}

fn unread(_: &mut crate::os::pressure::Probe, _: Instant) -> Readings {
    Readings::Measured(Signals::default())
}

struct Watched {
    app: App,
    rx: Receiver<AppEvent>,
    start: Instant,
    second: u64,
}

impl Watched {
    fn of((mut app, rx): (App, Receiver<AppEvent>)) -> Self {
        app.machines.pressure.read = at_rest;
        app.clients.events.subscribe(NOTICES, Vec::new(), false, true);
        let start = Instant::now();
        app.watch_pressure(start);
        Self { app, rx, start, second: 0 }
    }

    #[cfg(unix)]
    fn new() -> Self {
        Self::of(app())
    }

    fn empty() -> Self {
        Self::of(empty_app())
    }

    fn for_seconds(&mut self, seconds: u64, read: Reader) -> &mut Self {
        self.app.machines.pressure.read = read;
        for _ in 0..seconds / 5 {
            self.second += 5;
            self.app.refresh_at(self.start + Duration::from_secs(self.second), crate::time::now());
        }
        self
    }

    fn heaviest_answered(&mut self) {
        loop {
            let event = self.rx.recv_timeout(Duration::from_secs(30)).expect("the heaviest pane's sample");
            let pressure = matches!(event, AppEvent::Processes(ProcessesEvent::Heaviest { .. }));
            self.app.handle_event(event, AREA).expect("handle event");
            if pressure {
                return;
            }
        }
    }

    fn told(&mut self) -> Vec<Told> {
        let events = self.app.take_events();
        let own = events.iter().filter(|(client, _)| *client == NOTICES).map(|(_, streamed)| streamed);
        told(own)
            .into_iter()
            .filter_map(|(what, _)| match what {
                What::Message { kind, message, panes, resource, level, .. } if kind == "pressure" => {
                    Some((message, panes, resource, level))
                }
                _ => None,
            })
            .collect()
    }

    fn button(&self) -> Rect {
        ui::pressure_button(app_areas(&self.app).more, self.app.pressure_shown()).0
    }
}

fn machines_here(app: &mut App) -> Value {
    let text = serde_json::json!({ "contract": 1, "command": "machines", "args": { "action": "list" } }).to_string();
    app.request(NOTICES, &text, Some(AREA), Instant::now());
    let (_, answer) = app.take_answers().pop().expect("an answer");
    match serde_json::from_str(&answer).expect("a response") {
        Response::Ok(value) => value["here"]["pressure"].clone(),
        Response::Error(message) => panic!("machines failed: {message}"),
    }
}

fn find(buffer: &Buffer, text: &str) -> Option<Position> {
    let area = buffer.area;
    let fits = |x: u16, y: u16| {
        text.chars().enumerate().all(|(i, c)| {
            let x = x + u16::try_from(i).expect("short text");
            x < area.right() && buffer[(x, y)].symbol() == c.to_string()
        })
    };
    (area.y..area.bottom()).find_map(|y| (area.x..area.right()).find(|x| fits(*x, y)).map(|x| Position::new(x, y)))
}

mod the_button {
    use super::*;

    #[test]
    fn shows_once_memory_pressure_lasts() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_high);

        assert_eq!(watched.app.pressure_shown(), Some((Resource::Memory, Level::High)));
        let button = watched.button();
        let t = render(&mut watched.app, AREA);
        let at = find(t.backend().buffer(), "memory high").expect("the button's label");
        assert!(button.contains(at), "{at:?} outside {button:?}");
        assert_eq!(t.backend().buffer()[at].fg, Color::Yellow);
    }

    #[test]
    fn a_short_spike_shows_nothing() {
        let mut watched = Watched::empty();
        watched.for_seconds(10, memory_high).for_seconds(120, at_rest);

        assert_eq!(watched.app.pressure_shown(), None);
        assert!(watched.button().is_empty());
    }

    #[test]
    fn goes_once_the_computer_recovers() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_high);
        assert!(watched.app.pressure_shown().is_some());

        watched.for_seconds(65, at_rest);

        assert_eq!(watched.app.pressure_shown(), None);
    }

    #[rstest::rstest]
    #[case::by_memory(memory_high as Reader, 25, Sort::Memory)]
    #[case::by_cpu(cpu_high as Reader, 65, Sort::Cpu)]
    fn opens_processes_sorted_by_what_is_short(#[case] read: Reader, #[case] seconds: u64, #[case] sort: Sort) {
        let mut watched = Watched::empty();
        watched.for_seconds(seconds, read);
        let button = watched.button();
        assert!(!button.is_empty());

        click(&mut watched.app, button.as_position());

        match &watched.app.overlay {
            Some(Overlay::Processes(dialog)) => assert_eq!(dialog.sort, sort),
            _ => panic!("Processes is not open"),
        }
    }
}

mod a_critical_level {
    use super::*;

    #[test]
    fn without_panes_tells_once_without_naming_one() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_critical);
        watched.heaviest_answered();

        let toast = watched.app.messages.toast.as_ref().expect("a toast");
        assert_eq!((toast.message.as_str(), toast.icon), (CRITICAL, ui::ToastIcon::Warning));
        assert_eq!(watched.app.outbox.take_notifications().len(), 1);
        assert_eq!(
            watched.told(),
            vec![(CRITICAL.to_string(), Vec::new(), Some(Resource::Memory), Some(Level::Critical))]
        );
    }

    #[cfg(unix)]
    #[test]
    fn tells_once_per_episode_naming_the_heaviest_pane() {
        let mut watched = Watched::new();
        watched.app.machines.memory.read = || Ok(Memory { total: 1024, available: 512 });
        let pane = term(&watched.app, 0).id;
        watched.for_seconds(25, memory_critical);
        watched.heaviest_answered();
        let toast = watched.app.messages.toast.take().expect("a toast").message;
        let place = watched.app.process_place(pane);
        assert!(toast.starts_with(&format!("{CRITICAL}: {place} uses ")), "{toast}");
        let told = watched.told();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!((&told[0].1, told[0].3), (&vec![pane], Some(Level::Critical)));
        assert_eq!(watched.app.outbox.take_notifications().len(), 1);

        watched.for_seconds(60, memory_critical);
        assert!(watched.app.messages.toast.is_none());
        assert_eq!(watched.told(), Vec::new());

        watched.for_seconds(65, at_rest).for_seconds(25, memory_critical);
        watched.heaviest_answered();
        assert!(watched.app.messages.toast.is_some());
        assert_eq!(watched.app.outbox.take_notifications().len(), 1);
    }

    #[cfg(unix)]
    #[rstest::rstest]
    #[case::cpu(cpu_critical as Reader, 65, "cpu is critical on this computer")]
    #[case::memory(memory_critical as Reader, 25, CRITICAL)]
    fn names_no_pane_that_is_not_part_of_the_load(#[case] read: Reader, #[case] seconds: u64, #[case] text: &str) {
        let mut watched = Watched::new();
        assert!(watched.app.projects.tab_of_pane(term(&watched.app, 0).id).is_some());
        watched.for_seconds(seconds, read);
        watched.heaviest_answered();

        let toast = watched.app.messages.toast.take().expect("a toast");
        assert_eq!(toast.message, text);
        let told = watched.told();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!((told[0].0.as_str(), &told[0].1), (text, &Vec::new()));
    }

    #[test]
    fn can_be_kept_from_the_window_but_not_from_programs() {
        let mut watched = Watched::empty();
        watched.app.config.pressure_notice = false;
        watched.for_seconds(25, memory_critical);
        watched.heaviest_answered();

        assert!(watched.app.messages.toast.is_none());
        assert_eq!(watched.app.outbox.take_notifications(), Vec::new());
        assert_eq!(watched.told().len(), 1);
    }

    #[test]
    fn whose_heaviest_pane_answers_after_the_level_changed_is_told_first_without_it() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_critical).for_seconds(5, unread);
        watched.heaviest_answered();

        assert!(watched.app.messages.toast.is_none());
        assert_eq!(watched.app.outbox.take_notifications(), Vec::new());
        let levels: Vec<_> = watched.told().into_iter().map(|(text, panes, _, level)| (text, panes, level)).collect();
        assert_eq!(
            levels,
            vec![
                (CRITICAL.to_string(), Vec::new(), Some(Level::Critical)),
                ("memory can no longer be read on this computer".to_string(), Vec::new(), Some(Level::Unknown)),
            ]
        );
    }

    #[test]
    fn whose_notice_was_superseded_tells_it_when_critical_comes_back() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_critical).for_seconds(65, memory_high);
        watched.heaviest_answered();
        assert_eq!(watched.app.pressure_shown(), Some((Resource::Memory, Level::High)));
        assert!(watched.app.messages.toast.is_none());
        let levels: Vec<_> = watched.told().into_iter().map(|told| told.3).collect();
        assert_eq!(levels, [Some(Level::Critical), Some(Level::High)]);

        watched.for_seconds(25, memory_critical);
        watched.heaviest_answered();

        let toast = watched.app.messages.toast.take().expect("a toast");
        assert_eq!(toast.message, CRITICAL);
        assert_eq!(watched.app.outbox.take_notifications().len(), 1);
        assert_eq!(watched.told().len(), 1);

        watched.for_seconds(65, memory_high).for_seconds(25, memory_critical);
        assert!(watched.app.messages.toast.is_none());
        assert_eq!(watched.app.outbox.take_notifications(), Vec::new());
    }
}

mod events {
    use super::*;

    #[test]
    fn say_each_change_but_not_the_first_reading() {
        let mut watched = Watched::empty();
        assert_eq!(watched.told(), Vec::new());

        watched.for_seconds(25, memory_high);
        let high = watched.told();
        watched.for_seconds(65, at_rest);
        let normal = watched.told();

        let said = |text: &str, level| vec![(text.to_string(), Vec::new(), Some(Resource::Memory), Some(level))];
        assert_eq!(high, said("memory is high on this computer", Level::High));
        assert_eq!(normal, said("memory is back to normal on this computer", Level::Normal));
    }

    #[test]
    fn say_when_a_level_can_no_longer_be_read() {
        let mut watched = Watched::empty();
        watched.for_seconds(25, memory_high);
        watched.told();

        watched.for_seconds(5, unread);

        let told = watched.told();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(
            (told[0].0.as_str(), told[0].3),
            ("memory can no longer be read on this computer", Some(Level::Unknown))
        );
    }
}

mod machines {
    use super::*;

    #[test]
    fn answers_this_computer_s_levels() {
        let (mut app, _rx) = empty_app();
        app.watch_pressure(Instant::now());

        assert_eq!(machines_here(&mut app), serde_json::json!({ "memory": "normal", "cpu": "normal" }));
    }

    #[test]
    fn says_unknown_when_nothing_can_be_read() {
        let (mut app, _rx) = empty_app();
        app.machines.pressure.read = unread;
        app.watch_pressure(Instant::now());

        assert_eq!(machines_here(&mut app), serde_json::json!({ "memory": "unknown", "cpu": "unknown" }));
    }
}
