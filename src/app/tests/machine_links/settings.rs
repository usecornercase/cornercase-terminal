use ratatui::style::Color;

use super::*;
use crate::app::machine_form::CHANGED;
use crate::machines::Status;
use crate::machines::form::{ADD, BACK, Field, Form};
use crate::settings::{Page, Row};

const WIDE: Rect = Rect { x: 0, y: 0, width: 144, height: 42 };
const NARROW: Rect = Rect { x: 0, y: 0, width: 80, height: 24 };
const VERSION_ROOM: usize = 12;
const HERE_FREE: &str = " · 6 GB free of 16 GB";

impl Rig {
    fn machines_page(&mut self) {
        from_more(&mut self.app, "settings");
        let tabs = ui::settings_tabs(ui::settings_area(AREA), &Page::ALL.map(Page::name));
        click(&mut self.app, tabs[Page::Machines.index()].as_position());
    }

    fn page(&self) -> &Settings {
        let Some(Overlay::Settings(s)) = &self.app.overlay else { panic!("the settings are not open") };
        s
    }

    fn row_at(&self, row: &Row) -> Rect {
        let s = self.page();
        let rows = s.rows();
        let i = rows.iter().position(|r| r == row).expect("the row is there");
        let sections: Vec<&str> = rows.iter().map(Row::section).collect();
        ui::settings_row(AREA, &sections, s.cursor, i)
    }

    fn click_row(&mut self, row: &Row) {
        let pos = self.row_at(row).as_position();
        click(&mut self.app, pos);
    }

    fn selected(&self) -> Row {
        self.page().rows()[self.page().cursor].clone()
    }

    fn form(&self) -> &Form {
        let Some(Overlay::Machine(form)) = &self.app.overlay else { panic!("the machine form is not open") };
        form
    }

    fn click_field(&mut self, field: Field) {
        click(&mut self.app, ui::machine_form::text(AREA, field).as_position());
    }

    fn press_button(&mut self, label: &str) {
        let labels = self.form().buttons();
        click_button(&mut self.app, AREA, &labels, &ui::machine_form::buttons(AREA, &labels), label);
    }

    fn shown(&mut self, area: Rect) -> String {
        let room = VERSION_ROOM.saturating_sub(version::CURRENT.len());
        let drawn = format!("{}{HERE_FREE}{}", version::CURRENT, " ".repeat(room));
        let hidden = format!("{:<VERSION_ROOM$}{HERE_FREE}", "<version>");
        render(&mut self.app, area).backend().to_string().replace(&drawn, &hidden)
    }
}

fn on_the_page(machines: Vec<Machine>) -> Rig {
    let mut rig = Rig::new(machines, There::Missing);
    rig.machines_page();
    rig
}

fn status(state: State) -> Status {
    let version = matches!(state, State::Linked | State::Older).then(|| "0.12.200".to_string());
    Status { state, server_version: version.clone(), version, ..Status::default() }
}

fn every_state() -> Rig {
    let machines = vec![
        machine("vps", "miguel@vps.example.com"),
        Machine { icon: "▣".into(), folder: "/srv/code".into(), ..machine("mini", "mac-mini.local") },
        Machine { icon: "◫".into(), ..machine("pi", "pi.lan") },
        machine("new", "new.lan"),
        machine("my vps", "box.lan"),
        Machine { shown: false, ..machine("devbox", "devbox.lan") },
    ];
    let mut rig = Rig::new(machines, There::Missing);
    let states = [State::Linked, State::Unreachable, State::Older, State::Connecting];
    for (at, state) in states.into_iter().enumerate() {
        rig.app.machines.set_status(at, status(state));
    }
    rig.machines_page();
    rig
}

mod the_page {
    use super::*;

    #[test]
    fn is_the_last_tab_and_lists_this_computer_first() {
        let rig = on_the_page(vec![machine("vps", "vps.lan")]);

        assert_eq!(
            (rig.page().page, rig.page().rows()),
            (
                Page::Machines,
                vec![
                    Row::Here,
                    Row::Machine(0),
                    Row::AddMachine,
                    Row::DefaultMemory,
                    Row::HeavyMemory,
                    Row::HeavyPriority,
                    Row::HeavyFlows
                ]
            )
        );
    }

    #[test]
    fn is_drawn_with_each_state_at_the_settings_full_size() {
        insta::assert_snapshot!(every_state().shown(WIDE));
    }

    #[test]
    fn is_drawn_with_each_state_on_a_narrow_window() {
        insta::assert_snapshot!(every_state().shown(NARROW));
    }

