use super::*;
use crate::agents::Known;
use crate::flows::{builtin, store};
use crate::host::pressure::Readings;
use crate::os::memory::Memory;
use crate::pressure::{Level, PressureInfo};
use crate::text::GB;

const CLIENT: u64 = 7;
const TAB: u64 = 9;

fn with_free(available: u64) -> Value {
    json!({ "here": { "icon": "▭", "version": version::CURRENT, "memory": { "total": 32 * GB, "available": available } } })
}

fn with_room(total: u64, available: u64, reserved: u64, growing: u64) -> Value {
    let (total, available, reserved, growing) = (total * GB, available * GB, reserved * GB, growing * GB);
    let memory = json!({ "total": total, "available": available, "reserved": reserved, "growing": growing });
    json!({ "here": { "icon": "▭", "version": version::CURRENT, "memory": memory } })
}

fn fresh(command: &str) -> Value {
    match command {
        "machines" => with_room(16, 15, 0, 0),
        command => roomy(command),
    }
}

fn promised(command: &str) -> Value {
    match command {
        "machines" => with_room(16, 9, 15, 0),
        command => roomy(command),
    }
}

fn halfway(command: &str) -> Value {
    match command {
        "machines" => with_room(16, 10, 5, 5),
        command => roomy(command),
    }
}

fn tight(command: &str) -> Value {
    match command {
        "machines" => with_room(16, 8, 0, 0),
        command => roomy(command),
    }
}

fn roomy(command: &str) -> Value {
    match command {
        "machines" => with_free(11 * GB),
        "start" | "start-with" => json!({ "workspace": WORKSPACE, "tab": TAB, "pane": TAB + 1 }),
        "flow-run" => json!({ "workspace": WORKSPACE, "members": [{ "tab": TAB, "pane": TAB + 1 }] }),
        _ => json!({}),
    }
}

fn cramped(command: &str) -> Value {
    match command {
        "machines" => with_free(GB),
        command => roomy(command),
    }
}

fn warning(command: &str) -> Value {
    match command {
        "flow-run" => json!({ "workspace": WORKSPACE, "warning": "this computer has 1 GB free" }),
        command => promised(command),
    }
}

fn under_pressure(command: &str) -> Value {
    match command {
        "machines" => {
            let mut listed = with_free(11 * GB);
            listed["here"]["pressure"] = json!({ "memory": "high", "cpu": "normal" });
            listed
        }
        command => roomy(command),
    }
}

fn older(command: &str) -> Value {
    match command {
        "machines" => json!({ "here": { "icon": "▭", "version": "0.12.0" } }),
        command => roomy(command),
    }
}

struct Auto {
    remote: Remote,
    _dir: TempDir,
}

fn auto(answer: fn(&str) -> Value, projects: Vec<ProjectInfo>) -> Auto {
    let report = control::Report { boot: BOOT.into(), projects, ..control::Report::default() };
    let (remote, dir) = with_shop_here(Reply::Each(answer), report);
    Auto { remote, _dir: dir }
}

impl Auto {
    fn project(&self) -> u64 {
        self.remote.rig.app.projects[0].id
    }

    fn start(&mut self, args: &Value) -> std::result::Result<Value, (String, String)> {
        self.ask_at("start", args, Instant::now())
    }

    fn flow_run(&mut self, args: &Value, now: Instant) -> std::result::Result<Value, (String, String)> {
        self.ask_at("flow-run", args, now)
    }

    fn ask_at(&mut self, command: &str, args: &Value, now: Instant) -> std::result::Result<Value, (String, String)> {
        self.ask_with(command, args, (now, true))
    }

    fn ask_with(
        &mut self,
        command: &str,
        args: &Value,
        (now, refresh): (Instant, bool),
    ) -> std::result::Result<Value, (String, String)> {
        let text = json!({"contract": 1, "command": command, "args": args}).to_string();
        self.remote.rig.app.request(CLIENT, &text, Some(AREA), now);
        let mut answer = None;
        let (app, rx) = (&mut self.remote.rig.app, &self.remote.rig.rx);
        wait_until("the request is answered", || {
            drain(app, rx);
            if refresh {
                app.refresh_at(Instant::now(), crate::time::now());
            }
            answer = app.take_answers().into_iter().find(|(client, _)| *client == CLIENT).map(|(_, text)| text);
            answer.is_some()
        });
        replied(&answer.expect("an answer"))
    }

    fn cramp_here(&mut self) {
        self.remote.rig.app.machines.memory.read = || Ok(Memory { total: 16 * GB, available: GB });
    }

