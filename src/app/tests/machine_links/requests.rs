use rstest::rstest;
use serde_json::{Value, json};

use super::*;
use crate::app::Streamed;
use crate::control::{MachineList, Response};

const CLIENT: u64 = 7;

fn sent(app: &mut App, args: &Value) {
    let text = json!({"contract": 1, "command": "machines", "args": args}).to_string();
    app.request(CLIENT, &text, Some(AREA), Instant::now());
}

fn reply(text: &str) -> std::result::Result<MachineList, (String, String)> {
    replied(text).map(|ok| serde_json::from_value(ok).expect("a machine list"))
}

impl Rig {
    fn ask(&mut self, args: &Value) -> std::result::Result<MachineList, (String, String)> {
        sent(&mut self.app, args);
        let answers = self.app.take_answers();
        assert_eq!(answers.len(), 1, "an answer at once");
        reply(&answers[0].1)
    }

    fn ask_later(&mut self, args: &Value) -> std::result::Result<MachineList, (String, String)> {
        sent(&mut self.app, args);
        assert_eq!(self.app.take_answers(), [], "no answer before the job ends");
        self.answered()
    }

    fn answered(&mut self) -> std::result::Result<MachineList, (String, String)> {
        let mut answer = None;
        let (app, rx) = (&mut self.app, &self.rx);
        wait_until("the request is answered", || {
            drain(app, rx);
            answer = app.take_answers().pop().map(|(_, text)| text);
            answer.is_some()
        });
        reply(&answer.expect("an answer"))
    }

    fn listed(&mut self) -> MachineList {
        self.ask(&json!({"action": "list"})).expect("the list")
    }
}

fn refused(code: &str, message: &str) -> std::result::Result<MachineList, (String, String)> {
    Err((code.into(), message.into()))
}

mod list {
    use super::*;

    #[test]
    fn names_this_computer_then_each_machine_in_the_file_s_order() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("my vps", "box.lan")], There::Missing);

        let list = rig.listed();

        assert_eq!((list.here.icon.as_str(), list.here.version.as_str()), ("▭", version::CURRENT));
        let rows: Vec<(&str, State, Option<&str>)> =
            list.machines.iter().map(|m| (m.name.as_str(), m.state, m.problem.as_deref())).collect();
        let problem = "use letters, digits, `.`, `_` and `-`, at most 20 characters";
        assert_eq!(rows, [("vps", State::Connecting, None), ("my vps", State::Unreachable, Some(problem))]);
    }

    #[test]
    fn names_this_computer_by_its_setting() {
        let mut rig = Rig::new(Vec::new(), There::Missing);
        assert_eq!(rig.listed().here.name, "this computer");

        rig.app.config.computer_name = "mac".into();

        assert_eq!(rig.listed().here.name, "mac");
    }

    #[test]
    fn carries_each_link_s_state_and_why() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Unreachable);

        let list = rig.listed();

        let vps = &list.machines[0];
        assert_eq!(
            (vps.state, vps.error.as_deref()),
            (State::Unreachable, Some("cornercase was not found on vps: install it there"))
        );
    }
}

mod set {
    use super::*;

    #[test]
    fn adds_a_machine_with_the_default_icon_and_folder() {
        let mut rig = Rig::new(Vec::new(), There::Missing);

        let list =
            rig.ask(&json!({"action": "set", "entry": {"name": "vps", "destination": "me@vps.lan", "create": true}}));

        let added = Machine {
            name: "vps".into(),
            icon: "☁".into(),
            destination: "me@vps.lan".into(),
            folder: "~/code".into(),
            unreached: true,
            ..Machine::default()
        };
        assert_eq!(list.expect("added").machines[0].state, State::Connecting);
        assert_eq!(rig.saved(), [added]);
    }