    #[rstest::rstest]
    #[case::narrow(NARROW)]
    #[case::wide(WIDE)]
    fn shows_the_name_typed_for_this_computer(#[case] area: Rect) {
        let mut rig = on_the_page(Vec::new());
        rig.app.config.computer_name = String::new();
        rig.click_row(&Row::Here);
        assert!(rig.page().edit.is_some(), "a click on the row opens its field");
        for c in "abcdefghijabcdefghij".chars() {
            send_key(&mut rig.app, KeyCode::Char(c), KeyModifiers::NONE);
        }

        let shown = render(&mut rig.app, area).backend().to_string();

        assert!(shown.contains("name of this computer (empty is its host name):"), "{shown}");
        assert!(shown.contains("abcdefghijabcdefghij"), "{shown}");
    }

    #[test]
    fn colours_each_mark_by_its_state() {
        let mut rig = every_state();
        let t = render(&mut rig.app, AREA);
        let colour = |row: &Row| {
            let r = rig.row_at(row);
            t.backend().buffer()[(r.x + 2, r.y)].fg
        };

        let marks = [Row::Machine(0), Row::Machine(1), Row::Machine(2)].map(|row| colour(&row));
        assert_eq!(marks, [Color::Green, ui::muted(rig.app.themes.host()), Color::Yellow]);
    }

    #[test]
    fn shows_the_selected_machine_s_reason_on_the_hint_line() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Unreachable);
        rig.machines_page();

        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);

        assert!(rig.shown(AREA).contains("cornercase was not found on vps: install it there"));
    }

    #[test]
    fn follows_the_links_while_it_is_open() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        assert_eq!(rig.page().machine_info(0).map(|info| info.state), Some(State::Connecting));

        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Unreachable);
        rig.refresh(Duration::from_millis(500));

        assert_eq!(rig.page().machine_info(0).map(|info| info.state), Some(State::Unreachable));
    }

    #[test]
    fn keeps_the_selected_row_when_a_machine_above_turns_older() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(rig.selected(), Row::AddMachine);

        rig.app.machines.set_status(0, status(State::Older));
        rig.refresh(Duration::from_millis(500));

        assert_eq!((rig.page().rows().len(), rig.selected()), (8, Row::AddMachine));
    }

    #[test]
    fn keeps_the_selected_machine_when_one_above_is_removed_outside() {
        let three = vec![machine("vps", "vps.lan"), machine("pi", "pi.lan"), machine("mini", "mini.local")];
        let mut rig = on_the_page(three);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(rig.selected(), Row::Machine(1));

        rig.edit(vec![machine("pi", "pi.lan"), machine("mini", "mini.local")], Duration::from_secs(2));

        assert_eq!(rig.selected(), Row::Machine(0));
    }

    #[test]
    fn keeps_add_machine_selected_when_a_machine_is_added_outside() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(rig.selected(), Row::AddMachine);

        rig.edit(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")], Duration::from_secs(2));

        assert_eq!(rig.selected(), Row::AddMachine);
    }

    #[test]
    fn goes_to_this_computer_when_the_selected_machine_is_removed_outside() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")]);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(rig.selected(), Row::Machine(1));

        rig.edit(vec![machine("vps", "vps.lan")], Duration::from_secs(2));

        assert_eq!(rig.selected(), Row::Here);
    }

    #[test]
    fn keeps_the_second_of_two_entries_written_alike() {
        let twins = vec![machine("vps", "vps.lan"), machine("vps", "vps.lan")];
        let mut rig = on_the_page(twins.clone());
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(rig.selected(), Row::Machine(1));

        write_config(rig.dir.path(), &Config { machines: twins, sidebar: "tree".into(), ..Config::default() });
        rig.refresh(Duration::from_secs(2));

        assert_eq!(rig.selected(), Row::Machine(1));
    }

    #[test]
    fn keeps_a_machine_s_state_in_its_row_when_its_folder_is_wide() {
        let wide = Machine { folder: "~/项目/客户端/前端".into(), ..machine("vps", "miguel@vps.example.com") };
        let mut rig = on_the_page(vec![wide]);
        rig.app.machines.set_status(0, status(State::Linked));
        rig.refresh(Duration::from_millis(500));

        let shown = rig.shown(NARROW);

        let row = shown.lines().find(|line| line.contains("vps")).expect("the machine's row");
        assert!(row.contains("linked · 0.12.200  ✓"), "{row}");
    }

    #[test]
    fn shows_a_machine_added_outside() {
        let mut rig = on_the_page(Vec::new());

        rig.edit(vec![machine("vps", "vps.lan")], Duration::from_secs(2));

        let heavy = [Row::HeavyMemory, Row::HeavyPriority, Row::HeavyFlows];
        let rows: Vec<Row> =
            [Row::Here, Row::Machine(0), Row::AddMachine, Row::DefaultMemory].into_iter().chain(heavy).collect();
        assert_eq!(rig.page().rows(), rows);
    }

    #[test]
    fn this_computer_does_nothing_on_enter() {
        let mut rig = on_the_page(Vec::new());

        send_key(&mut rig.app, KeyCode::Enter, KeyModifiers::NONE);

        assert_eq!((rig.selected(), rig.page().notice.clone()), (Row::Here, None));
    }
}

