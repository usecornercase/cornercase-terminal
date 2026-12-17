use rstest::rstest;
use serde_json::{Value, json};

use super::*;
use crate::control::{Report, TunnelInfo, WorkspaceInfo};
use crate::machines::State;
use crate::pressure::{Level, PressureInfo};
use crate::test_util::fixture;

fn answer() -> MachineList {
    MachineList {
        here: ThisComputer {
            icon: "▭".into(),
            name: "mac".into(),
            version: "0.12.225".into(),
            memory: None,
            pressure: PressureInfo { memory: Level::High, cpu: Level::Normal },
        },
        machines: vec![
            Info {
                name: "vps".into(),
                icon: "☁".into(),
                destination: "miguel@vps.example.com".into(),
                folder: "~/code".into(),
                shown: true,
                command: None,
                state: State::Linked,
                version: Some("0.12.225".into()),
                server_version: Some("0.12.225".into()),
                seen: Some("2026-10-29T10:00:00.000Z".into()),
                retry_at: None,
                error: None,
                updating: false,
                problem: None,
                memory: None,
                pressure: Some(PressureInfo { memory: Level::Normal, cpu: Level::Critical }),
            },
            Info {
                name: "pi".into(),
                icon: "◫".into(),
                destination: "pi.lan".into(),
                folder: "~/code".into(),
                shown: true,
                state: State::Unreachable,
                retry_at: Some("2026-10-29T10:00:04.250Z".into()),
                error: Some("ssh: connect to host pi.lan port 22: Connection refused".into()),
                ..Info::default()
            },
        ],
    }
}

mod the_request {
    use super::*;

    #[rstest]
    #[case::list(json!({"action": "list"}), Machines::List)]
    #[case::remove(json!({"action": "remove", "entry": "vps"}), Machines::Remove("vps".into()))]
    #[case::update(json!({"action": "update", "entry": "vps"}), Machines::Update("vps".into()))]
    #[case::retry_every_machine(json!({"action": "retry"}), Machines::Retry(None))]
    #[case::retry_one(json!({"action": "retry", "entry": "vps"}), Machines::Retry(Some("vps".into())))]
    #[case::hide_one(json!({"action": "hide", "entry": "vps"}), Machines::Hide(Some("vps".into())))]
    #[case::hide_every_machine(json!({"action": "hide", "entry": null}), Machines::Hide(None))]
    #[case::hide_without_an_entry(json!({"action": "hide"}), Machines::Hide(None))]
    #[case::show_one(json!({"action": "show", "entry": "vps"}), Machines::Show(Some("vps".into())))]
    #[case::show_every_machine(json!({"action": "show", "entry": null}), Machines::Show(None))]
    #[case::show_without_an_entry(json!({"action": "show"}), Machines::Show(None))]
    fn is_tagged_by_its_action(#[case] sent: Value, #[case] read: Machines) {
        assert_eq!(serde_json::from_value::<Machines>(sent).expect("a request"), read);
    }

    #[test]
    fn set_takes_the_name_and_whatever_changes() {
        let wire = json!({"action": "set", "entry": {"name": "vps", "new_name": "box", "folder": "/srv"}});
        let expected = MachineSet {
            name: "vps".into(),
            new_name: Some("box".into()),
            folder: Some("/srv".into()),
            ..MachineSet::default()
        };
        assert_eq!(serde_json::from_value::<Machines>(wire).expect("a request"), Machines::Set(expected));
    }

    #[rstest]
    #[case::hide_one(Machines::Hide(Some("vps".into())), json!({"action": "hide", "entry": "vps"}))]
    #[case::show_every_machine(Machines::Show(None), json!({"action": "show", "entry": null}))]
    fn hide_and_show_are_written_with_their_entry(#[case] request: Machines, #[case] wire: Value) {
        assert_eq!(serde_json::to_value(request).expect("json"), wire);
    }

    #[rstest]
    #[case::hide_one(Machines::Hide(Some("vps".into())), vec![("action", "hide"), ("name", "vps")])]
    #[case::show_every_machine(Machines::Show(None), vec![("action", "show")])]
    fn hide_and_show_log_their_action_and_name(#[case] request: Machines, #[case] logged: Vec<(&str, &str)>) {
        let mut fields = Fields(Vec::new());
        request.fields(&mut fields);
        let logged: Vec<_> = logged.into_iter().map(|(key, value)| (key, value.to_string())).collect();
        assert_eq!(fields.0, logged);
    }

    #[test]
    fn an_action_this_server_does_not_know_is_not_read() {
        assert!(serde_json::from_value::<Machines>(json!({"action": "restart", "entry": "vps"})).is_err());
    }

