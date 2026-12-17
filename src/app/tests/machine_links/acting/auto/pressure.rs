use super::*;
use crate::app::machine_memory::PRESSURE_FOR;

fn under(available: u64, memory: &str, cpu: &str) -> Value {
    let mut listed = with_free(available);
    listed["here"]["pressure"] = json!({ "memory": memory, "cpu": cpu });
    listed
}

fn under_pressure(command: &str) -> Value {
    match command {
        "machines" => under(11 * GB, "high", "normal"),
        command => roomy(command),
    }
}

fn cpu_high(command: &str) -> Value {
    match command {
        "machines" => under(11 * GB, "normal", "high"),
        command => roomy(command),
    }
}

fn cpu_critical(command: &str) -> Value {
    match command {
        "machines" => under(11 * GB, "normal", "critical"),
        command => roomy(command),
    }
}

fn calm_and_small(command: &str) -> Value {
    match command {
        "machines" => under(4 * GB, "normal", "normal"),
        command => roomy(command),
    }
}

fn given(cpu: Level) -> Readings {
    Readings::Given(PressureInfo { memory: Level::Normal, cpu })
}

impl Auto {
    fn press_here(&mut self, read: crate::host::pressure::Reader, after: Duration) {
        let app = &mut self.remote.rig.app;
        app.machines.pressure.read = read;
        app.watch_pressure(Instant::now() + after);
    }

    fn calm_there(&mut self) {
        let held = &mut self.remote.rig.app.machines.held_mut()[0];
        let (info, _) = held.cache.memory.read.as_mut().expect("the reading");
        info.pressure = Some(PressureInfo { memory: Level::Normal, cpu: Level::Normal });
    }
}

mod auto_picks {
    use super::*;

    #[test]
    fn a_calm_machine_over_a_busy_one_with_more_room() {
        let mut auto = auto(calm_and_small, vec![web_shop()]);
        auto.remote.rig.app.config.default_memory = "2GB".into();
        auto.press_here(|_, _| given(Level::High), Duration::from_secs(60));
        let project = auto.project();

        let answer = auto.start(&json!({ "machine": "auto", "project": project })).expect("started");

        assert_eq!(
            (&answer["machine"], &answer["auto"]),
            (&json!("vps"), &json!("auto → vps (4 GB free, cpu normal)"))
        );
    }

    #[test]
    fn never_a_machine_whose_cpu_is_critical() {
        let mut auto = auto(cpu_critical, vec![web_shop()]);
        auto.cramp_here();
        let project = auto.project();

        let (code, message) = auto.start(&json!({ "machine": "auto", "project": project })).expect_err("no room");

        assert_eq!(code, "no-room");
        assert_eq!(message, "no machine has 4 GB free (best: this computer, 1 GB) · vps cpu critical");
        assert_eq!(auto.commands(), ["machines"]);
    }

    #[test]
    fn a_machine_that_reports_no_levels_by_its_room() {
        let mut auto = auto(roomy, vec![web_shop()]);
        auto.press_here(|_, _| given(Level::High), Duration::from_secs(60));
        let project = auto.project();

        let answer = auto.start(&json!({ "machine": "auto", "project": project })).expect("started");

        assert_eq!(answer["auto"], json!("auto → vps (11 GB free)"));
    }
}

mod a_named_machine {
    use super::*;

    fn five() -> Value {
        json!({ "name": "Five", "prompt": "x", "project": 1, "machine": "vps" })
    }

    #[test]
    fn whose_cpu_is_critical_starts_with_a_warning() {
        let mut auto = auto(cpu_critical, vec![web_shop()]).with_five();

        let answer = auto.flow_run(&five(), Instant::now()).expect("started");

        assert_eq!(answer["warning"], json!("vps's cpu is critical; the flow starts there anyway"));
        assert_eq!(auto.relayed("flow-run").len(), 1);
    }

    #[test]
    fn whose_cpu_is_high_starts_without_one() {
        let mut auto = auto(cpu_high, vec![web_shop()]).with_five();

        let answer = auto.flow_run(&five(), Instant::now()).expect("started");

        assert_eq!(answer.get("warning"), None);
    }
}