mod the_form {
    use super::*;

    #[test]
    fn add_opens_it_with_the_server_icon_and_the_code_folder() {
        let mut rig = on_the_page(Vec::new());

        rig.click_row(&Row::AddMachine);

        let form = rig.form();
        assert_eq!(
            (form.title().as_str(), form.icon.label(), form.folder.text().as_str()),
            ("Settings › Machines › new machine", Some("☁ server"), "~/code")
        );
        insta::assert_snapshot!(rig.shown(WIDE));
    }

    #[test]
    fn saves_what_was_typed_and_goes_back_to_the_machines() {
        let mut rig = on_the_page(Vec::new());
        rig.click_row(&Row::AddMachine);

        type_text(&mut rig.app, "vps");
        rig.click_field(Field::Destination);
        type_text(&mut rig.app, "me@vps.lan");
        rig.press_button(ADD);

        let added = Machine {
            name: "vps".into(),
            icon: "☁".into(),
            destination: "me@vps.lan".into(),
            folder: "~/code".into(),
            ..Machine::default()
        };
        assert_eq!(rig.saved(), [added]);
        assert_eq!((rig.selected(), rig.page().notice.as_deref()), (Row::Machine(0), Some("vps added")));
    }

    #[test]
    fn a_click_on_a_machine_opens_it_filled_in_and_enter_saves_it() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")]);
        rig.click_row(&Row::Machine(1));
        assert_eq!(rig.form().title(), "Settings › Machines › pi");

        rig.click_field(Field::Icon);
        let list = ui::machine_form::list(AREA, rig.form()).expect("the icons are listed");
        click(&mut rig.app, Position::new(list.x + 2, list.y + 3));
        rig.click_field(Field::Name);
        send_key(&mut rig.app, KeyCode::End, KeyModifiers::NONE);
        type_text(&mut rig.app, "2");
        send_key(&mut rig.app, KeyCode::Enter, KeyModifiers::NONE);