    fn save_flows(&mut self, flows: &[(&str, &str)]) {
        let dir = paths::flows(self.remote.rig.app.config_file.path());
        let quick = builtin::flows(&[Known::Claude], Some(Known::Claude)).remove(0);
        for (name, memory) in flows {
            let flow = crate::flows::Flow { name: (*name).into(), memory: Some((*memory).into()), ..quick.clone() };
            store::save(&dir, &flow, None).expect("save the flow");
        }
    }

    fn with_five(mut self) -> Self {
        self.cramp_here();
        self.save_flows(&[("Five", "5GB")]);
        self
    }

    fn relayed(&self, command: &str) -> Vec<Value> {
        self.remote.asked().into_iter().filter(|asked| asked["command"] == command).collect()
    }

    fn commands(&self) -> Vec<String> {
        self.remote.asked().iter().map(|asked| asked["command"].as_str().unwrap_or_default().to_string()).collect()
    }

    fn sent_start(&self) -> Value {
        let asked = self.remote.asked();
        asked.into_iter().find(|asked| asked["command"] == "start").expect("a start was sent")
    }
}

mod a_start {
    use super::*;

    #[test]
    fn goes_to_the_machine_with_more_room_with_its_own_project_id() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let project = auto.project();

        let answer =
            auto.start(&json!({ "machine": "auto", "project": project, "prompt": "fix it" })).expect("started");

        assert_eq!((&answer["machine"], &answer["auto"]), (&json!("vps"), &json!("auto → vps (11 GB free)")));
        let sent = auto.sent_start();
        assert_eq!((&sent["args"]["project"], &sent["args"]["machine"]), (&json!(1), &json!(null)));
        assert_eq!(auto.commands(), ["machines", "start"]);
    }

    #[test]
    fn reads_the_memory_once_while_it_is_recent() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let project = auto.project();
        auto.start(&json!({ "machine": "auto", "project": project })).expect("started");

        auto.start(&json!({ "machine": "auto", "project": project })).expect("started again");

        assert_eq!(auto.commands(), ["machines", "start", "start"]);
    }

    #[test]
    fn counts_what_it_just_sent_there() {
        let mut auto = auto(roomy, vec![web_shop()]);
        auto.remote.rig.app.config.default_memory = "7GB".into();
        let project = auto.project();
        auto.start(&json!({ "machine": "auto", "project": project })).expect("the first start");

        let (code, message) = auto.start(&json!({ "machine": "auto", "project": project })).expect_err("no room");

        assert_eq!(code, "no-room");
        assert_eq!(message, "no machine has 7 GB free (best: this computer, 6 GB)");
    }

    #[test]
    fn fails_with_the_best_when_nothing_has_room() {
        let mut auto = auto(cramped, vec![web_shop()]);
        auto.remote.rig.app.config.default_memory = "8GB".into();
        let project = auto.project();

        let (code, message) = auto.start(&json!({ "machine": "auto", "project": project })).expect_err("no room");

        assert_eq!(
            (code.as_str(), message.as_str()),
            ("no-room", "no machine has 8 GB free (best: this computer, 6 GB)")
        );
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn leaves_out_a_machine_without_the_project() {
        let mut auto = auto(roomy, Vec::new());
        auto.remote.rig.app.config.default_memory = "8GB".into();
        let project = auto.project();

        let (_, message) = auto.start(&json!({ "machine": "auto", "project": project })).expect_err("no room");

        assert_eq!(message, "no machine has 8 GB free (best: this computer, 6 GB)");
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn never_picks_a_machine_whose_memory_it_cannot_read() {
        let mut auto = auto(older, vec![web_shop()]);
        auto.remote.rig.app.config.default_memory = "8GB".into();
        let project = auto.project();

        let (code, _) = auto.start(&json!({ "machine": "auto", "project": project })).expect_err("no room");

        assert_eq!(code, "no-room");
    }

    #[test]
    fn takes_no_boot_since_its_ids_are_this_computer_s() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let project = auto.project();

        let (code, _) =
            auto.start(&json!({ "machine": "auto", "project": project, "machine_boot": BOOT })).expect_err("refused");

        assert_eq!(code, "malformed");
        assert_eq!(auto.commands(), Vec::<String>::new());
    }
}

mod a_burst {
    use super::*;

    fn five(project: u64) -> Value {
        json!({ "name": "Five", "prompt": "x", "project": project, "machine": "auto" })
    }