    #[test]
    fn a_machine_made_over_the_request_is_marked_and_takes_its_command_and_shown() {
        let mut rig = Rig::new(Vec::new(), There::Missing);

        let entry = json!({"name": "vps", "destination": "me@vps.lan", "command": " ~/bin/cc ", "shown": false});
        let list = rig.ask(&json!({"action": "set", "entry": entry})).expect("added");

        let saved = rig.saved();
        assert_eq!((saved[0].command.as_deref(), saved[0].shown, saved[0].unreached), (Some("~/bin/cc"), false, true));
        assert_eq!((list.machines[0].shown, rig.links()), (false, Vec::<u64>::new()));
    }

    #[test]
    fn an_edit_of_the_folder_keeps_the_mark_and_one_of_the_destination_sets_it() {
        let reached = machine("vps", "vps.lan");
        let mut rig = Rig::new(vec![reached], There::Missing);

        rig.ask(&json!({"action": "set", "entry": {"name": "vps", "folder": "/srv"}})).expect("edited");
        assert!(!rig.saved()[0].unreached);
        rig.ask(&json!({"action": "set", "entry": {"name": "vps", "destination": "new.lan"}})).expect("edited");
        assert!(rig.saved()[0].unreached);
        rig.ask(&json!({"action": "set", "entry": {"name": "vps", "folder": "/opt"}})).expect("edited");

        assert!(rig.saved()[0].unreached);
    }

    #[test]
    fn an_empty_command_clears_it_and_shown_turns_the_link_off() {
        let with_command = Machine { command: Some("~/bin/cc".into()), ..machine("vps", "vps.lan") };
        let mut rig = Rig::new(vec![with_command], There::Missing);
        assert_eq!(rig.links().len(), 1);

        rig.ask(&json!({"action": "set", "entry": {"name": "vps", "command": "", "shown": false}})).expect("edited");

        assert_eq!((rig.saved()[0].command.clone(), rig.saved()[0].shown), (None, false));
        rig.refresh(Duration::from_secs(2));
        assert_eq!(rig.links(), Vec::<u64>::new());
    }

    #[test]
    fn a_command_with_a_control_character_is_malformed() {
        let mut rig = Rig::new(Vec::new(), There::Missing);

        let entry = json!({"name": "vps", "destination": "vps.lan", "command": "cc\u{1b}[2J"});

        assert_eq!(
            rig.ask(&json!({"action": "set", "entry": entry})),
            refused("malformed", "a command cannot hold control or invisible characters")
        );
    }

    #[test]
    fn edits_only_what_it_was_given_and_keeps_the_order() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")], There::Missing);

        let edit =
            json!({"action": "set", "entry": {"name": "VPS", "new_name": "box", "icon": "laptop", "folder": "/srv"}});
        rig.ask(&edit).expect("edited");

        let edited =
            Machine { name: "box".into(), icon: "▭".into(), folder: "/srv".into(), ..machine("vps", "vps.lan") };
        assert_eq!(rig.saved(), [edited, machine("pi", "pi.lan")]);
    }

    #[rstest]
    #[case::a_bad_name(json!({"name": "my vps", "destination": "x.lan"}), "malformed", "use letters, digits, `.`, `_` and `-`, at most 20 characters")]
    #[case::an_option_for_ssh(json!({"name": "box", "destination": "-oProxyCommand=sh"}), "malformed", "a destination cannot start with `-`")]
    #[case::no_destination(json!({"name": "box"}), "malformed", "the destination is required")]
    #[case::a_relative_folder(json!({"name": "box", "destination": "x.lan", "folder": "code"}), "malformed", "use an absolute path or one starting with ~/")]
    #[case::an_unknown_icon(json!({"name": "box", "destination": "x.lan", "icon": "castle"}), "malformed", "`castle` is not an icon; use one of ☁ server, ▭ laptop, ▣ desktop, ◫ mini, ⌂ home server, ◆ other")]
    #[case::a_used_destination(json!({"name": "box", "destination": "pi.lan"}), "conflict", "the machine `pi` already uses this destination")]
    #[case::a_used_name(json!({"name": "pi", "new_name": "VPS"}), "conflict", "another machine is already called `vps`")]
    #[case::adding_a_name_in_use(json!({"name": "PI", "destination": "x.lan", "create": true}), "conflict", "a machine is already called `pi`")]
    #[case::editing_an_unknown_one(json!({"name": "box", "folder": "/srv", "create": false}), "not-found", "no machine is called `box`; `cornercase machines` lists them")]
    fn refuses_what_the_form_refuses_and_writes_nothing(
        #[case] entry: Value,
        #[case] code: &str,
        #[case] message: &str,
    ) {
        let both = vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")];
        let mut rig = Rig::new(both.clone(), There::Missing);

        assert_eq!(rig.ask(&json!({"action": "set", "entry": entry})), refused(code, message));
        assert_eq!(rig.saved(), both);
    }
}

