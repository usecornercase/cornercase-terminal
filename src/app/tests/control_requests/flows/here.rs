use std::collections::BTreeMap;

use rstest::rstest;
use serde_json::Value;

use super::*;
use crate::accounts;
use crate::agents::Known;
use crate::control::{Machines, QueueAdd};
use crate::os::memory::Memory;
use crate::queue::{Entry, State as QueueState};
use crate::text::GB;

const SHORT: &str = "this computer has 1 GB free and the flow needs 4 GB";
const CHOICES: &str = "; it starts anyway: --when-free waits for room, --ignore-memory skips this check";

fn cramp(team: &mut Team) {
    team.app.machines.memory.read = || Ok(Memory { total: 16 * GB, available: GB });
}

fn free(team: &mut Team) {
    team.app.machines.memory.read = || Ok(Memory { total: 64 * GB, available: 48 * GB });
}

fn cramped() -> Team {
    let mut team = Team::new();
    cramp(&mut team);
    team
}

fn plain() -> wire::FlowRun {
    wire::FlowRun { name: "Pair".into(), prompt: "Fix the login form".into(), ..wire::FlowRun::default() }
}

fn waiting() -> wire::FlowRun {
    wire::FlowRun { when_free: true, ..plain() }
}

fn given(team: &mut Team, run: wire::FlowRun) -> Value {
    ask(&mut team.app, None, Command::FlowRun(run));
    match answered(&mut team.app, &team.rx, "the flow run is answered") {
        Response::Ok(value) => value,
        Response::Error(message) => panic!("the flow did not start: {message}"),
    }
}

fn queued(team: &mut Team, run: wire::FlowRun) -> Entry {
    let answer = given(team, run);
    let id = answer["queued"].as_u64().unwrap_or_else(|| panic!("not queued: {answer}"));
    team.app.panels.queued.queue().entry(id).cloned().expect("the entry")
}

fn until_started(team: &mut Team, id: u64) -> Entry {
    let Team { app, rx, .. } = team;
    let started = |app: &App| {
        app.panels.queued.queue().entry(id).is_some_and(|entry| matches!(entry.state, QueueState::Started { .. }))
    };
    wait_until_within("the entry starts", STARTING, || {
        drain(app, rx);
        app.refresh(Instant::now());
        started(app)
    });
    app.panels.queued.queue().entry(id).cloned().expect("the entry")
}

mod without_room {
    use super::*;

    #[test]
    fn a_plain_run_starts_with_a_warning() {
        let mut team = cramped();

        let answer = given(&mut team, plain());

        assert_eq!(answer["warning"], json!(format!("{SHORT}{CHOICES}")));
        assert_eq!(team.app.runs.all().len(), 1);
    }

    #[test]
    fn a_run_on_an_issue_starts_with_a_warning() {
        let (mut team, _gh) = on_an_issue();
        cramp(&mut team);

        let run = wire::FlowRun { prompt: String::new(), issue: Some("#7".into()), ..plain() };
        let answer = given(&mut team, run);

        assert_eq!(answer["warning"], json!(format!("{SHORT}{CHOICES}")));
        assert_eq!(answer["branch"], json!("issue-7-fix-the-login"));
    }

    #[test]
    fn ignoring_the_memory_starts_it_with_no_warning() {
        let mut team = cramped();

        let answer = given(&mut team, wire::FlowRun { ignore_memory: true, ..plain() });

        assert_eq!((answer.get("warning"), team.app.runs.all().len()), (None, 1));
    }

    #[test]
    fn a_run_counts_the_one_still_making_its_worktree() {
        let mut team = Team::new();
        ask(&mut team.app, None, Command::FlowRun(plain()));
        assert!(team.app.runs.all().is_empty());
        let second = wire::FlowRun { prompt: "Fix the logout".into(), ..plain() };
        let text = json!({"command": "flow-run", "args": second}).to_string();

        team.app.request(CLIENT + 1, &text, Some(AREA), Instant::now());

        let mut told = Vec::new();
        wait_until_within("both are answered", STARTING, || {
            drain(&mut team.app, &team.rx);
            told.extend(team.app.take_answers());
            told.len() == 2
        });
        let warned = |client: u64| told.iter().any(|(id, text)| *id == client && text.contains("has 2 GB free"));
        assert_eq!((warned(CLIENT), warned(CLIENT + 1)), (false, true), "{told:?}");
    }