    #[test]
    fn of_flow_runs_stops_at_what_the_machine_has_not_reserved() {
        let mut auto = auto(fresh, vec![web_shop()]).with_five();
        let project = auto.project();
        let start = Instant::now();
        let mut answers = Vec::new();

        for at in 0..8 {
            answers.push(auto.flow_run(&five(project), start + Duration::from_mins(2 * at)));
        }

        assert_eq!(answers.iter().filter(|answer| answer.is_ok()).count(), 3);
        assert_eq!(auto.relayed("flow-run").len(), 3);
        let refused = answers.iter().filter_map(|answer| answer.as_ref().err()).collect::<Vec<_>>();
        assert_eq!(refused.len(), 5);
        assert!(refused.iter().all(|(code, message)| {
            code == "no-room" && message == "no machine has 5 GB free (best: this computer, 1 GB)"
        }));
    }

    #[test]
    fn counts_the_runs_a_machine_reports_unfinished() {
        let mut auto = auto(promised, vec![web_shop()]).with_five();
        let project = auto.project();

        let (code, message) = auto.flow_run(&five(project), Instant::now()).expect_err("no room");

        assert_eq!(code, "no-room");
        assert_eq!(message, "no machine has 5 GB free (best: this computer, 1 GB)");
        assert_eq!(auto.commands(), ["machines"]);
    }
}

mod a_named_machine {
    use super::*;

    const WITHOUT_ROOM: &str = "vps has 1 GB free and the flow needs 5 GB (15 GB of its 16 GB reserved by \
                                unfinished runs); --ignore-memory starts it anyway";

    fn five() -> Value {
        json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps" })
    }

    fn run(auto: &mut Auto, args: &Value) -> std::result::Result<Value, (String, String)> {
        auto.flow_run(args, Instant::now())
    }