mod remove {
    use super::*;

    #[test]
    fn drops_the_machine_and_its_link_on_the_next_refresh() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("pi", "pi.lan")], There::Missing);

        let list = rig.ask(&json!({"action": "remove", "entry": "VPS"})).expect("removed");

        assert_eq!(list.machines.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["pi"]);
        assert_eq!(rig.saved(), [machine("pi", "pi.lan")]);
        rig.refresh(Duration::from_secs(2));
        wait_until("its link ends", || rig.seen("end vps.lan") == 1);
    }

    #[test]
    fn drops_only_the_first_of_two_entries_written_alike() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("vps", "vps.lan")], There::Missing);

        rig.ask(&json!({"action": "remove", "entry": "vps"})).expect("removed");

        assert_eq!(rig.saved(), [machine("vps", "vps.lan")]);
    }

    #[test]
    fn of_an_unknown_machine_is_not_found() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);

        assert_eq!(
            rig.ask(&json!({"action": "remove", "entry": "pi"})),
            refused("not-found", "no machine is called `pi`; `cornercase machines` lists them")
        );
    }
}

mod update {
    use super::*;

    fn older() -> Rig {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Older);
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Older);
        rig
    }

    #[test]
    fn answers_once_the_install_ends() {
        let mut rig = older();
        rig.app.machines.set_updater(Arc::new(|_: &str| Ok(())));

        let list = rig.ask_later(&json!({"action": "update", "entry": "vps"})).expect("updated");

        assert!(!list.machines[0].updating);
        wait_until("the link tries again", || rig.seen("connect vps.lan") == 2);
    }

    #[test]
    fn that_fails_there_is_refused_with_what_was_printed() {
        let mut rig = older();
        rig.app.machines.set_updater(Arc::new(|_: &str| {
            Err(Error::Ssh { host: "vps.lan".into(), reason: "brew upgrade cornercase".into() })
        }));

        assert_eq!(
            rig.ask_later(&json!({"action": "update", "entry": "vps"})),
            refused("failed", "brew upgrade cornercase")
        );
    }

    #[test]
    fn that_fails_after_its_machine_was_removed_is_refused_without_its_destination() {
        let mut rig = older();
        let (go, gate) = mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        rig.app.machines.set_updater(Arc::new(move |_: &str| {
            let _ = gate.lock().recv();
            Err(Error::Ssh { host: "vps.lan".into(), reason: "cannot reach vps.lan port 443".into() })
        }));
        sent(&mut rig.app, &json!({"action": "update", "entry": "vps"}));
        rig.edit(Vec::new(), Duration::from_secs(2));
        assert!(rig.app.machines.held().is_empty());

        go.send(()).expect("let the update fail");

        assert_eq!(rig.answered(), refused("failed", "cannot reach vps port 443"));
    }

    #[test]
    fn of_a_name_with_spaces_is_of_that_machine() {
        let mut rig = older();
        rig.app.machines.set_updater(Arc::new(|_: &str| Ok(())));

        assert!(rig.ask_later(&json!({"action": "update", "entry": " vps "})).is_ok());
    }

    #[test]
    fn right_after_its_destination_changed_never_reaches_the_old_one() {
        let mut rig = older();
        let reached = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&reached);
        rig.app.machines.set_updater(Arc::new(move |destination: &str| {
            seen.lock().push(destination.to_string());
            Ok(())
        }));
        rig.ask(&json!({"action": "set", "entry": {"name": "vps", "destination": "new.lan"}})).expect("edited");

        let message = "`vps` is not older than this cornercase: nothing to install";
        assert_eq!(rig.ask(&json!({"action": "update", "entry": "vps"})), refused("conflict", message));
        assert!(reached.lock().is_empty());
    }

    #[test]
    fn of_a_machine_that_is_not_older_is_a_conflict() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);

        let message = "`vps` is not older than this cornercase: nothing to install";
        assert_eq!(rig.ask(&json!({"action": "update", "entry": "vps"})), refused("conflict", message));
    }

    #[test]
    fn of_a_machine_with_a_problem_says_it_has_no_link() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("my vps", "box.lan")], There::Missing);

        let (code, message) = rig.ask(&json!({"action": "update", "entry": "my vps"})).expect_err("refused");

        assert_eq!(code, "not-found");
        assert!(message.contains("`my vps` has no link until it is fixed"), "{message}");
    }
}