    #[test]
    fn a_refused_run_leaves_no_warning_for_the_next_answer() {
        let mut team = cramped();
        team.app.config.agent_commands.insert("claude".into(), "/nonexistent/claude".into());
        let refused = error(now(&mut team.app, None, Command::FlowRun(plain())));
        assert!(refused.contains("cannot find on its PATH"), "{refused}");

        let listed = value(&mut team.app, None, Command::Machines(Machines::List));

        assert_eq!(listed.get("warning"), None);
    }
}

#[test]
fn memory_that_cannot_be_read_neither_warns_nor_queues() {
    let mut team = Team::new();
    team.app.machines.memory.read = || Err(std::io::Error::other("no reading"));

    let answer = given(&mut team, plain());
    assert_eq!(answer.get("warning"), None);
    let answer = given(&mut team, wire::FlowRun { prompt: "Fix the logout".into(), ..waiting() });

    assert_eq!((answer.get("queued"), team.app.runs.all().len()), (None, 2));
}

fn wait_on(team: &mut Team, machine: &str) -> u64 {
    let add = QueueAdd {
        zone: "UTC".into(),
        when: Some("free".into()),
        machine: Some(machine.into()),
        flow: Some("Pair".into()),
        prompt: Some("Fix the logout".into()),
        project: Some(team.app.projects[0].id),
        ..QueueAdd::default()
    };
    let answer = team.app.add_queue_request(None, None, None, &add).expect("queued").expect("an answer");
    answer["id"].as_u64().expect("an id")
}

#[rstest]
#[case::any_machine("auto", "starts on the machine with room, in turn")]
#[case::this_computer("this computer", "starts on this computer when it has room, in turn")]
fn the_queue_form_says_where_a_waiting_entry_starts(#[case] machine: &str, #[case] hint: &str) {
    let mut team = cramped();
    let id = wait_on(&mut team, machine);

    team.app.new_queue_form(Some(id));

    let screen = render(&mut team.app, AREA).backend().to_string();
    assert!(screen.contains(hint), "{screen}");
}

#[test]
fn memory_that_cannot_be_read_never_puts_a_run_behind_the_line() {
    let mut team = cramped();
    wait_on(&mut team, "auto");
    team.app.machines.memory.read = || Err(std::io::Error::other("no reading"));

    let answer = given(&mut team, waiting());

    assert_eq!((answer.get("queued"), team.app.runs.all().len()), (None, 1));
    assert_eq!(team.app.panels.queued.queue().waiting().len(), 1);
}

mod waiting_for_room {
    use super::*;

    #[test]
    fn starts_at_once_with_room() {
        let mut team = Team::new();

        let answer = given(&mut team, waiting());

        assert_eq!((answer.get("queued"), answer.get("warning")), (None, None));
        assert_eq!(team.app.runs.all().len(), 1);
    }

    #[test]
    fn says_why_it_was_queued_and_starts_here_once_there_is_room() {
        let mut team = cramped();

        let answer = given(&mut team, wire::FlowRun { worktree: Some("login".into()), ..waiting() });

        assert_eq!(answer["reason"], json!(SHORT));
        assert!(team.app.runs.all().is_empty());
        let id = answer["queued"].as_u64().expect("an id");
        team.app.refresh(Instant::now());
        assert_eq!(team.app.panels.queued.queue().entry(id).map(|entry| &entry.state), Some(&QueueState::Pending));

        free(&mut team);
        let entry = until_started(&mut team, id);

        assert_eq!(entry.task.machine.as_deref(), Some("this computer"));
        assert_eq!(entry.task.place.branch.as_deref(), Some("login"));
        assert_eq!(team.app.runs.all()[0].task, "Fix the login form");
    }