    #[test]
    fn without_room_refuses_with_what_the_flow_needs_and_what_is_left() {
        let mut auto = auto(promised, vec![web_shop()]).with_five();

        let (code, message) = run(&mut auto, &five()).expect_err("no room");

        assert_eq!((code.as_str(), message.as_str()), ("no-room", WITHOUT_ROOM));
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[rstest]
    #[case::a_boot_that_restarted("vps-0", "stale-boot")]
    #[case::the_boot_it_reported(BOOT, "no-room")]
    fn without_room_still_checks_the_boot_first(#[case] boot: &str, #[case] code: &str) {
        let mut auto = auto(promised, vec![web_shop()]).with_five();
        let args = json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps", "machine_boot": boot });

        let (answered, _) = run(&mut auto, &args).expect_err("refused");

        assert_eq!(answered, code);
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn linked_before_its_first_snapshot_is_refused_and_starts_nothing_until_it_arrives() {
        let mut auto = Auto { remote: unseen(Reply::Each(promised)), _dir: TempDir::new() }.with_five();

        let answer = auto.ask_with("flow-run", &five(), (Instant::now(), false));

        let (code, message) = answer.expect_err("not seen yet");
        assert_eq!((code.as_str(), message.as_str()), ("unavailable", "vps has not reported yet; try again"));
        assert_eq!(auto.relayed("flow-run"), Vec::<Value>::new());
        let report = control::Report { boot: BOOT.into(), projects: vec![web_shop()], ..control::Report::default() };
        serve(&mut auto.remote.theirs, 1, report);
        auto.remote.rig.until("the snapshot arrives", |app| app.machines.held()[0].seen.is_some());
        let _shop = shop_here(&mut auto.remote);
        let (code, message) = run(&mut auto, &five()).expect_err("no room");
        assert_eq!((code.as_str(), message.as_str()), ("no-room", WITHOUT_ROOM));
        assert_eq!(auto.relayed("flow-run"), Vec::<Value>::new());
    }

    #[test]
    fn with_room_starts_there_and_counts_it_for_the_next() {
        let mut auto = auto(fresh, vec![web_shop()]).with_five();

        for _ in 0..3 {
            run(&mut auto, &five()).expect("started there");
        }
        let (code, message) = run(&mut auto, &five()).expect_err("no room");

        assert_eq!(code, "no-room");
        assert!(message.starts_with("vps has 0 KB free and the flow needs 5 GB"), "{message}");
        assert_eq!(
            auto.commands(),
            ["machines", "flow-list", "flow-run", "flow-list", "flow-run", "flow-list", "flow-run"]
        );
    }

    #[test]
    fn forced_starts_without_room_and_sends_no_such_field() {
        let mut auto = auto(promised, vec![web_shop()]).with_five();
        let forced = json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps", "ignore_memory": true });

        run(&mut auto, &forced).expect("started anyway");

        let sent = auto.relayed("flow-run");
        assert_eq!(sent.len(), 1);
        assert!(sent[0]["args"].get("ignore_memory").is_none(), "{}", sent[0]);
        assert_eq!(auto.commands(), ["flow-list", "flow-run"]);
    }

    #[test]
    fn forced_never_repeats_the_machine_s_own_warning() {
        let mut auto = auto(warning, vec![web_shop()]).with_five();
        let forced = json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps", "ignore_memory": true });

        let answer = run(&mut auto, &forced).expect("started anyway");

        assert_eq!((answer.get("warning"), &answer["machine"]), (None, &json!("vps")));
    }

    #[test]
    fn forced_runs_count_for_the_next_pick() {
        let mut auto = auto(fresh, vec![web_shop()]).with_five();
        let forced = json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps", "ignore_memory": true });
        run(&mut auto, &five()).expect("started there");
        for _ in 0..2 {
            run(&mut auto, &forced).expect("started anyway");
        }

        let (code, _) = run(&mut auto, &five()).expect_err("no room");

        assert_eq!(code, "no-room");
    }

    #[test]
    fn whose_memory_is_unknown_starts_with_a_warning() {
        let mut auto = auto(older, vec![web_shop()]).with_five();

        let answer = run(&mut auto, &five()).expect("started");

        let warning = answer["warning"].as_str().unwrap_or_default();
        assert!(warning.contains("room was not checked"), "{answer}");
        assert_eq!(auto.commands(), ["machines", "flow-list", "flow-run"]);
    }

    #[test]
    fn a_run_is_counted_once_when_a_later_reading_reports_it() {
        let mut auto = auto(halfway, vec![web_shop()]).with_five();
        run(&mut auto, &five()).expect("room for the first");
        let held = &mut auto.remote.rig.app.machines.held_mut()[0];
        let (_, read_at) = held.cache.memory.read.as_mut().expect("the reading");
        *read_at -= Duration::from_secs(31);

        run(&mut auto, &five()).expect("the reported run is not counted twice");
        let (code, _) = run(&mut auto, &five()).expect_err("no room for a third");

        assert_eq!(code, "no-room");
        assert_eq!(auto.commands(), ["machines", "flow-list", "flow-run", "machines", "flow-list", "flow-run"]);
    }

    #[test]
    fn a_bot_cannot_run_a_flow_on_a_machine_and_nothing_is_asked() {
        let mut auto = auto(promised, vec![web_shop()]).with_five();
        auto.remote.rig.app.clients.bots.marked(CLIENT, "prs");

        let (_, message) = run(&mut auto, &five()).expect_err("kept here");

        assert!(message.starts_with("a bot cannot run a flow"), "{message}");
        assert_eq!(auto.commands(), Vec::<String>::new());
    }

    #[test]
    fn ignore_memory_does_not_go_with_auto() {
        let mut auto = auto(fresh, vec![web_shop()]).with_five();
        let args = json!({ "name": "Five", "prompt": "x", "machine": "auto", "ignore_memory": true });

        let (code, _) = run(&mut auto, &args).expect_err("refused");

        assert_eq!(code, "malformed");
        assert_eq!(auto.commands(), Vec::<String>::new());
    }
}

mod the_memory {
    use super::*;

    #[test]
    fn of_this_computer_and_each_machine_is_listed() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let project = auto.project();
        auto.start(&json!({ "machine": "auto", "project": project })).expect("started");
        let text = json!({"contract": 1, "command": "machines", "args": {"action": "list"}}).to_string();

        auto.remote.rig.app.request(CLIENT, &text, Some(AREA), Instant::now());

        let answers = auto.remote.rig.app.take_answers();
        let listed = replied(&answers[0].1).expect("the machines");
        assert_eq!(
            (&listed["here"]["memory"]["available"], &listed["machines"][0]["memory"]["available"]),
            (&json!(6 * GB), &json!(11 * GB))
        );
        assert!(listed["machines"][0]["memory"]["read_at"].is_string(), "{listed}");
    }
}

mod the_queue {
    use super::*;
    use crate::queue::State;

    impl Auto {
        fn asks(&mut self, command: &str, args: &Value) -> std::result::Result<Value, (String, String)> {
            let text = json!({"contract": 1, "command": command, "args": args}).to_string();
            self.remote.rig.app.request(CLIENT, &text, Some(AREA), Instant::now());
            let answers = self.remote.rig.app.take_answers();
            replied(&answers.last().expect("an answer at once").1)
        }

