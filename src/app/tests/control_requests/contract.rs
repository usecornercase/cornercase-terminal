#![cfg(unix)]

use super::*;
use crate::control::contract::{
    CONTRACT, Code, Descriptor, EVENTS_VERSION, Refusal, SURFACE_VERSION, Stream, Structured,
};

fn raw(app: &mut App, text: &str) -> String {
    app.request(CLIENT, text, Some(AREA), Instant::now());
    let mut answers = app.take_answers();
    assert_eq!(answers.len(), 1, "an answer at once: {answers:?}");
    answers.remove(0).1
}

fn refused(app: &mut App, text: &str) -> (Code, String) {
    match serde_json::from_str(&raw(app, text)).expect("a structured answer") {
        Structured::Error(refusal) => (refusal.code, refusal.message),
        Structured::Ok(value) => panic!("the request did not fail: {value}"),
    }
}

fn legacy(message: &str) -> String {
    serde_json::to_string(&Response::Error(message.to_string())).expect("json")
}

fn notified(app: &mut App) -> Vec<String> {
    app.take_notifications().into_iter().map(|n| n.text).collect()
}

mod without_opting_in {
    use super::*;

    #[test]
    fn an_unknown_command_answers_the_text_it_always_did() {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, r#"{"command":"bogus","args":{}}"#);

        assert_eq!(answer, legacy(&wire::unknown_command("bogus")));
    }

    #[test]
    fn a_request_that_is_not_json_answers_a_plain_error() {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, "{");