mod not_shown {
    use super::*;

    fn rig() -> Rig {
        Rig::new(vec![Machine { shown: false, ..machine("vps", "vps.lan") }], There::Missing)
    }

    #[rstest]
    #[case::retry(json!({"action": "retry", "entry": "vps"}))]
    #[case::update(json!({"action": "update", "entry": "vps"}))]
    fn a_request_for_its_link_is_not_found_and_says_why(#[case] args: Value) {
        let mut rig = rig();

        let (code, message) = rig.ask(&args).expect_err("refused");

        assert_eq!(code, "not-found");
        assert!(message.contains("`vps` is hidden here, so it has no link"), "{message}");
        assert!(message.contains("`cornercase machines show vps` links it again"), "{message}");
    }

    #[test]
    fn a_relay_or_a_stats_request_names_it_too() {
        let rig = rig();

        assert!(rig.app.no_link("VPS").message.contains("is hidden here"));
        assert!(rig.app.no_link("nobody").message.contains("no machine is called `nobody`"));
    }

    #[test]
    fn the_list_says_so() {
        let mut rig = rig();

        let list = rig.listed();

        assert_eq!((list.machines[0].shown, list.machines[0].state), (false, State::Unreachable));
    }
}

mod hiding {
    use super::*;

    fn written(rig: &Rig) -> (SystemTime, String) {
        let path = rig.dir.path().join("config.json");
        let modified = std::fs::metadata(&path).and_then(|meta| meta.modified()).expect("its time");
        (modified, std::fs::read_to_string(&path).expect("the file"))
    }

    #[test]
    fn hide_answers_the_list_and_ends_the_link() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);

        let list = rig.ask(&json!({"action": "hide", "entry": "VPS"})).expect("hidden");

        assert_eq!((list.machines[0].shown, rig.saved()[0].shown), (false, false));
        assert_eq!(rig.links(), Vec::<u64>::new());
        wait_until("its link ends", || rig.seen("end vps.lan") == 1);
    }

    #[test]
    fn show_links_it_again() {
        let mut rig = Rig::new(vec![Machine { shown: false, ..machine("vps", "vps.lan") }], There::Missing);

        let list = rig.ask(&json!({"action": "show", "entry": "vps"})).expect("shown");

        assert!(list.machines[0].shown && rig.saved()[0].shown);
        assert_eq!((rig.links().len(), rig.seen("start vps.lan")), (1, 1));
    }

    #[rstest]
    #[case::hide(json!({"action": "hide", "entry": null}), false)]
    #[case::show(json!({"action": "show"}), true)]
    fn without_a_name_does_every_machine(#[case] args: Value, #[case] shown: bool) {
        let machines = vec![machine("vps", "vps.lan"), Machine { shown: false, ..machine("pi", "pi.lan") }];
        let mut rig = Rig::new(machines, There::Missing);

        rig.ask(&args).expect("done");

        assert!(rig.saved().iter().all(|machine| machine.shown == shown));
    }

    #[test]
    fn an_unknown_name_is_not_found() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);

        let refusal = rig.ask(&json!({"action": "hide", "entry": "nobody"}));

        assert_eq!(refusal, refused("not-found", "no machine is called `nobody`; `cornercase machines` lists them"));
    }

    #[test]
    fn hiding_a_hidden_machine_is_fine_and_writes_nothing() {
        let mut rig = Rig::new(vec![Machine { shown: false, ..machine("vps", "vps.lan") }], There::Missing);
        let before = written(&rig);

        rig.ask(&json!({"action": "hide", "entry": "vps"})).expect("nothing to do");

        assert_eq!(written(&rig), before);
    }
}