        let edited = Machine { name: "pi2".into(), icon: "▣".into(), ..machine("pi", "pi.lan") };
        assert_eq!(rig.saved(), [machine("vps", "vps.lan"), edited]);
        assert_eq!((rig.selected(), rig.page().notice.as_deref()), (Row::Machine(1), Some("pi2 saved")));
    }

    #[test]
    fn saves_the_machine_it_opened_after_an_edit_outside_that_was_not_read_yet() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")]);
        rig.click_row(&Row::Machine(0));
        let outside = vec![machine("mini", "mini.local"), machine("vps", "vps.lan"), machine("pi", "pi.lan")];
        write_config(rig.dir.path(), &Config { machines: outside, ..Config::default() });

        rig.click_field(Field::Name);
        send_key(&mut rig.app, KeyCode::End, KeyModifiers::NONE);
        type_text(&mut rig.app, "2");
        send_key(&mut rig.app, KeyCode::Enter, KeyModifiers::NONE);

        let renamed = Machine { name: "vps2".into(), ..machine("vps", "vps.lan") };
        assert_eq!(rig.saved(), [machine("mini", "mini.local"), renamed, machine("pi", "pi.lan")]);
    }

    #[test]
    fn refuses_a_machine_changed_outside_since_it_opened() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        rig.click_row(&Row::Machine(0));
        let outside = vec![machine("vps", "vps.example.com")];
        write_config(rig.dir.path(), &Config { machines: outside.clone(), ..Config::default() });

        rig.click_field(Field::Name);
        send_key(&mut rig.app, KeyCode::End, KeyModifiers::NONE);
        type_text(&mut rig.app, "2");
        send_key(&mut rig.app, KeyCode::Enter, KeyModifiers::NONE);

        assert_eq!(rig.saved(), outside);
        assert_eq!(rig.form().notice.as_deref(), Some(CHANGED));
    }

    #[test]
    fn enter_on_a_machine_opens_it_too() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);

        send_key(&mut rig.app, KeyCode::Down, KeyModifiers::NONE);
        send_key(&mut rig.app, KeyCode::Enter, KeyModifiers::NONE);

        assert_eq!(rig.form().title(), "Settings › Machines › vps");
    }

    #[test]
    fn back_returns_to_the_machine_with_nothing_written() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        rig.click_row(&Row::Machine(0));
        type_text(&mut rig.app, "zzz");

        rig.press_button(BACK);

        assert_eq!((rig.page().page, rig.selected()), (Page::Machines, Row::Machine(0)));
        assert_eq!(rig.saved(), [machine("vps", "vps.lan")]);
    }

    #[test]
    fn a_refusal_is_said_under_its_field_and_writes_nothing() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        rig.click_row(&Row::AddMachine);
        type_text(&mut rig.app, "pi");
        rig.click_field(Field::Destination);
        type_text(&mut rig.app, "vps.lan");

        rig.press_button(ADD);

        assert_eq!(rig.form().error(Field::Destination), Some("the machine `vps` already uses this destination"));
        assert_eq!(rig.saved(), [machine("vps", "vps.lan")]);
        insta::assert_snapshot!(rig.shown(WIDE));
    }

    #[test]
    fn a_refusal_on_a_short_window_is_said_in_the_hint_row() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        rig.click_row(&Row::AddMachine);
        type_text(&mut rig.app, "pi");
        rig.click_field(Field::Destination);
        type_text(&mut rig.app, "vps.lan");

        rig.press_button(ADD);

        let drawn = rig.shown(Rect { x: 0, y: 0, width: 120, height: 18 });
        assert!(drawn.contains("the machine `vps` already uses this destination"), "{drawn}");
    }

    #[test]
    fn keeps_every_field_on_a_short_window() {
        let short = Rect { x: 0, y: 0, width: 80, height: 18 };

        let fields = Field::ALL.map(|field| ui::machine_form::field(short, field));

        assert!(fields.iter().all(|field| field.height == 1), "{fields:?}");
        assert!(fields.windows(2).all(|pair| pair[0].y < pair[1].y), "{fields:?}");
    }

    #[test]
    fn the_box_is_drawn_ticked_and_unticked() {
        let mut rig = on_the_page(Vec::new());
        rig.click_row(&Row::AddMachine);
        let ticked = rig.shown(WIDE);

        rig.click_field(Field::Shown);

        assert!(ticked.contains("[x] show its work here") && !rig.form().shown);
        insta::assert_snapshot!(rig.shown(WIDE));
    }

    #[test]
    fn saving_keeps_what_the_box_and_the_command_say() {
        let mut rig = on_the_page(Vec::new());
        rig.click_row(&Row::AddMachine);
        rig.click_field(Field::Name);
        type_text(&mut rig.app, "vps");
        rig.click_field(Field::Destination);
        type_text(&mut rig.app, "me@vps.lan");
        rig.click_field(Field::Command);
        type_text(&mut rig.app, "~/bin/cc");
        rig.click_field(Field::Shown);

        rig.press_button(ADD);

        let saved = rig.saved();
        assert_eq!((saved[0].command.as_deref(), saved[0].shown, saved[0].unreached), (Some("~/bin/cc"), false, false));
    }

    #[test]
    fn its_icons_open_below_their_field() {
        let mut rig = on_the_page(Vec::new());
        rig.click_row(&Row::AddMachine);

        rig.click_field(Field::Icon);

        assert!(rig.form().icon.is_open());
        insta::assert_snapshot!(rig.shown(WIDE));
    }
}

mod removing {
    use super::*;

    fn cross(rig: &Rig, row: &Row) -> Position {
        ui::settings_remove(rig.row_at(row)).as_position()
    }

    #[test]
    fn a_machine_s_cross_removes_it_at_once_and_says_its_server_keeps_running() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")]);

        let at = cross(&rig, &Row::Machine(0));
        click(&mut rig.app, at);