        fn waits(&mut self, needs: &str) -> u64 {
            self.remote.rig.app.config.default_memory = needs.into();
            self.remote.rig.app.set_queue_area(AREA);
            let project = self.project();
            let entry = json!({ "when": "free", "project": project, "prompt": "fix it", "agent": "claude" });
            let added = self.asks("queue", &json!({ "action": "add", "entry": entry })).expect("added");
            added["id"].as_u64().expect("an id")
        }

        fn until_started(&mut self, id: u64) {
            self.remote.rig.until("the entry starts", |app| {
                app.panels.queued.queue().entry(id).is_some_and(|entry| matches!(entry.state, State::Started { .. }))
            });
        }

        fn drive(&mut self) {
            self.remote.rig.app.refresh_at(Instant::now(), crate::time::now());
            self.remote.rig.until("the memory is read", |app| !app.memory_asking());
        }

        fn listed(&mut self, id: u64) -> Value {
            let listed = self.asks("queue", &json!({ "action": "list" })).expect("the list");
            let entries = listed["entries"].as_array().cloned().unwrap_or_default();
            entries.into_iter().find(|entry| entry["id"] == id).expect("the entry")
        }
    }

    #[test]
    fn an_entry_that_waits_for_room_starts_on_the_machine_that_has_it() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let id = auto.waits("8GB");

        auto.drive();
        auto.until_started(id);

        let entry = auto.remote.rig.app.panels.queued.queue().entry(id).expect("the entry").clone();
        assert_eq!(entry.there.map(|there| there.machine).as_deref(), Some("vps"));
        let sent = auto.sent_start();
        assert_eq!((&sent["args"]["project"], &sent["args"]["agent"]), (&json!(1), &json!("claude")));
        assert!(sent["args"]["prompt"].as_str().is_some_and(|prompt| prompt.starts_with("fix it")), "{sent}");
        assert_eq!(toast(&auto.remote.rig.app), Some(format!("started queued agent {id} on vps").as_str()));
    }

    #[test]
    fn an_entry_waits_with_why_while_nothing_has_room_and_the_next_waits_behind_it() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let first = auto.waits("16GB");
        let second = auto.waits("16GB");

        auto.drive();