    #[test]
    fn its_fields_name_the_machine_and_never_the_destination() {
        let mut fields = Fields(Vec::new());
        let set = MachineSet {
            name: "vps".into(),
            destination: Some("miguel@vps.example.com".into()),
            ..MachineSet::default()
        };
        Machines::Set(set).fields(&mut fields);
        assert_eq!(
            fields.0,
            vec![("action", "set".to_string()), ("name", "vps".to_string()), ("destination", "true".to_string())]
        );
    }
}

mod focusing {
    use super::*;
    use crate::control::{Command, Request};

    #[rstest]
    #[case::a_workspace(json!({"workspace": 4}), Item::Workspace(4))]
    #[case::a_tab(json!({"tab": 41}), Item::Tab(41))]
    fn names_the_machine_and_its_item(#[case] item: Value, #[case] read: Item) {
        let sent = json!({"command": "focus-machine", "args": {"machine": "vps", "item": item}});

        let request: Request = serde_json::from_value(sent).expect("a request");

        assert_eq!(
            request.command,
            Command::FocusMachine(FocusMachine { machine: "vps".into(), item: read, machine_boot: None })
        );
        assert_eq!(request.command.name(), "focus-machine");
    }

    #[rstest]
    #[case::with_it(json!({"machine": "vps", "item": {"workspace": 4}, "machine_boot": "vps-1"}), Some("vps-1"))]
    #[case::without_it(json!({"machine": "vps", "item": {"workspace": 4}}), None)]
    fn reads_the_boot_it_was_aimed_at_when_it_has_one(#[case] args: Value, #[case] boot: Option<&str>) {
        let sent = json!({"command": "focus-machine", "args": args});

        let request: Request = serde_json::from_value(sent).expect("a request");

        let Command::FocusMachine(focus) = request.command else { panic!("a focus-machine") };
        assert_eq!(focus.machine_boot.as_deref(), boot);
    }

    #[test]
    fn a_request_without_its_item_is_malformed() {
        let sent = json!({"command": "focus-machine", "args": {"machine": "vps"}});

        assert!(serde_json::from_value::<Request>(sent).is_err());
    }

    #[test]
    fn its_fields_name_the_machine_and_the_item() {
        let focus =
            Command::FocusMachine(FocusMachine { machine: "vps".into(), item: Item::Tab(41), machine_boot: None });

        assert_eq!(focus.fields(), [("machine", "vps".to_string()), ("item", "tab-41".to_string())]);
    }
}

mod a_set {
    use super::*;
    use crate::control::Command;