    #[test]
    fn keeps_waiting_while_your_flows_cannot_be_read_and_starts_once_they_can() {
        let mut team = cramped();
        let entry = queued(&mut team, waiting());
        let flows = paths::flows(&team.config.path().join("config.json"));
        let aside = team.config.path().join("flows aside");
        std::fs::rename(&flows, &aside).expect("move the flows aside");
        std::fs::write(&flows, "not a folder").expect("a file where the flows were");
        free(&mut team);
        let why = |app: &App| app.panels.queued.waits.get(&entry.id).map(|waiting| waiting.why.clone());

        wait_until_within("it says why it waits", STARTING, || {
            drain(&mut team.app, &team.rx);
            team.app.refresh(Instant::now());
            why(&team.app).is_some_and(|why| why.starts_with("cannot look for the flow `Pair`"))
        });

        let state = team.app.panels.queued.queue().entry(entry.id).map(|entry| entry.state.clone());
        assert_eq!(state, Some(QueueState::Pending), "{:?}", why(&team.app));
        std::fs::remove_file(&flows).expect("remove the file");
        std::fs::rename(&aside, &flows).expect("bring the flows back");
        until_started(&mut team, entry.id);
        assert_eq!(team.app.runs.all()[0].task, "Fix the login form");
    }

    #[test]
    fn joins_the_line_behind_an_entry_already_waiting() {
        let mut team = cramped();
        let first = queued(&mut team, waiting());
        team.app.panels.queued.waits.clear();
        free(&mut team);

        let text = json!({"command": "flow-run", "args": waiting()}).to_string();
        team.app.request(CLIENT, &text, Some(AREA), Instant::now());
        let Response::Ok(answer) = answers(&mut team.app).remove(0) else { panic!("refused") };

        assert_eq!(answer["reason"], json!(format!("queued agent {} is already waiting for room", first.id)));
    }

    #[test]
    fn a_run_on_an_issue_keeps_its_branch_its_name_and_its_prompt() {
        let (mut team, _gh) = on_an_issue();
        cramp(&mut team);
        let run = wire::FlowRun { issue: Some("#7".into()), workspace_name: Some("Login".into()), ..waiting() };

        let entry = queued(&mut team, run);

        let task = &entry.task;
        assert_eq!((task.label.as_str(), task.prompt.as_str()), ("Login", "Fix the login form"));
        assert_eq!(task.place.branch.as_deref(), Some("issue-7-fix-the-login"));
        free(&mut team);
        until_started(&mut team, entry.id);
        let run = &team.app.runs.all()[0];
        let workspace = team.app.projects.workspace_by(run.workspace).expect("the run's workspace");
        assert_eq!(workspace.name.as_deref(), Some("Login"));
    }

    #[rstest]
    #[case::a_machine(wire::FlowRun { machine: Some("vps".into()), ..waiting() }, "queue add --when free --machine")]
    #[case::auto(wire::FlowRun { machine: Some("auto".into()), ..waiting() }, "`machine`")]
    #[case::ignoring_memory(wire::FlowRun { ignore_memory: true, ..waiting() }, "`ignore_memory`")]
    #[case::focus(wire::FlowRun { focus: true, ..waiting() }, "`focus`")]
    #[case::closing_when_merged(wire::FlowRun { close_when_merged: true, ..waiting() }, "`close_when_merged`")]
    #[case::folded(wire::FlowRun { folded: true, ..waiting() }, "`folded`")]
    fn refuses_what_the_queue_does_not_keep(#[case] run: wire::FlowRun, #[case] named: &str) {
        let mut team = cramped();

        let refused = call(&mut team.app, "flow-run", &json!(run)).expect_err("refused");

        assert_eq!(refused.code, "malformed");
        assert!(refused.message.contains(named), "{}", refused.message);
        assert_eq!(team.app.panels.queued.queue().entries, []);
    }

    #[rstest]
    #[case::an_agent_that_is_missing("Pair", None, "cannot find on its PATH")]
    #[case::the_default_branch("Pair", Some("main"), "pick another branch")]
    fn says_now_what_would_fail_later(#[case] flow: &str, #[case] branch: Option<&str>, #[case] why: &str) {
        let mut team = cramped();
        if branch.is_none() {
            team.app.config.agent_commands.insert("claude".into(), "/nonexistent/claude".into());
        }
        let run = wire::FlowRun { name: flow.into(), worktree: branch.map(Into::into), ..waiting() };

        let refused = error(now(&mut team.app, None, Command::FlowRun(run)));

        assert!(refused.contains(why), "{refused}");
        assert_eq!(team.app.panels.queued.queue().entries, []);
    }