        let listed = auto.listed(first);
        assert_eq!(listed["state"], json!("pending"));
        assert_eq!(
            (&listed["waiting"]["position"], &listed["waiting"]["why"], &listed["waiting"]["needs"]),
            (&json!(1), &json!("needs 16 GB · best: vps 11 GB"), &json!(16u64 << 30))
        );
        assert_eq!(auto.listed(second)["waiting"]["why"], json!(format!("behind queued agent {first}")));
        assert_eq!(auto.commands(), ["machines"]);
        let told = toast(&auto.remote.rig.app).unwrap_or_default().to_string();
        assert!(told.contains("waits for room: 2nd in line"), "{told}");
    }

    #[test]
    fn an_entry_waits_while_the_machine_s_free_memory_is_promised_to_its_runs() {
        let mut auto = auto(promised, vec![web_shop()]);
        auto.cramp_here();
        let id = auto.waits("5GB");

        auto.drive();

        let listed = auto.listed(id);
        assert_eq!(listed["state"], json!("pending"));
        assert_eq!(listed["waiting"]["why"], json!("needs 5 GB · best: this computer 1 GB"));
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn a_started_entry_reserves_its_memory_for_the_next() {
        let mut auto = auto(fresh, vec![web_shop()]);
        auto.cramp_here();
        let first = auto.waits("8GB");
        let second = auto.waits("8GB");

        auto.drive();
        auto.until_started(first);

        assert_eq!(auto.relayed("start").len(), 1);
        assert_eq!(auto.listed(second)["waiting"]["why"], json!("needs 8 GB · best: vps 7 GB"));
    }

    #[cfg(unix)]
    #[test]
    fn a_started_entry_here_reserves_its_memory_for_the_next() {
        let mut auto = auto(roomy, Vec::new());
        auto.remote.rig.app.config.agent_commands.insert("claude".into(), "/bin/sh".into());
        let first = auto.waits("4GB");
        let second = auto.waits("4GB");

        auto.drive();

        assert_ne!(auto.listed(first)["state"], json!("pending"));
        let why = auto.listed(second)["waiting"]["why"].as_str().unwrap_or_default().to_string();
        assert!(why.starts_with("needs 4 GB · best: this computer 2 GB"), "{why}");
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn a_started_flow_reserves_its_memory_for_the_next() {
        let mut auto = auto(tight, vec![web_shop()]).with_five();
        let mut ids = Vec::new();
        for _ in 0..2 {
            auto.remote.rig.app.set_queue_area(AREA);
            let project = auto.project();
            let entry = json!({ "when": "free", "project": project, "prompt": "x", "flow": "Five" });
            let added = auto.asks("queue", &json!({ "action": "add", "entry": entry })).expect("added");
            ids.push(added["id"].as_u64().expect("an id"));
        }

        auto.drive();
        let first = ids[0];
        auto.until_started(first);

        assert_eq!(auto.relayed("flow-run").len(), 1);
        assert_eq!(auto.listed(ids[1])["waiting"]["why"], json!("needs 5 GB · best: vps 3 GB"));
    }

    #[test]
    fn a_flow_queued_for_this_computer_never_goes_to_a_machine_with_room() {
        let mut auto = auto(roomy, vec![web_shop()]).with_five();
        let installed = std::env::current_exe().expect("a program that exists").display().to_string();
        let app = &mut auto.remote.rig.app;
        app.config.agent_commands.insert("claude".into(), installed);
        crate::test_util::git(&app.projects[0].path, &["init", "-q"]);
        let run = json!({ "name": "Five", "prompt": "x", "project": auto.project(), "when_free": true });

        let queued = auto.asks("flow-run", &run).expect("queued");
        auto.drive();
        auto.remote.rig.app.refresh_at(Instant::now(), crate::time::now());

        assert_eq!(queued["reason"], json!("this computer has 1 GB free and the flow needs 5 GB"));
        let listed = auto.listed(queued["queued"].as_u64().expect("an id"));
        assert_eq!((&listed["state"], &listed["machine"]), (&json!("pending"), &json!("this computer")));
        assert_eq!(listed["waiting"]["why"], json!("needs 5 GB · best: this computer 1 GB"));
        assert_eq!(auto.relayed("flow-run"), [] as [Value; 0]);
    }

    #[cfg(unix)]
    #[test]
    fn an_entry_for_this_computer_starts_when_its_memory_cannot_be_read() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let app = &mut auto.remote.rig.app;
        app.machines.memory.read = || Err(std::io::Error::other("no reading"));
        app.config.agent_commands.insert("claude".into(), "/bin/sh".into());
        app.set_queue_area(AREA);
        let entry = json!({
            "when": "free", "machine": "This Computer", "project": auto.project(), "prompt": "x", "agent": "claude"
        });
        let added = auto.asks("queue", &json!({ "action": "add", "entry": entry })).expect("added");
        let id = added["id"].as_u64().expect("an id");
        assert_eq!(auto.listed(id)["machine"], json!("this computer"));

        auto.drive();

        assert_eq!(auto.listed(id)["state"], json!("starting"));
        assert_eq!(auto.relayed("start"), [] as [Value; 0]);
    }

    #[test]
    fn first_puts_an_entry_at_the_head_of_the_line() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let one = auto.waits("16GB");
        let two = auto.waits("16GB");

        auto.asks("queue", &json!({ "action": "first", "entry": two })).expect("first");
        auto.drive();

        assert_eq!(auto.listed(two)["waiting"]["position"], json!(1));
        assert_eq!(auto.listed(one)["waiting"]["why"], json!(format!("behind queued agent {two}")));
    }

    fn started_there(auto: &mut Auto) -> u64 {
        let id = auto.waits("8GB");
        auto.drive();
        auto.until_started(id);
        id
    }

    fn row_status(auto: &Auto, id: u64) -> String {
        let rows = auto.remote.rig.app.queued_rows();
        rows.into_iter().find(|row| row.id == id).map(|row| row.status).expect("the row")
    }

    #[test]
    fn a_run_there_is_followed_through_the_machine_s_snapshot_and_paused_while_it_is_down() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let id = started_there(&mut auto);
        let pane = PaneInfo { id: TAB + 1, status: Some("working".into()), ..PaneInfo::default() };
        let tab = TabInfo { id: TAB, panes: vec![pane], ..TabInfo::default() };
        let held = &mut auto.remote.rig.app.machines.held_mut()[0];
        let seen = held.seen.as_mut().expect("the machine's snapshot");
        seen.projects[0].workspaces[0].tabs = vec![tab];

        assert_eq!(row_status(&auto, id), "started on vps · working");

        let down = crate::machines::Status { state: crate::machines::State::Unreachable, ..Default::default() };
        auto.remote.rig.app.machines.set_status(0, down);

        assert_eq!(row_status(&auto, id), "started on vps · paused while vps is unreachable");
    }

    #[rstest]
    #[case::a_time(json!({ "when": "free", "at": "14:30", "prompt": "x" }), "an entry that waits for room has no time")]
    #[case::a_repeat(json!({ "when": "free", "repeat": "2h", "prompt": "x" }), "a routine has its own times")]
    #[case::a_machine_alone(json!({ "machine": "vps", "prompt": "x" }), "--machine goes with --when free")]
    #[case::another_kind(json!({ "when": "later", "prompt": "x" }), "`when` takes free")]
    fn refuses_what_does_not_go_with_waiting(#[case] entry: Value, #[case] why: &str) {
        let mut auto = auto(roomy, vec![web_shop()]);

        let (_, message) = auto.asks("queue", &json!({ "action": "add", "entry": entry })).expect_err("refused");

        assert!(message.starts_with(why), "{message}");
    }

    #[test]
    fn refuses_a_machine_it_does_not_know() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let project = auto.project();
        let entry =
            json!({ "when": "free", "machine": "nowhere", "project": project, "prompt": "x", "agent": "claude" });

        let (code, _) = auto.asks("queue", &json!({ "action": "add", "entry": entry })).expect_err("refused");

        assert_eq!(code, "not-found");
    }

    fn two_waiting() -> Auto {
        let mut auto = auto(roomy, vec![web_shop()]);
        auto.remote.rig.app.config.default_memory = "16GB".into();
        auto.remote.rig.app.set_queue_area(AREA);
        let project = auto.project();
        for _ in 0..2 {
            let entry = json!({ "when": "free", "project": project, "prompt": "fix it", "agent": "claude" });
            let text =
                json!({"contract": 1, "command": "queue", "args": {"action": "add", "entry": entry}}).to_string();
            auto.remote.rig.app.request(CLIENT, &text, Some(AREA), Instant::now());
        }
        auto
    }

    #[test]
    fn counts_the_entries_waiting_for_room_and_opens_the_queue_on_a_click() {
        let mut auto = two_waiting();
        let areas = app_areas(&auto.remote.rig.app);
        let button = ui::queue_button(areas.more, 2, None);

        let drawn = render(&mut auto.remote.rig.app, AREA).backend().to_string();
        assert!(drawn.contains("queue 2"), "{drawn}");

        click(&mut auto.remote.rig.app, button.as_position());
        assert!(matches!(auto.remote.rig.app.overlay, Some(Overlay::QueueList(_))));
    }

    #[test]
    fn give_the_footer_to_critical_pressure_and_stay_in_the_more_menu() {
        let mut auto = two_waiting();
        let app = &mut auto.remote.rig.app;
        app.machines.pressure.read =
            |_, _| Readings::Given(PressureInfo { memory: Level::Critical, cpu: Level::Normal });
        app.watch_pressure(Instant::now() + Duration::from_secs(60));

        let drawn = render(app, AREA).backend().to_string();
        assert!(drawn.contains("mem critical") && !drawn.contains("queue 2"), "{drawn}");

        let more = ui::more_button(app_areas(app).more);
        click(app, more.as_position());
        let drawn = render(app, AREA).backend().to_string();
        assert!(drawn.contains("queue · 2 waiting"), "{drawn}");
    }
}