    #[test]
    fn round_trips_with_its_command_and_shown() {
        let set = MachineSet {
            name: "vps".into(),
            command: Some("~/bin/cc".into()),
            shown: Some(false),
            ..MachineSet::default()
        };

        let text = serde_json::to_string(&Machines::Set(set.clone())).expect("json");

        assert!(text.contains(r#""command":"~/bin/cc""#) && text.contains(r#""shown":false"#), "{text}");
        assert_eq!(serde_json::from_str::<Machines>(&text).expect("a request"), Machines::Set(set));
    }

    #[test]
    fn writes_both_keys_even_when_they_are_not_given() {
        let text = serde_json::to_string(&MachineSet::default()).expect("json");

        assert!(text.contains(r#""command":null"#) && text.contains(r#""shown":null"#), "{text}");
    }

    #[test]
    fn names_shown_in_its_fields_only_when_given() {
        let given = Command::Machines(Machines::Set(MachineSet { shown: Some(false), ..MachineSet::default() }));
        let not = Command::Machines(Machines::Set(MachineSet::default()));

        assert!(given.fields().contains(&("shown", "false".to_string())));
        assert!(!not.fields().iter().any(|(key, _)| *key == "shown"));
    }

    #[test]
    fn a_row_that_is_not_shown_writes_it_and_one_that_is_does_not() {
        let hidden = Info { shown: false, command: Some("cc".into()), ..Info::default() };
        let text = serde_json::to_string(&hidden).expect("json");

        assert!(text.contains(r#""shown":false"#) && text.contains(r#""command":"cc""#), "{text}");
        assert!(!serde_json::to_string(&answer()).expect("json").contains("shown"));
    }
}

mod the_answer {
    use super::*;

    #[test]
    fn is_written_as_its_fixture() {
        let written = serde_json::to_string_pretty(&answer()).expect("json");
        assert_eq!(written, fixture!("control/machines/answer.json").trim_end());
    }

    #[test]
    fn its_fixture_reads_back() {
        let read: MachineList = serde_json::from_str(fixture!("control/machines/answer.json")).expect("an answer");
        assert_eq!(read, answer());
    }

    #[test]
    fn an_older_server_without_levels_reads_as_unknown() {
        let read: MachineList = serde_json::from_str(r#"{"here": {"icon": "▭", "version": "0.14.25"}}"#).expect("json");
        assert_eq!(read.here.pressure, PressureInfo { memory: Level::Unknown, cpu: Level::Unknown });
    }

    #[test]
    fn a_newer_server_may_add_keys() {
        let text = r#"{"here": {"icon": "▭", "version": "9.0.0", "os": "linux"}, "machines": [{"name": "vps", "later": 1}], "more": true}"#;
        let read: MachineList = serde_json::from_str(text).expect("an answer");
        assert_eq!((read.here.version.as_str(), read.machines[0].name.as_str()), ("9.0.0", "vps"));
    }
}

mod in_status {
    use super::*;

    fn project(id: u64, name: &str, paired: Option<u64>, repo: Option<&str>) -> ProjectInfo {
        let workspace = WorkspaceInfo {
            id: id + 1,
            name: "main".into(),
            path: format!("/home/ana/{name}").into(),
            machine: Some("vps".into()),
            ..WorkspaceInfo::default()
        };
        ProjectInfo {
            id,
            name: name.into(),
            path: format!("/home/ana/{name}").into(),
            workspaces: vec![workspace],
            repo: repo.map(str::to_string),
            machine: Some("vps".into()),
            paired: Some(paired),
            ..ProjectInfo::default()
        }
    }

    fn machines() -> Vec<MachineSeen> {
        let linked = MachineSeen {
            name: "vps".into(),
            icon: "☁".into(),
            state: State::Linked,
            seen: Some("2026-10-29T10:00:00.000Z".into()),
            retry_at: None,
            boot: "4242-1760600000".into(),
            projects: vec![
                project(1, "web-shop", Some(7), Some("github.com/acme/web-shop")),
                project(3, "blog", None, None),
            ],
            tunnels: vec![TunnelInfo {
                port: 5173,
                local: Some(5174),
                state: "up".into(),
                error: None,
                holder: 9,
                kind: "hold".into(),
                direction: None,
            }],
        };
        let fallen = MachineSeen {
            name: "pi".into(),
            icon: "◫".into(),
            state: State::Unreachable,
            seen: Some("2026-10-29T09:58:00.000Z".into()),
            retry_at: Some("2026-10-29T10:00:04.250Z".into()),
            boot: "77-1760500000".into(),
            projects: Vec::new(),
            tunnels: Vec::new(),
        };
        vec![linked, fallen]
    }

    fn shown() -> ShownRemote {
        ShownRemote {
            machine: "vps".into(),
            boot: "4242-1760600000".into(),
            project: 1,
            workspace: 2,
            tab: Some(5),
            path: "/home/ana/web-shop".into(),
            stream: Some(StreamState::Live),
        }
    }

    #[derive(Serialize)]
    struct InStatus {
        machines: Vec<MachineSeen>,
        shown_remote: ShownRemote,
    }

    #[test]
    fn the_machines_and_what_is_shown_there_are_written_as_their_fixture() {
        let written = InStatus { machines: machines(), shown_remote: shown() };
        let written = serde_json::to_string_pretty(&written).expect("json");
        assert_eq!(written, fixture!("control/machines/status.json").trim_end());
    }

    #[test]
    fn their_fixture_reads_back_into_a_report() {
        let read: Report = serde_json::from_str(fixture!("control/machines/status.json")).expect("a report");
        assert_eq!((read.machines, read.shown_remote), (machines(), Some(shown())));
    }

    #[test]
    fn a_report_without_machines_has_none_of_their_keys() {
        let project = ProjectInfo { workspaces: vec![WorkspaceInfo::default()], ..ProjectInfo::default() };
        let written = serde_json::to_value(Report { projects: vec![project], ..Report::default() }).expect("json");
        let keys = |value: &Value| value.as_object().expect("an object").keys().cloned().collect::<Vec<_>>();
        let (report, project) = (keys(&written), keys(&written["projects"][0]));
        let workspace = keys(&written["projects"][0]["workspaces"][0]);
        assert!(!report.iter().any(|key| key == "machines" || key == "shown_remote"), "{report:?}");
        assert!(!project.iter().any(|key| key == "machine" || key == "paired"), "{project:?}");
        assert!(!workspace.iter().any(|key| key == "machine"), "{workspace:?}");
    }

    #[rstest]
    #[case::paired(json!({"paired": 7}), true, Some(7))]
    #[case::unpaired(json!({"paired": null}), true, None)]
    #[case::here(json!({}), false, None)]
    fn a_project_tells_an_unpaired_one_from_one_of_its_own(
        #[case] sent: Value,
        #[case] said: bool,
        #[case] local: Option<u64>,
    ) {
        let read = serde_json::from_value::<ProjectInfo>(sent).expect("a project");
        assert_eq!((read.paired.is_some(), read.paired.flatten()), (said, local));
    }
}