        let Response::Error(message) = serde_json::from_str(&answer).expect("a legacy answer") else {
            panic!("the request did not fail: {answer}")
        };
        assert!(message.starts_with("the request is not JSON: "), "{message}");
    }

    #[test]
    fn an_unknown_field_is_ignored() {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, r#"{"command":"notify","args":{"text":"hi","bogus":1}}"#);

        assert_eq!((answer.as_str(), notified(&mut app)), (r#"{"ok":{}}"#, vec!["hi".to_string()]));
    }
}

mod opting_in {
    use super::*;

    #[test]
    fn an_answer_keeps_its_ok_shape() {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, r#"{"contract":1,"command":"notify","args":{"text":"hi"}}"#);

        assert_eq!(answer, r#"{"ok":{}}"#);
    }

    #[test]
    fn an_unknown_command_is_unsupported() {
        let (mut app, _rx) = app();

        let refusal = refused(&mut app, r#"{"contract":1,"command":"bogus","args":{}}"#);

        assert_eq!(refusal, (Code::Unsupported, wire::unknown_command("bogus")));
    }

    #[test]
    fn arguments_of_the_wrong_type_are_malformed() {
        let (mut app, _rx) = app();

        let (code, message) = refused(&mut app, r#"{"contract":1,"command":"notify","args":{"text":5}}"#);

        assert_eq!(code, Code::Malformed);
        assert!(message.contains("cannot read this `notify` request"), "{message}");
    }

    #[rstest::rstest]
    #[case::in_the_arguments(r#"{"contract":1,"command":"notify","args":{"text":"hi","bogus":1}}"#, "args.bogus")]
    #[case::in_the_envelope(r#"{"contract":1,"extra":true,"command":"notify","args":{"text":"hi"}}"#, "extra")]
    #[case::a_null_machine_where_there_is_none(
        r#"{"contract":1,"command":"send","args":{"pane":999,"text":"hi","machine":null}}"#,
        "args.machine"
    )]
    #[case::no_files_where_there_are_none(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","files":[]}}"#,
        "args.files"
    )]
    #[case::not_placed_where_nothing_starts(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","placed":false}}"#,
        "args.placed"
    )]
    #[case::into_no_group_where_nothing_opens(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","into":null}}"#,
        "args.into"
    )]
    #[case::not_cached_where_no_copy_is_read(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","cached":false}}"#,
        "args.cached"
    )]
    #[case::no_choice_where_no_branch_is_made(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","fresh":null}}"#,
        "args.fresh"
    )]
    #[case::no_direction_where_no_tunnel_runs(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","direction":null}}"#,
        "args.direction"
    )]
    #[case::no_machine_boot_where_nothing_is_relayed(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","machine_boot":null}}"#,
        "args.machine_boot"
    )]
    #[case::not_closing_when_merged_where_no_flow_runs(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","close_when_merged":false}}"#,
        "args.close_when_merged"
    )]
    #[case::no_force_where_a_sweep_never_forces(
        r#"{"contract":1,"command":"free-merged-builds","args":{"project":null,"check":true,"force":true}}"#,
        "args.force"
    )]
    #[case::no_bot_where_no_view_shows_one(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","bot":null}}"#,
        "args.bot"
    )]
    #[case::keeping_a_certificate_where_none_is_made(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","new_certificate":false}}"#,
        "args.new_certificate"
    )]
    #[case::not_now_where_no_team_restarts(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","now":false}}"#,
        "args.now"
    )]
    #[case::not_freeing_builds_where_no_flow_runs(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","free_builds":false}}"#,
        "args.free_builds"
    )]
    #[case::not_ignoring_memory_where_no_flow_runs(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","ignore_memory":false}}"#,
        "args.ignore_memory"
    )]
    #[case::no_pastes_where_nothing_is_sent(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","after_paste":[]}}"#,
        "args.after_paste"
    )]
    #[case::an_undo_where_nothing_is_pasted(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","undo":null}}"#,
        "args.undo"
    )]
    #[case::every_project_where_nothing_is_listed(
        r#"{"contract":1,"command":"notify","args":{"text":"hi","all_projects":false}}"#,
        "args.all_projects"
    )]
    fn an_unknown_field_is_refused_and_does_nothing(#[case] text: &str, #[case] field: &str) {
        let (mut app, _rx) = app();

        let (code, message) = refused(&mut app, text);

        assert_eq!(code, Code::UnknownField);
        assert!(message.contains(&format!("`{field}`")), "{message}");
        assert_eq!(notified(&mut app), Vec::<String>::new());
    }

    #[rstest::rstest]
    #[case::start(r#"{"contract":1,"command":"start","args":{"project":999,"machine_boot":"vps-1"}}"#)]
    #[case::start_with(
        r#"{"contract":1,"command":"start-with","args":{"project":999,"model":"opus","machine_boot":"vps-1"}}"#
    )]
    #[case::new_workspace(
        r#"{"contract":1,"command":"new-workspace","args":{"name":"x","project":999,"machine_boot":"vps-1"}}"#
    )]
    #[case::flow_run(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"machine_boot":"vps-1"}}"#
    )]
    fn the_boot_of_a_machine_without_a_machine_is_malformed(#[case] text: &str) {
        let (mut app, _rx) = app();

        let (code, message) = refused(&mut app, text);

        assert_eq!(code, Code::Malformed);
        assert!(message.contains("`machine_boot` goes with `machine`"), "{message}");
    }

    #[test]
    fn a_null_contract_or_boot_is_not_an_unknown_field() {
        let (mut app, _rx) = app();
        let token = wire::server_token();

        let answers = [
            raw(&mut app, r#"{"contract":1,"boot":null,"command":"notify","args":{"text":"one"}}"#),
            raw(
                &mut app,
                &format!(r#"{{"contract":null,"boot":"{token}","command":"notify","args":{{"text":"two"}}}}"#),
            ),
        ];

        assert_eq!(answers, [r#"{"ok":{}}"#, r#"{"ok":{}}"#]);
        assert_eq!(notified(&mut app), ["one", "two"]);
    }

    #[rstest::rstest]
    #[case::a_null_machine(
        r#"{"contract":1,"command":"new-workspace","args":{"name":"a","project":999,"machine":null}}"#
    )]
    #[case::a_null_machine_to_start_with(
        r#"{"contract":1,"command":"start-with","args":{"project":999,"machine":null}}"#
    )]
    #[case::no_files(r#"{"contract":1,"command":"clone","args":{"url":"","files":[]}}"#)]
    #[case::not_placed(r#"{"contract":1,"command":"start","args":{"project":999,"placed":false}}"#)]
    #[case::not_folded(r#"{"contract":1,"command":"start","args":{"project":999,"folded":false}}"#)]
    #[case::not_folded_to_start_with(
        r#"{"contract":1,"command":"start-with","args":{"project":999,"model":"opus","folded":false}}"#
    )]
    #[case::not_folded_for_a_flow(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"folded":false}}"#
    )]
    #[case::into_no_group(r#"{"contract":1,"command":"open","args":{"path":"/nonexistent","into":null}}"#)]
    #[case::not_cached(r#"{"contract":1,"command":"stats","args":{"cached":false}}"#)]
    #[case::no_choice_for_a_new_workspace(
        r#"{"contract":1,"command":"new-workspace","args":{"name":"a","project":999,"fresh":null}}"#
    )]
    #[case::no_choice_for_a_start(r#"{"contract":1,"command":"start","args":{"project":999,"fresh":null}}"#)]
    #[case::no_choice_for_a_flow(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"fresh":null}}"#
    )]
    #[case::no_direction_to_close(r#"{"contract":1,"command":"tunnel-close","args":{"port":9223,"direction":null}}"#)]
    #[case::no_direction_to_forget(r#"{"contract":1,"command":"tunnel-forget","args":{"port":9223,"direction":null}}"#)]
    #[case::no_direction_to_open(r#"{"contract":1,"command":"tunnel-open","args":{"port":9223,"direction":null}}"#)]
    #[case::no_direction_to_hold(
        r#"{"contract":1,"command":"tunnel-hold","args":{"port":9223,"local":9222,"direction":null}}"#
    )]
    #[case::no_boot_of_a_machine_to_start_in(
        r#"{"contract":1,"command":"start","args":{"project":999,"machine_boot":null}}"#
    )]
    #[case::no_boot_of_a_machine_to_start_with(
        r#"{"contract":1,"command":"start-with","args":{"project":999,"model":"opus","machine_boot":null}}"#
    )]
    #[case::no_boot_of_a_machine_to_make_a_workspace_in(
        r#"{"contract":1,"command":"new-workspace","args":{"name":"x","project":999,"machine_boot":null}}"#
    )]
    #[case::no_boot_of_a_machine_to_run_a_flow_in(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"machine_boot":null}}"#
    )]
    #[case::no_boot_of_a_machine_to_show(
        r#"{"contract":1,"command":"focus-machine","args":{"machine":"vps","item":{"workspace":1},"machine_boot":null}}"#
    )]
    #[case::not_closing_when_merged(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"close_when_merged":false}}"#
    )]
    #[case::not_freeing_builds(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"close_when_merged":false,"free_builds":false}}"#
    )]
    #[case::not_now(r#"{"contract":1,"command":"flow-account","args":{"workspace":999,"accounts":{},"now":false}}"#)]
    #[case::not_ignoring_memory(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"ignore_memory":false}}"#
    )]
    #[case::not_waiting_for_room(
        r#"{"contract":1,"command":"flow-run","args":{"name":"Quick","prompt":"x","project":999,"when_free":false}}"#
    )]
    #[case::a_null_bot_in_the_envelope(
        r#"{"contract":1,"bot":null,"bot_run":null,"command":"notify","args":{"text":"hi"}}"#
    )]
    #[case::no_bot_for_a_new_view(r#"{"contract":1,"command":"view","args":{"bot":null}}"#)]
    #[case::no_bot_for_a_view_set(
        r#"{"contract":1,"view":999,"command":"view-set","args":{"claim":false,"bot":null}}"#
    )]
    #[case::a_view_that_claims(r#"{"contract":1,"command":"view","args":{"no_claim":false}}"#)]
    #[case::a_view_set_that_does_not_release(
        r#"{"contract":1,"view":999,"command":"view-set","args":{"claim":false,"no_claim":false}}"#
    )]
    #[case::a_pairing_that_keeps_its_certificate(
        r#"{"contract":1,"command":"config-pair","args":{"key":"app","new_certificate":false}}"#
    )]
    #[case::a_mark_that_is_not_only_seen(
        r#"{"contract":1,"command":"mark","args":{"pane":999,"tab":null,"reviewed":false,"seen":false}}"#
    )]
    #[case::a_send_after_no_paste(r#"{"contract":1,"command":"send","args":{"pane":999,"text":"x","after_paste":[]}}"#)]
    #[case::a_paste_that_undoes_nothing(
        r#"{"contract":1,"command":"paste-file","args":{"pane":999,"data":"aGk=","undo":null}}"#
    )]
    #[case::not_freeing_builds_when_merged(
        r#"{"contract":1,"command":"flow-close-when-merged","args":{"workspace":9999,"off":false,"free_builds":false}}"#
    )]
    #[case::no_item_for_a_plugin(
        r#"{"contract":1,"command":"plugin-run","args":{"plugin":"a","action":"b","revision":1,"item":null}}"#
    )]
    #[case::no_flow_it_was_synced_from(
        r#"{"contract":1,"command":"flow-import","args":{"text":"x","place":"yours","check":true,"synced_from":null}}"#
    )]
    #[case::an_issue_list_without_a_search_a_page_or_every_project(
        r#"{"contract":1,"command":"issue-list","args":{"project":9999,"query":null,"after":null,"all_projects":false}}"#
    )]
    #[case::a_close_agent_that_keeps_nothing_and_is_not_bounded(
        r#"{"contract":1,"command":"close-agent","args":{"pane":999,"keep":false,"tabs":null,"stops":null}}"#
    )]
    fn an_argument_left_out_by_its_empty_value_is_not_an_unknown_field(#[case] text: &str) {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, text);

        assert!(!answer.contains("unknown-field"), "{answer}");
    }

    #[rstest::rstest]
    #[case::keep(r#"{"contract":1,"command":"notify","args":{"text":"hi","keep":false}}"#)]
    #[case::tabs(r#"{"contract":1,"command":"notify","args":{"text":"hi","tabs":null}}"#)]
    #[case::stops(r#"{"contract":1,"command":"notify","args":{"text":"hi","stops":null}}"#)]
    fn the_close_agent_fields_are_left_out_only_for_close_agent(#[case] text: &str) {
        let (mut app, _rx) = app();

        let refusal = refused(&mut app, text);

        assert_eq!(refusal.0, Code::UnknownField, "{refusal:?}");
    }

    #[test]
    fn an_unknown_envelope_key_is_still_refused_beside_a_null_bot() {
        let (mut app, _rx) = app();

        let refusal = refused(
            &mut app,
            r#"{"contract":1,"bot":null,"bot_run":null,"loud":true,"command":"notify","args":{"text":"hi"}}"#,
        );

        assert_eq!(refusal.0, Code::UnknownField, "{refusal:?}");
    }

    #[test]
    fn a_newer_contract_is_unsupported_and_does_nothing() {
        let (mut app, _rx) = app();

        let refusal =
            refused(&mut app, &format!(r#"{{"contract":{},"command":"notify","args":{{"text":"hi"}}}}"#, CONTRACT + 1));

        assert_eq!(
            refusal,
            (
                Code::Unsupported,
                format!(
                    "this server speaks contract {CONTRACT}, not {}; update cornercase and restart the server",
                    CONTRACT + 1
                )
            )
        );
        assert_eq!(notified(&mut app), Vec::<String>::new());
    }

    #[test]
    fn a_refused_handler_fails_with_its_text() {
        let (mut app, _rx) = app();

        let refusal = refused(&mut app, r#"{"contract":1,"command":"notify","args":{"text":"  "}}"#);

        assert_eq!(refusal, (Code::Failed, "the notification needs a text".to_string()));
    }

    #[test]
    fn the_next_request_of_the_client_chooses_its_own_mode() {
        let (mut app, _rx) = app();
        refused(&mut app, r#"{"contract":1,"command":"bogus","args":{}}"#);

        let answer = raw(&mut app, r#"{"command":"bogus","args":{}}"#);

        assert_eq!(answer, legacy(&wire::unknown_command("bogus")));
    }
}

#[derive(Clone, Copy, Default)]
struct Header<'a> {
    caller: Option<u64>,
    server: Option<&'a str>,
    contract: Option<u32>,
    boot: Option<&'a str>,
}

fn sent(app: &mut App, header: Header, command: Command) -> String {
    let Header { caller, server, contract, boot } = header;
    let (server, boot) = (server.map(str::to_string), boot.map(str::to_string));
    let text = serde_json::to_string(&wire::Request {
        caller,
        server,
        contract,
        boot,
        view: None,
        bot: None,
        bot_run: None,
        command,
    })
    .expect("json");
    raw(app, &text)
}

fn close_pane(id: u64) -> Command {
    Command::Close(wire::Close { item: Item::Pane(id), remove_worktree: false, force: false, unlock: false })
}

fn alive(app: &mut App, rx: &Receiver<AppEvent>, id: u64) {
    assert!(app.projects.pane_by_mut(id).expect("the pane").write(b"echo still-\"\"here\r"), "the shell takes it");
    pump_until(app, rx, "the shell still answers", |a| pane_screen(a, id).contains("still-here"));
}

mod boot {
    use super::*;

    const OLD: &str = "1-1";

    #[test]
    fn a_close_from_an_earlier_boot_is_refused_and_closes_nothing() {
        let (mut app, rx) = app();
        let id = first(&app);

        let (code, message) = match serde_json::from_str(&sent(
            &mut app,
            Header { boot: Some(OLD), ..Header::default() },
            close_pane(id),
        ))
        .expect("a structured answer")
        {
            Structured::Error(refusal) => (refusal.code, refusal.message),
            Structured::Ok(value) => panic!("the request did not fail: {value}"),
        };

        assert_eq!(code, Code::StaleBoot);
        assert!(message.contains(OLD) && message.contains(wire::server_token()), "{message}");
        alive(&mut app, &rx, id);
    }

    #[test]
    fn a_send_from_an_earlier_boot_is_refused_and_types_nothing() {
        let (mut app, _rx) = app();
        let id = first(&app);
        let before = pane(&app, id).input_at;

        let answer = sent(
            &mut app,
            Header { contract: Some(1), boot: Some(OLD), ..Header::default() },
            send_text(id, "hello", true, false),
        );

        let Structured::Error(refusal) = serde_json::from_str(&answer).expect("a structured answer") else {
            panic!("the request did not fail: {answer}")
        };
        assert_eq!((refusal.code, pane(&app, id).input_at), (Code::StaleBoot, before));
    }

    #[test]
    fn a_request_of_this_boot_acts() {
        let (mut app, rx) = app();
        let id = first(&app);

        let answer = sent(&mut app, Header { boot: Some(wire::server_token()), ..Header::default() }, close_pane(id));

        assert_eq!(answer, r#"{"ok":{}}"#);
        pump_until(&mut app, &rx, "the pane closes", |a| a.projects.pane_by(id).is_none());
    }

    #[test]
    fn a_legacy_send_naming_another_server_still_reaches_its_pane() {
        let (mut app, rx) = app();
        let id = first(&app);
        type_line(&mut app, "echo cat-\"\"starts; cat -v");
        pump_until(&mut app, &rx, "cat runs", |a| pane_screen(a, id).contains("cat-starts"));

        let answer = sent(
            &mut app,
            Header { caller: Some(id), server: Some(OLD), ..Header::default() },
            send_text(id, "hello", false, false),
        );

        assert_eq!(answer, format!(r#"{{"ok":{{"pane":{id}}}}}"#));
        pump_until(&mut app, &rx, "cat echoes it", |a| pane_screen(a, id).contains("hello"));
    }
}

mod not_found {
    use super::*;

    #[rstest::rstest]
    #[case::a_pane(close_pane(999), "pane")]
    #[case::a_tab(Command::Focus(wire::Focus { item: Item::Tab(999), reveal: None }), "tab")]
    #[case::a_workspace(Command::Close(wire::Close { item: Item::Workspace(999), remove_worktree: false, force: false, unlock: false }), "workspace")]
    #[case::a_sent_pane(send_text(999, "hello", true, false), "pane")]
    #[case::a_followed_pane(Command::Events(wire::Events { panes: vec![999], host: false, notices: false }), "pane")]
    fn an_id_that_names_nothing_is_not_found(#[case] command: Command, #[case] kind: &str) {
        let (mut app, _rx) = app();
        let message = format!("there is no {kind} 999; `cornercase status` lists them");

        let structured = sent(&mut app, Header { contract: Some(1), ..Header::default() }, command.clone());
        let legacy_answer = sent(&mut app, Header::default(), command);

        assert_eq!(
            serde_json::from_str::<Structured>(&structured).expect("a structured answer"),
            Structured::Error(Refusal::new(Code::NotFound, message.clone()))
        );
        assert_eq!(legacy_answer, legacy(&message));
    }
}

mod discovery {
    use super::*;

    fn ok<T: serde::de::DeserializeOwned>(answer: &str) -> T {
        match serde_json::from_str(answer).expect("an answer") {
            Response::Ok(value) => serde_json::from_value(value).expect("its shape"),
            Response::Error(message) => panic!("the request failed: {message}"),
        }
    }

    #[test]
    fn contract_answers_without_a_window() {
        let (mut app, _rx) = app();

        app.request(CLIENT, r#"{"command":"contract","args":{}}"#, None, Instant::now());
        let answers = app.take_answers();

        let [(client, answer)] = &answers[..] else { panic!("one answer at once: {answers:?}") };
        let keys: Vec<String> = match serde_json::from_str::<Value>(answer).expect("json")["ok"].clone() {
            Value::Object(map) => map.keys().cloned().collect(),
            other => panic!("not an object: {other}"),
        };
        let descriptor: Descriptor = ok(answer);
        assert_eq!(*client, CLIENT);
        assert_eq!(keys, ["boot", "contract", "features", "operations", "streams", "version"]);
        assert_eq!(
            (descriptor.contract, descriptor.boot.as_str(), descriptor.version.as_str()),
            (CONTRACT, wire::server_token(), version::CURRENT)
        );
        assert!(descriptor.streams.contains(&Stream { name: "events".into(), version: EVENTS_VERSION }));
        assert!(descriptor.streams.contains(&Stream { name: "surface".into(), version: SURFACE_VERSION }));
        assert!(descriptor.operations.iter().any(|op| op.name == "contract" && op.available));
    }

    #[test]
    fn status_names_the_boot() {
        let (mut app, _rx) = app();

        let report: Report = ok(&raw(&mut app, r#"{"command":"status","args":{}}"#));

        assert_eq!(report.boot, wire::server_token());
    }

    #[test]
    fn events_opted_in_start_with_an_ok() {
        let (mut app, _rx) = app();

        let answer = raw(&mut app, r#"{"command":"events","args":{},"contract":1}"#);

        assert_eq!(answer, r#"{"ok":{}}"#);
    }
}