mod the_start_flow_dialog {
    use super::*;

    fn with_flows(auto: &mut Auto) {
        auto.save_flows(&[("Small", "2GB"), ("Big", "12GB")]);
    }

    fn open_on(auto: &mut Auto, name: &str) {
        let app = &mut auto.remote.rig.app;
        let start = app.start_flow_here();
        app.open_start_flow(start);
        let Some(Overlay::StartFlow { start, .. }) = &mut app.overlay else { panic!("Start flow is not open") };
        let at = start.flows.iter().position(|saved| saved.flow.name == name).expect("the flow is listed");
        start.select(at);
    }

    fn wheel_to(auto: &mut Auto, name: &str) {
        let Some(Overlay::StartFlow { start, .. }) = &mut auto.remote.rig.app.overlay else {
            panic!("Start flow is not open")
        };
        let at = start.flows.iter().position(|saved| saved.flow.name == name).expect("the flow is listed");
        let delta = isize::try_from(at).expect("small") - isize::try_from(start.cursor).expect("small");
        start.scroll_list(delta);
    }

    fn choose_auto(auto: &mut Auto) {
        let app = &mut auto.remote.rig.app;
        let Some(Overlay::StartFlow { start, .. }) = &mut app.overlay else { panic!("Start flow is not open") };
        let at = start.run_on.as_ref().map(|run_on| run_on.targets.len());
        start.choose_machine(at);
        settle(auto);
    }