mod the_queue {
    use super::*;

    fn waiting_for(auto: &mut Auto, machine: &str) -> u64 {
        auto.remote.rig.app.set_queue_area(AREA);
        let project = auto.project();
        let entry = json!({ "when": "free", "machine": machine, "project": project, "prompt": "x", "agent": "claude" });
        let added = auto.asks("queue", &json!({ "action": "add", "entry": entry })).expect("added");
        added["id"].as_u64().expect("an id")
    }

    fn row_status(auto: &Auto, id: u64) -> String {
        let rows = auto.remote.rig.app.queued_rows();
        rows.into_iter().find(|row| row.id == id).map(|row| row.status).expect("the row")
    }

    #[test]
    fn holds_an_entry_while_the_machine_with_room_is_critical_and_starts_it_once_calm() {
        let mut auto = auto(cpu_critical, vec![web_shop()]);
        auto.cramp_here();
        let id = auto.waits("8GB");

        auto.drive();

        let listed = auto.listed(id);
        assert_eq!(listed["state"], json!("pending"));
        assert_eq!(listed["waiting"]["why"], json!("needs 8 GB · best: this computer 1 GB · vps cpu critical"));
        assert_eq!(
            listed["waiting"]["pressure"],
            json!([{ "machine": "vps", "resource": "cpu", "level": "critical" }])
        );
        assert!(row_status(&auto, id).ends_with("vps cpu critical"), "{}", row_status(&auto, id));
        assert_eq!(auto.relayed("start"), [] as [Value; 0]);

        auto.calm_there();
        auto.drive();
        auto.until_started(id);

        let entry = auto.remote.rig.app.panels.queued.queue().entry(id).expect("the entry").clone();
        assert_eq!(entry.there.map(|there| there.machine).as_deref(), Some("vps"));
    }

    #[test]
    fn a_wait_without_pressure_lists_none() {
        let mut auto = auto(roomy, vec![web_shop()]);
        let id = auto.waits("16GB");

        auto.drive();

        assert_eq!(auto.listed(id)["waiting"].get("pressure"), None);
    }

    #[test]
    fn starts_now_on_a_critical_machine_when_asked() {
        let mut auto = auto(cpu_critical, vec![web_shop()]);
        let id = waiting_for(&mut auto, "vps");
        auto.drive();
        assert_eq!(auto.listed(id)["waiting"]["why"], json!("needs 4 GB · vps cpu critical"));

        auto.asks("queue", &json!({ "action": "run", "entry": id })).expect("started now");

        auto.until_started(id);
        assert_eq!(auto.relayed("start").len(), 1);
    }

    #[cfg(unix)]
    #[rstest]
    #[case::with_its_memory_read(true)]
    #[case::with_its_memory_unread(false)]
    fn holds_an_entry_for_this_computer_while_it_is_critical(#[case] read: bool) {
        let mut auto = auto(roomy, vec![web_shop()]);
        let app = &mut auto.remote.rig.app;
        if !read {
            app.machines.memory.read = || Err(std::io::Error::other("no reading"));
        }
        app.config.agent_commands.insert("claude".into(), "/bin/sh".into());
        auto.press_here(|_, _| given(Level::Critical), Duration::from_secs(60));
        let id = waiting_for(&mut auto, "this computer");

        auto.drive();

        let listed = auto.listed(id);
        assert_eq!(listed["state"], json!("pending"));
        assert!(
            listed["waiting"]["why"].as_str().is_some_and(|why| why.ends_with("this computer cpu critical")),
            "{listed}"
        );

        auto.press_here(|_, _| given(Level::Normal), Duration::from_secs(120));
        auto.drive();

        assert_ne!(auto.listed(id)["state"], json!("pending"));
        assert_eq!(auto.relayed("start"), [] as [Value; 0]);
    }
}

mod a_machine_s_pressure {
    use super::*;

    fn listed(answer: fn(&str) -> Value) -> Value {
        listed_after(answer, Duration::ZERO)["pressure"].clone()
    }

    fn listed_after(answer: fn(&str) -> Value, age: Duration) -> Value {
        let mut auto = auto(answer, vec![web_shop()]);
        auto.cramp_here();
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