    fn with_accounts(team: &mut Team) {
        let dir = team.config.path().join("accounts");
        for name in ["home", "work"] {
            accounts::add(&dir, Known::Claude, name, None).expect("the account");
        }
        team.app.set_accounts_dir(&dir);
        team.app.config.active_accounts = BTreeMap::from([("claude".to_string(), "work".to_string())]);
    }

    #[rstest]
    #[case::the_selected_one(Some("work"), None, "work")]
    #[case::a_chosen_one(Some("work"), Some("home"), "home")]
    #[case::its_own_login(Some("work"), Some(""), "")]
    #[case::its_own_login_by_default(None, None, "")]
    #[case::its_own_login_chosen_and_by_default(None, Some(""), "")]
    fn keeps_the_accounts_of_when_it_was_asked(
        #[case] selected: Option<&str>,
        #[case] chosen: Option<&str>,
        #[case] kept: &str,
    ) {
        let mut team = cramped();
        with_accounts(&mut team);
        team.app.config.active_accounts =
            selected.map(|name| ("claude".to_string(), name.to_string())).into_iter().collect();
        let accounts = chosen.map(|name| ("claude".to_string(), name.to_string())).into_iter().collect();

        let entry = queued(&mut team, wire::FlowRun { accounts, ..waiting() });

        assert_eq!(entry.task.accounts, BTreeMap::from([("claude".to_string(), kept.to_string())]));
        team.app.config.active_accounts = BTreeMap::from([("claude".to_string(), "home".to_string())]);
        free(&mut team);
        until_started(&mut team, entry.id);
        let pane = team.app.runs.all()[0].members[0].pane;
        let used = pane_account(&team.app, pane);
        assert_eq!(used.as_deref().unwrap_or_default(), kept);
    }

    fn pane_account(app: &App, id: u64) -> Option<String> {
        pane(app, id).accounts().name(Known::Claude).map(String::from)
    }

    #[test]
    fn its_account_cannot_be_removed() {
        let mut team = cramped();
        with_accounts(&mut team);
        let accounts = BTreeMap::from([("claude".to_string(), "home".to_string())]);
        let entry = queued(&mut team, wire::FlowRun { accounts, ..waiting() });

        let used = team.app.account_in_use(Known::Claude, "home").expect("in use").message();

        assert!(used.contains(&format!("queue entry {} (", entry.id)), "{used}");
    }

    #[test]
    fn an_edit_keeps_the_computer_and_the_name_until_it_moves() {
        let (mut team, _gh) = on_an_issue();
        cramp(&mut team);
        let entry = queued(&mut team, wire::FlowRun { issue: Some("#7".into()), ..waiting() });
        let edit = QueueAdd { when: Some("free".into()), prompt: Some("Fix it all".into()), ..QueueAdd::default() };
        let task = |team: &Team| team.app.panels.queued.queue().entry(entry.id).expect("the entry").task.clone();

        team.app.add_queue_request(None, None, Some(entry.id), &edit).expect("edited");

        let edited = task(&team);
        assert_eq!(edited.prompt, "Fix it all");
        assert_eq!(edited.machine.as_deref(), Some("this computer"));
        assert_eq!(edited.workspace_name.as_deref(), Some("#7 Fix the login"));

        let moved = QueueAdd { machine: Some("auto".into()), ..edit };
        team.app.add_queue_request(None, None, Some(entry.id), &moved).expect("moved");

        let moved = task(&team);
        assert_eq!((moved.machine.as_deref(), moved.workspace_name), (Some("auto"), None));
    }

    #[rstest]
    #[case::with_a_time(json!({ "at": "in 2h", "prompt": "x", "workspace_name": "Login" }))]
    #[case::on_any_machine(json!({ "when": "free", "flow": "Pair", "prompt": "x", "workspace_name": "Login" }))]
    #[case::without_a_flow(
        json!({ "when": "free", "machine": "this computer", "agent": "claude", "prompt": "x", "workspace_name": "Login" })
    )]
    fn only_a_flow_that_waits_here_names_its_workspace(#[case] entry: Value) {
        let mut team = cramped();

        let refused =
            call(&mut team.app, "queue", &json!({ "action": "add", "entry": entry })).expect_err("a name refused");

        assert_eq!(refused.code, "malformed", "{}", refused.message);
        assert!(refused.message.starts_with("`workspace_name` names"), "{}", refused.message);
    }
}