    fn settle(auto: &mut Auto) {
        let app = &mut auto.remote.rig.app;
        app.follow_start_flow_run_on();
        auto.remote.rig.until("auto settles", |app| {
            matches!(&app.overlay, Some(Overlay::StartFlow { start, .. })
                if start.run_on.as_ref().is_some_and(|run_on| !run_on.auto.wanted))
        });
    }

    fn row(auto: &Auto) -> (Option<String>, Option<(String, bool)>) {
        let Some(Overlay::StartFlow { start, .. }) = &auto.remote.rig.app.overlay else {
            panic!("Start flow is not open")
        };
        let run_on = start.run_on.as_ref().expect("the run on row");
        (run_on.machine().map(|target| target.name.clone()), run_on.auto.note.clone())
    }

    #[test]
    fn counts_the_selected_flow_s_memory_and_picks_again_when_the_flow_changes() {
        let mut auto = auto(roomy, vec![web_shop()]);
        with_flows(&mut auto);
        open_on(&mut auto, "Big");

        choose_auto(&mut auto);

        let refused = ("no machine has 12 GB free (best: vps, 11 GB)".to_string(), true);
        assert_eq!(row(&auto), (None, Some(refused)));

        wheel_to(&mut auto, "Small");
        settle(&mut auto);

        let picked = ("auto → vps (11 GB free, needs 2 GB)".to_string(), false);
        assert_eq!(row(&auto), (Some("vps".to_string()), Some(picked)));
    }

    fn line(auto: &Auto) -> Option<String> {
        let Some(Overlay::StartFlow { start, .. }) = &auto.remote.rig.app.overlay else {
            panic!("Start flow is not open")
        };
        start.tight.clone()
    }

    fn choose(auto: &mut Auto, at: Option<usize>) {
        let app = &mut auto.remote.rig.app;
        let Some(Overlay::StartFlow { start, .. }) = &mut app.overlay else { panic!("Start flow is not open") };
        assert!(start.choose_machine(at), "the choice moved");
        app.start_flow_run_on_chosen();
    }

    #[test]
    fn says_there_is_no_room_here_only_while_this_computer_is_chosen() {
        let mut auto = auto(roomy, vec![web_shop()]);
        with_flows(&mut auto);
        auto.remote.rig.app.config.default_flow = "Big".into();
        open_on(&mut auto, "Big");
        let short = Some("needs 12 GB, 6 GB free here".to_string());
        assert_eq!(line(&auto), short);

        choose(&mut auto, Some(0));
        assert_eq!(line(&auto), None);

        choose(&mut auto, None);
        assert_eq!(line(&auto), short);
    }
}

mod a_machine_s_pressure {
    use super::*;
    use crate::app::machine_memory::PRESSURE_FOR;

    fn listed(answer: fn(&str) -> Value) -> Value {
        listed_after(answer, Duration::ZERO)["pressure"].clone()
    }

    fn listed_after(answer: fn(&str) -> Value, age: Duration) -> Value {
        let mut auto = auto(answer, vec![web_shop()]);
        let project = auto.project();
        auto.start(&json!({ "machine": "auto", "project": project })).expect("started");
        let held = &mut auto.remote.rig.app.machines.held_mut()[0];
        let (_, read_at) = held.cache.memory.read.as_mut().expect("the reading");
        *read_at -= age;
        let listed = auto.ask_at("machines", &json!({ "action": "list" }), Instant::now()).expect("listed");
        listed["machines"][0].clone()
    }

    #[test]
    fn comes_with_its_memory_reading() {
        assert_eq!(listed(under_pressure), json!({ "memory": "high", "cpu": "normal" }));
    }

    #[test]
    fn goes_once_its_reading_is_old_but_the_memory_stays() {
        let machine = listed_after(under_pressure, PRESSURE_FOR);

        assert_eq!(machine["pressure"], Value::Null);
        assert_eq!(machine["memory"]["available"], json!(11 * GB));
    }

    #[test]
    fn of_an_older_machine_reads_as_unknown() {
        assert_eq!(listed(roomy), json!({ "memory": "unknown", "cpu": "unknown" }));
    }
}