mod retry {
    use super::*;

    #[test]
    fn tries_a_link_again_at_once() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);
        rig.until("the first attempt fails", |app| app.machines.held()[0].status.state == State::Unreachable);

        rig.ask(&json!({"action": "retry", "entry": "vps"})).expect("retried");

        wait_until("the link tries again", || rig.seen("connect vps.lan") == 2);
    }

    #[test]
    fn of_a_name_with_spaces_tries_that_link() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);
        rig.until("the first attempt fails", |app| app.machines.held()[0].status.state == State::Unreachable);

        rig.ask(&json!({"action": "retry", "entry": " vps "})).expect("retried");

        wait_until("the link tries again", || rig.seen("connect vps.lan") == 2);
    }

    #[test]
    fn of_every_machine_needs_no_name_and_of_an_unknown_one_is_not_found() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);

        assert!(rig.ask(&json!({"action": "retry"})).is_ok());
        assert_eq!(
            rig.ask(&json!({"action": "retry", "entry": "pi"})).map(|_| ()).map_err(|(code, _)| code),
            Err("not-found".into())
        );
    }

    #[test]
    fn of_a_machine_with_a_problem_says_it_has_no_link() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan"), machine("box", "vps.lan")], There::Missing);

        let (code, message) = rig.ask(&json!({"action": "retry", "entry": "box"})).expect_err("refused");

        assert_eq!(code, "not-found");
        assert!(message.contains("`box` has no link until it is fixed"), "{message}");
    }
}

fn app_lines(streamed: Vec<(u64, Streamed)>) -> Vec<Value> {
    streamed
        .into_iter()
        .filter_map(|(_, streamed)| match streamed {
            Streamed::Snapshot(text) => match serde_json::from_str(&text) {
                Ok(Response::Ok(value)) => Some(value),
                other => panic!("not a snapshot: {other:?}"),
            },
            Streamed::Event(_) | Streamed::End => None,
        })
        .collect()
}

impl Rig {
    fn follow_the_app(&mut self) -> Vec<(u64, String)> {
        self.app.clients.events.app.set_every(Duration::ZERO);
        let text = json!({"command": "app", "args": {}}).to_string();
        self.app.request(CLIENT, &text, Some(AREA), Instant::now());
        self.app.take_answers()
    }
}

mod the_app_stream {
    use super::*;

    fn machines_in(streamed: Vec<(u64, Streamed)>) -> Vec<Vec<State>> {
        app_lines(streamed)
            .into_iter()
            .map(|value| {
                value["machines"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|m| serde_json::from_value(m["state"].clone()).expect("a state"))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn sends_a_new_snapshot_when_a_machine_s_state_changes() {
        let mut rig = Rig::new(vec![machine("vps", "vps.lan")], There::Missing);
        let first = rig.follow_the_app();
        assert!(first[0].1.contains("\"connecting\""), "{first:?}");

        rig.app.trace_refresh();
        assert_eq!(machines_in(rig.app.take_events()), Vec::<Vec<State>>::new());
        rig.until("the link reports", |app| app.machines.held()[0].status.state == State::Unreachable);
        rig.app.trace_refresh();

        assert_eq!(machines_in(rig.app.take_events()), [[State::Unreachable]]);
    }
}

mod retry_at;