        assert_eq!(rig.saved(), [machine("pi", "pi.lan")]);
        assert_eq!(rig.page().notice.as_deref(), Some("vps removed: its server keeps running there"));
    }

    #[test]
    fn of_a_machine_changed_outside_removes_nothing_and_says_so() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        let outside = vec![Machine { icon: "▣".into(), ..machine("vps", "vps.lan") }];
        write_config(rig.dir.path(), &Config { machines: outside.clone(), ..Config::default() });

        let at = cross(&rig, &Row::Machine(0));
        click(&mut rig.app, at);

        assert_eq!(rig.saved(), outside);
        assert_eq!(rig.page().notice.as_deref(), Some("vps changed outside the settings: nothing was removed"));
    }

    #[test]
    fn keeps_what_changed_outside_in_another_key() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        let outside = Config { machines: vec![machine("vps", "vps.lan")], sidebar: "tree".into(), ..Config::default() };
        write_config(rig.dir.path(), &outside);

        let at = cross(&rig, &Row::Machine(0));
        click(&mut rig.app, at);

        let read = config::load(&rig.dir.path().join("config.json"));
        assert_eq!((read.machines, read.sidebar.as_str()), (Vec::new(), "tree"));
    }
}

mod hiding {
    use super::*;

    fn toggle(rig: &mut Rig, row: &Row) {
        let at = ui::settings_toggle(rig.row_at(row)).as_position();
        click(&mut rig.app, at);
    }

    #[test]
    fn a_shown_machine_s_toggle_hides_it_ends_its_link_and_opens_no_form() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        assert_eq!(rig.links().len(), 1);

        toggle(&mut rig, &Row::Machine(0));

        assert_eq!(rig.saved(), [Machine { shown: false, ..machine("vps", "vps.lan") }]);
        assert_eq!(rig.page().notice.as_deref(), Some("vps hidden: its server keeps running there"));
        assert_eq!((rig.links(), rig.selected()), (Vec::<u64>::new(), Row::Machine(0)));
        wait_until("its link ends", || rig.seen("end vps.lan") == 1);
    }

    #[test]
    fn a_second_click_shows_it_and_links_it_again() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        toggle(&mut rig, &Row::Machine(0));

        toggle(&mut rig, &Row::Machine(0));

        assert_eq!(rig.saved(), [machine("vps", "vps.lan")]);
        assert_eq!(rig.page().notice.as_deref(), Some("vps shown here"));
        assert_eq!((rig.links().len(), rig.seen("start vps.lan")), (1, 2));
    }

    #[test]
    fn of_a_machine_removed_outside_writes_nothing_and_says_so() {
        let mut rig = on_the_page(vec![machine("vps", "vps.lan")]);
        let at = ui::settings_toggle(rig.row_at(&Row::Machine(0))).as_position();
        write_config(rig.dir.path(), &Config { machines: vec![machine("pi", "pi.lan")], ..Config::default() });

        click(&mut rig.app, at);

        assert_eq!(rig.saved(), [machine("pi", "pi.lan")]);
        assert_eq!(rig.page().notice.as_deref(), Some("vps is no longer on the list"));
    }

    #[test]
    fn a_click_there_on_a_row_with_a_problem_opens_the_form() {
        let mut rig = on_the_page(vec![machine("my vps", "vps.lan")]);

        toggle(&mut rig, &Row::Machine(0));

        assert!(matches!(rig.app.overlay, Some(Overlay::Machine(_))));
        assert_eq!(rig.saved(), [machine("my vps", "vps.lan")]);
    }
}

mod updating {
    use super::*;

    #[test]
    fn the_row_under_an_older_machine_runs_it_once_at_a_time() {
        let mut rig = Rig::new(vec![machine("pi", "pi.lan")], There::Older);
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Older);
        let (go, asked) = rig.gated_updates();
        rig.machines_page();

        rig.click_row(&Row::UpdateMachine(0));
        assert!(rig.page().machine_info(0).is_some_and(|info| info.updating));
        rig.click_row(&Row::UpdateMachine(0));
        go.send(()).expect("let the update finish");

        rig.until("the update ends", |app| !app.machines.held()[0].status.updating);
        assert_eq!(*asked.lock(), ["pi.lan"]);
    }

    #[test]
    fn right_after_a_destination_edit_never_reaches_the_old_one() {
        let mut rig = Rig::new(vec![machine("pi", "pi.lan")], There::Older);
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Older);
        let (_go, _asked) = rig.gated_updates();
        rig.app.change_config(|config| config.machines[0].destination = "new.lan".into()).expect("edited");

        rig.app.machine_row_action(&crate::settings::Action::UpdateMachine(0));

        assert!(rig.app.machines.held().iter().all(|held| !held.status.updating && held.destination == "new.lan"));
    }
}
