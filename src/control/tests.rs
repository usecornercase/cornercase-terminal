use crate::issues::Secret;
use crate::state::Section;
use serde_json::{Value, json};

use super::contract::unknown_fields;
use super::*;

fn read(pane: u64) -> Command {
    Command::Read(Read { pane: Some(pane), ..Read::default() })
}

#[test]
fn a_request_names_its_command_next_to_its_arguments() {
    let request = Request {
        caller: Some(7),
        server: Some("1-2".into()),
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: read(3),
    };

    let sent = serde_json::to_value(&request).expect("json");

    assert_eq!(
        sent,
        json!({"caller": 7, "server": "1-2", "command": "read", "args": {"pane": 3, "tab": null, "lines": null}})
    );
}

#[test]
fn fields_from_a_newer_command_are_ignored() {
    let text = r#"{"caller": 7, "command": "read", "args": {"pane": 3, "colour": "red"}, "sent_at": 1}"#;

    let request: Request = serde_json::from_str(text).expect("a request");

    assert_eq!(
        request,
        Request {
            caller: Some(7),
            server: None,
            contract: None,
            boot: None,
            view: None,
            bot: None,
            bot_run: None,
            command: read(3)
        }
    );
}

#[test]
fn fields_an_older_command_lacks_take_their_defaults() {
    let request: Request = serde_json::from_str(r#"{"command": "new-tab", "args": {}}"#).expect("a request");

    assert_eq!(request.command, Command::NewTab(NewTab::default()));
}

fn first_commands() -> Vec<Command> {
    vec![
        Command::Status(Status::default()),
        Command::Open(Open::default()),
        Command::NewWorkspace(NewWorkspace::default()),
        Command::NewTab(NewTab::default()),
        Command::Split(Split::default()),
        Command::Start(Start::default()),
        Command::Send(SendText::default()),
        Command::Keys(Keys::default()),
        read(1),
        Command::Wait(Wait::default()),
        Command::Close(Close { item: Item::Tab(1), remove_worktree: false, force: false, unlock: false }),
        Command::Rename(Rename::default()),
        Command::Focus(Focus { item: Item::Pane(1), reveal: None }),
        Command::Notify(Notify::default()),
        Command::Todo(Todo::List),
        Command::WaitSeveral(Wait::default()),
        Command::Events(Events::default()),
        Command::LastMessage(LastMessage::default()),
        Command::RestartWhenIdle(RestartWhenIdle::default()),
        Command::Stats(Stats::default()),
        Command::Away(Away::default()),
        Command::Mark(Mark::default()),
        Command::Queue(Queue::List),
        Command::StartWith(Start::default()),
        Command::FlowList(FlowList::default()),
        Command::FlowRun(FlowRun::default()),
        Command::FlowExport(FlowExport::default()),
        Command::FlowImport(FlowImport::default()),
        Command::Search(Search::default()),
        Command::Contract(Contract::default()),
    ]
}

#[test]
fn a_fold_sends_only_the_half_it_names() {
    let row = Command::Collapse(Fold { item: Some(Item::Group(3)), section: None });
    let section = Command::Expand(Fold { item: None, section: Some(Section::Agents) });

    assert_eq!(
        serde_json::to_value(row).expect("json"),
        json!({"command": "collapse", "args": {"item": {"group": 3}}})
    );
    assert_eq!(
        serde_json::to_value(section).expect("json"),
        json!({"command": "expand", "args": {"section": "agents"}})
    );
}

fn middle_commands() -> Vec<Command> {
    vec![
        Command::StartServer(StartServer::default()),
        Command::Watch(Watch::default()),
        Command::Surface(Surface::default()),
        Command::View(OpenView::default()),
        Command::ViewSet(SetView::default()),
        Command::Input(Input::default()),
        Command::Scroll(Scroll::default()),
        Command::Selection(Selection::default()),
        Command::Resize(Resize::default()),
        Command::Ratio(Ratio::default()),
        Command::Link(Link::default()),
        Command::TodoSend(TodoSend::default()),
        Command::Theme(Theme::default()),
        Command::Go(Go::default()),
        Command::Redraw(Redraw::default()),
        Command::Config(Configure::default()),
        Command::Move(Move { item: Item::Tab(1), before: None, into: None, ungroup: false }),
        Command::MovePane(MovePane::default()),
        Command::Collapse(Fold { item: Some(Item::Group(1)), section: None }),
        Command::Expand(Fold { item: None, section: Some(Section::Agents) }),
        Command::GroupNew(GroupNew::default()),
        Command::GroupStyle(GroupStyle::default()),
        Command::GroupDelete(GroupDelete::default()),
        Command::RemovalCheck(RemovalCheck::default()),
        Command::IssueSources(IssueSources::default()),
        Command::IssueList(IssueList::default()),
        Command::IssueRead(IssueRead::default()),
        Command::IssuePeople(IssuePeople::default()),
        Command::UpdateCheck(UpdateCheck::default()),
        Command::UpdateInstall(UpdateInstall::default()),
    ]
}

fn run_on_a_pane() -> PluginRun {
    PluginRun { plugin: "a".into(), action: "b".into(), revision: 0, item: Some(Item::Pane(1)) }
}

fn last_commands() -> Vec<Command> {
    vec![
        Command::App(AppWatch::default()),
        Command::Changes(Changes::default()),
        Command::ChangesMode(ChangesMode::default()),
        Command::ChangesFile(ChangesFile::default()),
        Command::ChangesGap(ChangesGap::default()),
        Command::ChangesBase(ChangesBase::default()),
        Command::ChangesViewed(ChangesViewed::default()),
        Command::Usage(Usage::default()),
        Command::PluginList(PluginList::default()),
        Command::PluginActions(PluginActions::default()),
        Command::PluginRun(run_on_a_pane()),
        Command::FlowSave(FlowSave::default()),
        Command::FlowDelete(FlowDelete::default()),
        Command::FlowHide(FlowHide::default()),
        Command::FlowRestore(FlowRestore::default()),
        Command::FlowRuns(FlowRunsWatch::default()),
        Command::FlowMessages(FlowMessages::default()),
        Command::FlowFiles(FlowFiles::default()),
        Command::AccountList(AccountList::default()),
        Command::AccountAdd(AccountAdd::default()),
        Command::AccountRemove(AccountRemove::default()),
        Command::ProfileList(ProfileList::default()),
        Command::ProfileNew(ProfileNew::default()),
        Command::ProfileSet(ProfileSet::default()),
        Command::ProfileUse(ProfileUse::default()),
        Command::ProfileDelete(ProfileDelete::default()),
        Command::AccountRename(AccountRename::default()),
        Command::AccountUse(AccountUse::default()),
        Command::CloseAgent(CloseAgent::default()),
        Command::AccountRestart(AccountRestart::default()),
        Command::ChangesDiscard(ChangesDiscard::default()),
        Command::ChangesStage(ChangesStage::default()),
        Command::AgentsClose(AgentsClose::default()),
        Command::AgentsReopen(AgentsReopen::default()),
        Command::AgentsForget(AgentsForget::default()),
        Command::Tour(tour::TourRequest::default()),
        Command::ConfigExport(ConfigExport::default()),
        Command::ConfigImport(ConfigImport::default()),
    ]
}

fn newest_commands() -> Vec<Command> {
    vec![
        Command::FlowDefault(FlowDefault::default()),
        Command::FlowOrder(FlowOrder::default()),
        Command::PluginPopupClose(PluginPopupClose::default()),
        Command::Ports(Ports::default()),
        Command::StopPort(StopPort::default()),
        Command::FilesList(FilesList::default()),
        Command::FilesRead(FilesRead::default()),
        Command::FilesSearch(FilesSearch::default()),
        Command::PasteFile(PasteFile::default()),
        Command::ChangesMergeCheck(ChangesMergeCheck::default()),
        Command::WorktreeSize(WorktreeSize::default()),
        Command::FreeBuilds(FreeBuilds::default()),
        Command::Processes(Processes::default()),
        Command::StopProcess(StopProcess::default()),
        Command::Worktrees(ListWorktrees::default()),
        Command::PullRequest(PullRequestRead::default()),
        Command::Context(ContextRead::default()),
        Command::Recap(RecapAsk::default()),
        Command::Machines(Machines::default()),
        Command::Clone(CloneRepository::default()),
        Command::FocusMachine(FocusMachine { machine: "vps".into(), item: Item::Workspace(1), machine_boot: None }),
        Command::ForumServer(ForumServer { id: "8".into() }),
        Command::Held(HeldRequest { pane: None, tab: None, action: HeldAction::SendNow }),
        Command::RunSetup(RunSetup::default()),
        Command::ConfigPair(ConfigPair { key: "browsers".into(), new_certificate: false }),
        Command::WorktreesRemove(WorktreesRemove::default()),
        Command::FlowCloseWhenMerged(FlowCloseWhenMerged::default()),
        Command::AccountLoginTab(AccountLogin::default()),
        Command::Tunnels(ListTunnels::default()),
        Command::TunnelOpen(TunnelPort::default()),
        Command::TunnelClose(TunnelPort::default()),
        Command::TunnelForget(TunnelPort::default()),
        Command::TunnelHold(TunnelHold::default()),
        Command::QueueShow(QueueShow::default()),
        Command::AgentModels(AgentModels { agent: "opencode".into() }),
        Command::TunnelOrders(TunnelOrders::default()),
        Command::TunnelFailed(TunnelFailed::default()),
        Command::FreeMergedBuilds(FreeMergedBuilds::default()),
    ]
}

fn latest_commands() -> Vec<Command> {
    vec![Command::Bot(bots::BotRequest::List)]
}

fn phone_commands() -> Vec<Command> {
    vec![Command::AppRoutes(AppRoutes::default()), Command::FlowSync(FlowSync::default())]
}

fn persona_commands() -> Vec<Command> {
    vec![
        Command::PersonaList(persona::PersonaList::default()),
        Command::PersonaImport(persona::PersonaImport::default()),
        Command::PersonaRemove(persona::PersonaRemove::default()),
        Command::PersonaSave(persona::PersonaSave::default()),
        Command::PersonaShow(persona::PersonaShow::default()),
    ]
}

fn reading_commands() -> Vec<Command> {
    vec![
        Command::PendingQuestion(pending::PendingQuestion::default()),
        Command::ReadMessages(messages::ReadMessages::default()),
        Command::FlowAccount(FlowAccount::default()),
        Command::Heavy(heavy::HeavyRequest::List),
        Command::AgentsSleep(SleepTargets::default()),
        Command::AgentsWake(SleepTargets::default()),
    ]
}

pub(crate) fn every_command() -> Vec<Command> {
    [
        first_commands(),
        middle_commands(),
        last_commands(),
        newest_commands(),
        latest_commands(),
        phone_commands(),
        persona_commands(),
        reading_commands(),
    ]
    .concat()
}

#[test]
fn every_command_is_listed_by_name() {
    let commands = every_command();

    let names: Vec<String> = commands
        .iter()
        .map(|command| {
            let request = Request {
                caller: None,
                server: None,
                contract: None,
                boot: None,
                view: None,
                bot: None,
                bot_run: None,
                command: command.clone(),
            };
            let sent = serde_json::to_value(request).expect("json");
            command_name(&sent).expect("a name").to_string()
        })
        .collect();

    assert_eq!(names, Command::NAMES);
    assert_eq!(commands.iter().map(Command::name).collect::<Vec<_>>(), Command::NAMES);
}

#[test]
fn a_todo_send_names_the_item_and_its_target_and_logs_no_text() {
    let request: Request =
        serde_json::from_str(r#"{"command": "todo-send", "args": {"id": 3, "pane": 5, "force": true}}"#)
            .expect("a request");

    assert_eq!(request.command, Command::TodoSend(TodoSend { id: 3, pane: Some(5), tab: None, force: true }));
    assert_eq!(
        request.command.fields(),
        [
            ("todo", "send".to_string()),
            ("id", "3".to_string()),
            ("pane", "5".to_string()),
            ("force", "true".to_string())
        ]
    );
}

#[test]
fn the_fields_to_log_leave_out_what_is_typed() {
    let secret = "hunter2-marker";
    let commands = [
        Command::Send(SendText { text: Some(secret.into()), enter: true, ..SendText::default() }),
        Command::Keys(Keys { keys: vec![secret.into()], ..Keys::default() }),
        Command::Start(Start { prompt: Some(secret.into()), ..Start::default() }),
        Command::NewTab(NewTab { command: Some(secret.into()), ..NewTab::default() }),
        Command::Split(Split { command: Some(secret.into()), ..Split::default() }),
        Command::Wait(Wait { until: Until::Text(secret.into()), ..Wait::default() }),
        Command::WaitSeveral(Wait { until: Until::Text(secret.into()), panes: vec![3, 4], ..Wait::default() }),
        Command::Notify(Notify { text: secret.into() }),
        Command::Search(Search { query: secret.into(), ..Search::default() }),
        Command::Focus(Focus { item: Item::Pane(1), reveal: Some(Reveal { query: secret.into(), line: Some(3) }) }),
        Command::Todo(Todo::Add(secret.into())),
        Command::Todo(Todo::Edit { id: 3, text: secret.into() }),
        Command::FlowRun(FlowRun { name: "Quick".into(), prompt: secret.into(), ..FlowRun::default() }),
        Command::Input(Input {
            events: vec![terminal::InputEvent::Text(secret.into()), terminal::InputEvent::Paste(secret.into())],
            ..Input::default()
        }),
        Command::Config(Configure::Secret(config::SecretChange { key: "linear".into(), value: Secret(secret.into()) })),
        Command::Config(Configure::Set([("jira_jql".to_string(), Value::String(secret.into()))].into())),
        Command::Config(Configure::Project(config::ProjectChange {
            setup: Some(secret.into()),
            teardown: Some(secret.into()),
            ..config::ProjectChange::default()
        })),
    ];

    for command in commands {
        let fields = command.fields();
        assert!(fields.iter().all(|(_, value)| !value.contains(secret)), "{fields:?}");
    }
}

#[test]
fn a_search_travels_as_its_query_and_logs_only_its_size() {
    let request = Request {
        caller: None,
        server: None,
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: Command::Search(Search { query: "checkout".into(), ..Search::default() }),
    };
    let sent = serde_json::to_string(&request).expect("json");

    assert_eq!(sent, r#"{"caller":null,"server":null,"command":"search","args":{"query":"checkout"}}"#);
    assert_eq!(serde_json::from_str::<Request>(&sent).expect("a request"), request);
    assert_eq!(request.command.fields(), [("bytes", "8".to_string())]);
}

#[test]
fn a_mark_leaves_out_seen_unless_it_asks_for_it() {
    let pending = serde_json::to_string(&Mark { pane: Some(4), ..Mark::default() }).expect("json");
    let seen = serde_json::to_string(&Mark { pane: Some(4), seen: true, ..Mark::default() }).expect("json");

    assert_eq!(pending, r#"{"pane":4,"tab":null,"reviewed":false}"#);
    assert_eq!(seen, r#"{"pane":4,"tab":null,"reviewed":false,"seen":true}"#);
}

#[test]
fn a_focus_from_an_older_command_reveals_nothing() {
    let request: Request =
        serde_json::from_str(r#"{"command":"focus","args":{"item":{"pane":4}}}"#).expect("a request");

    assert_eq!(request.command, Command::Focus(Focus { item: Item::Pane(4), reveal: None }));
}

#[test]
fn a_reveal_travels_as_its_query_and_line_and_logs_only_its_size() {
    let reveal = Reveal { query: "checkout".into(), line: Some(12) };
    let request = Request {
        caller: None,
        server: None,
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: Command::Focus(Focus { item: Item::Pane(4), reveal: Some(reveal) }),
    };
    let sent = serde_json::to_string(&request).expect("json");

    assert_eq!(
        sent,
        r#"{"caller":null,"server":null,"command":"focus","args":{"item":{"pane":4},"reveal":{"query":"checkout","line":12}}}"#
    );
    assert_eq!(serde_json::from_str::<Request>(&sent).expect("a request"), request);
    assert_eq!(
        request.command.fields(),
        [("item", "pane-4".to_string()), ("reveal_bytes", "8".to_string()), ("line", "12".to_string())]
    );
}

#[rstest::rstest]
#[case::asked(r#"{"query":"a","settings":true}"#)]
#[case::turned_off(r#"{"query":"a","settings":false}"#)]
fn a_strict_client_may_name_the_settings_of_a_search(#[case] args: &str) {
    let raw: Value = serde_json::from_str(args).expect("json");
    let parsed: Search = serde_json::from_value(raw.clone()).expect("a search");

    assert_eq!(unknown_fields(&raw, &parsed), None);
}

#[test]
fn a_search_answer_an_older_server_lacks_fields_of_still_reads() {
    let found: Matches = serde_json::from_str(r#"{"matches":[{"pane":4,"text":"hit"}]}"#).expect("matches");

    assert_eq!(found.matches[0], Hit { pane: 4, text: "hit".into(), ..Hit::default() });
    assert!(!found.capped);
}

mod workspace_on {
    use super::*;

    fn workspace(id: u64, name: &str, branch: Option<&str>, worktree: bool) -> WorkspaceInfo {
        WorkspaceInfo {
            id,
            name: name.into(),
            branch: branch.map(str::to_string),
            worktree,
            ..WorkspaceInfo::default()
        }
    }

    fn project(id: u64, name: &str, workspaces: Vec<WorkspaceInfo>) -> ProjectInfo {
        ProjectInfo { id, name: name.into(), workspaces, ..ProjectInfo::default() }
    }

    fn shop() -> ProjectInfo {
        project(
            1,
            "shop",
            vec![
                workspace(2, "default", Some("main"), false),
                workspace(3, "fix/login", Some("fix/login"), true),
                workspace(4, "experiments", Some("main"), false),
            ],
        )
    }

    fn api(caller: bool) -> ProjectInfo {
        let mut api = project(5, "api", vec![workspace(6, "fix/login", Some("fix/login"), true)]);
        let pane = PaneInfo { id: 8, caller, ..PaneInfo::default() };
        api.workspaces[0].tabs = vec![TabInfo { id: 7, panes: vec![pane], ..TabInfo::default() }];
        api
    }

    fn shown(project: u64, projects: Vec<ProjectInfo>) -> Report {
        Report { shown: Ids { project: Some(project), ..Ids::default() }, projects, ..Report::default() }
    }

    #[test]
    fn finds_the_workspace_on_the_branch_in_the_shown_project() {
        let report = shown(1, vec![api(false), shop()]);

        assert_eq!(report.workspace_on("fix/login"), Ok(3));
    }

    #[test]
    fn looks_in_the_project_of_the_pane_that_asks_before_the_shown_one() {
        let report = shown(1, vec![shop(), api(true)]);

        assert_eq!(report.workspace_on("fix/login"), Ok(6));
    }

    #[test]
    fn a_missing_branch_lists_the_workspaces_of_the_project() {
        let report = shown(1, vec![shop(), api(false)]);

        assert_eq!(
            report.workspace_on("feat/x"),
            Err("no workspace of project 1 (shop) is on branch feat/x; its workspaces:\n\
                     \x20 workspace 2  default  branch main\n\
                     \x20 workspace 3  fix/login  branch fix/login  worktree\n\
                     \x20 workspace 4  experiments  branch main"
                .into())
        );
    }

    #[test]
    fn a_branch_in_several_workspaces_lists_them() {
        let report = shown(1, vec![shop()]);

        assert_eq!(
            report.workspace_on("main"),
            Err("branch main is checked out in 2 workspaces of project 1 (shop); pick one with --workspace:\n\
                     \x20 workspace 2  default  branch main\n\
                     \x20 workspace 4  experiments  branch main"
                .into())
        );
    }

    #[rstest::rstest]
    #[case::no_project(shown(1, vec![]), "no project is open")]
    #[case::no_workspace(shown(9, vec![project(9, "empty", vec![])]), "project 9 (empty) has no workspace")]
    fn says_why_nothing_is_found(#[case] report: Report, #[case] expected: &str) {
        let error = report.workspace_on("main").expect_err("nothing found");

        assert!(error.starts_with(expected), "{error}");
    }
}

#[test]
fn the_columns_of_a_pane_row_are_its_keys_in_order() {
    let row = PaneRow::default();

    let text = serde_json::to_string(&row).expect("json");

    let keys = serde_json::to_value(&row).expect("json").as_object().expect("an object").len();
    let at: Vec<usize> = PaneRow::COLUMNS
        .iter()
        .map(|column| text.find(&format!("\"{column}\":")).unwrap_or_else(|| panic!("no {column} in {text}")))
        .collect();
    assert_eq!(keys, PaneRow::COLUMNS.len());
    assert!(at.is_sorted(), "{text}");
}

#[test]
fn new_columns_of_a_pane_row_go_after_the_released_ones() {
    let released = "pane tab workspace project program agent status background_shell dialog at_prompt model \
                        context caller shown active tab_name workspace_name branch worktree project_name path survey \
                        resuming parent subagents";

    assert!(PaneRow::COLUMNS.join(" ").starts_with(released), "{:?}", PaneRow::COLUMNS);
}

#[test]
fn a_pane_row_ends_with_its_pid_memory_compacted_since_and_asleep() {
    assert_eq!(PaneRow::COLUMNS[PaneRow::COLUMNS.len() - 5..], ["pid", "memory", "compacted", "since", "asleep"]);
}

#[test]
fn turn_over_is_spelt_as_on_the_command_line() {
    let wait = Command::Wait(Wait { until: Until::TurnOver, ..Wait::default() });

    let sent = serde_json::to_value(Request {
        caller: None,
        server: None,
        contract: None,
        boot: None,
        view: None,
        bot: None,
        bot_run: None,
        command: wait,
    })
    .expect("json");

    assert_eq!(sent["args"]["until"], json!("turn-over"));
}

#[test]
fn an_event_names_what_happened_next_to_its_ids() {
    let event = Event {
        time: "2026-10-08T12:00:00.000Z".into(),
        what: What::Status { agent: "claude".into(), from: None, to: Some("working".into()) },
        ids: Ids { project: Some(1), workspace: Some(2), tab: Some(3), pane: Some(4) },
    };

    let sent = serde_json::to_value(&event).expect("json");

    assert_eq!(
        sent,
        json!({
            "time": "2026-10-08T12:00:00.000Z", "event": "status", "agent": "claude", "from": null,
            "to": "working", "project": 1, "workspace": 2, "tab": 3, "pane": 4
        })
    );
    assert_eq!(serde_json::from_value::<Event>(sent).expect("an event"), event);
}

#[test]
fn an_event_streams_as_one_more_answer() {
    let event = Event {
        time: "2026-10-08T12:00:00.000Z".into(),
        what: What::Closed { kind: Kind::Tab },
        ids: Ids { project: Some(1), workspace: Some(2), tab: Some(3), pane: None },
    };

    let text = event.streamed().expect("json");

    let Ok(Response::Ok(value)) = serde_json::from_str(&text) else { panic!("not an answer: {text}") };
    assert_eq!(
        (value["event"].as_str(), value["kind"].as_str(), value.get("pane")),
        (Some("closed"), Some("tab"), None)
    );
}

#[test]
fn an_answer_carries_only_the_ids_it_has() {
    let done = Done { ids: Ids { pane: Some(4), ..Ids::default() }, ended: Some("idle".into()), ..Done::default() };

    assert_eq!(serde_json::to_value(done).expect("json"), json!({"pane": 4, "ended": "idle"}));
}

#[test]
fn an_imports_logged_fields_carry_its_size_and_never_its_text() {
    let import = FlowImport { text: "name = \"SECRET\"".into(), name: Some("Mine".into()), ..FlowImport::default() };
    let fields = Command::FlowImport(import).fields();
    assert!(fields.contains(&("text_bytes", "15".to_string())), "{fields:?}");
    assert!(fields.iter().all(|(_, value)| !value.contains("SECRET")), "{fields:?}");
}

#[test]
fn a_clones_logged_fields_carry_its_folder_and_never_its_url() {
    let url = "https://ana:SECRET@example.com/acme/shop.git".into();
    let clone = CloneRepository { url, parent: "/srv/src".into(), focus: true, files: Vec::new() };
    let fields = Command::Clone(clone).fields();
    assert_eq!(fields, [("parent", "/srv/src".to_string()), ("focus", "true".to_string())]);
}

#[test]
fn a_clones_logged_fields_count_its_files_and_never_carry_them() {
    let file = CloneFile { path: ".env".into(), data: "S0VZPVNFQ1JFVA==".into(), mode: 0o600 };
    let clone = CloneRepository { files: vec![file.clone(), file], ..CloneRepository::default() };
    let fields = Command::Clone(clone).fields();
    assert!(fields.contains(&("files", "2".to_string())), "{fields:?}");
    assert!(fields.iter().all(|(_, value)| !value.contains(".env") && !value.contains("S0VZ")), "{fields:?}");
}

#[test]
fn a_clone_without_files_reads_and_writes_as_before() {
    let clone =
        CloneRepository { url: "/srv/shop.git".into(), parent: "/srv/src".into(), ..CloneRepository::default() };
    let cloned = Cloned { path: "/srv/src/shop".into(), ..Cloned::default() };

    assert_eq!(
        serde_json::to_value(&clone).expect("json"),
        json!({"url": "/srv/shop.git", "parent": "/srv/src", "focus": false})
    );
    assert_eq!(serde_json::to_value(&cloned).expect("json"), json!({"path": "/srv/src/shop"}));
}

#[rstest::rstest]
#[case::start(Command::Start(Start::default()), Command::Start(Start { machine: Some("vps".into()), ..Start::default() }))]
#[case::new_workspace(
    Command::NewWorkspace(NewWorkspace::default()),
    Command::NewWorkspace(NewWorkspace { machine: Some("vps".into()), ..NewWorkspace::default() })
)]
#[case::flow_run(
    Command::FlowRun(FlowRun::default()),
    Command::FlowRun(FlowRun { machine: Some("vps".into()), ..FlowRun::default() })
)]
fn a_start_names_its_machine_only_when_it_has_one(#[case] here: Command, #[case] there: Command) {
    let sent = |command: &Command| serde_json::to_value(command).expect("json")["args"].get("machine").cloned();

    assert_eq!((sent(&here), sent(&there)), (None, Some(json!("vps"))));
    assert!(!here.fields().iter().any(|(key, _)| *key == "machine"), "{:?}", here.fields());
    assert!(there.fields().contains(&("machine", "vps".to_string())), "{:?}", there.fields());
}

#[rstest::rstest]
#[case::start(Command::Start(Start::default()), Command::Start(Start { machine_boot: Some("vps-1".into()), ..Start::default() }))]
#[case::new_workspace(
    Command::NewWorkspace(NewWorkspace::default()),
    Command::NewWorkspace(NewWorkspace { machine_boot: Some("vps-1".into()), ..NewWorkspace::default() })
)]
#[case::flow_run(
    Command::FlowRun(FlowRun::default()),
    Command::FlowRun(FlowRun { machine_boot: Some("vps-1".into()), ..FlowRun::default() })
)]
fn a_start_names_the_boot_of_its_machine_only_when_it_has_one(#[case] without: Command, #[case] with: Command) {
    let sent = |command: &Command| serde_json::to_value(command).expect("json")["args"].get("machine_boot").cloned();

    assert_eq!((sent(&without), sent(&with)), (None, Some(json!("vps-1"))));
    assert!(!with.fields().iter().any(|(key, _)| *key == "machine_boot"), "{:?}", with.fields());
}

#[test]
fn a_send_names_the_pastes_it_follows_only_when_it_has_some() {
    let plain = Command::Send(SendText { pane: Some(4), text: Some("hi".into()), ..SendText::default() });
    let after = Command::Send(SendText { pane: Some(4), after_paste: vec![7, 8], ..SendText::default() });
    let sent = |command: &Command| serde_json::to_value(command).expect("json");

    assert_eq!(sent(&plain)["args"].get("after_paste"), None);
    assert_eq!(serde_json::from_value::<Command>(sent(&after)).expect("read back"), after);
    assert!(after.fields().contains(&("after_paste", "7,8".to_string())), "{:?}", after.fields());
    assert!(!plain.fields().iter().any(|(key, _)| *key == "after_paste"), "{:?}", plain.fields());
}

#[test]
fn a_paste_file_names_its_undo_only_when_it_has_one() {
    let plain = Command::PasteFile(PasteFile { pane: Some(4), data: "aGk=".into(), ..PasteFile::default() });
    let undo = Command::PasteFile(PasteFile { pane: Some(4), undo: Some("/s/a.png".into()), ..PasteFile::default() });
    let sent = |command: &Command| serde_json::to_value(command).expect("json");

    assert_eq!(sent(&plain)["args"].get("undo"), None);
    assert_eq!(sent(&undo)["args"]["undo"], json!("/s/a.png"));
    assert_eq!(serde_json::from_value::<Command>(sent(&undo)).expect("read back"), undo);
}

#[test]
fn a_start_and_a_flow_run_name_their_fold_only_when_asked() {
    let plain = [Command::Start(Start::default()), Command::FlowRun(FlowRun::default())];
    let folded = [
        Command::Start(Start { folded: true, ..Start::default() }),
        Command::FlowRun(FlowRun { folded: true, ..FlowRun::default() }),
    ];
    let sent = |command: &Command| serde_json::to_value(command).expect("json");

    assert!(plain.iter().all(|command| sent(command)["args"].get("folded").is_none()));
    for command in folded {
        assert_eq!(sent(&command)["args"]["folded"], json!(true));
        assert!(command.fields().contains(&("folded", "true".to_string())), "{:?}", command.fields());
        assert_eq!(serde_json::from_value::<Command>(sent(&command)).expect("read back"), command);
    }
}

#[test]
fn a_close_agent_names_keep_and_its_bound_only_when_given() {
    let plain = Command::CloseAgent(CloseAgent { pane: 4, ..CloseAgent::default() });
    let kept =
        CloseAgent { pane: 4, keep: true, tabs: Some(vec![9, 11]), stops: Some(vec![]), ..CloseAgent::default() };
    let kept = Command::CloseAgent(kept);
    let sent = |command: &Command| serde_json::to_value(command).expect("json")["args"].clone();

    assert!(["keep", "tabs", "stops"].iter().all(|key| sent(&plain).get(key).is_none()), "{}", sent(&plain));
    assert_eq!((sent(&kept)["keep"].clone(), sent(&kept)["tabs"].clone()), (json!(true), json!([9, 11])));
    assert!(kept.fields().contains(&("tabs", "9,11".to_string())), "{:?}", kept.fields());
    assert!(!plain.fields().iter().any(|(key, _)| matches!(*key, "tabs" | "stops")), "{:?}", plain.fields());
}

mod events_v1;

mod answers {
    use rstest::rstest;

    use super::*;
    use crate::control::contract::{Code, Refusal};
    use crate::test_util::fixture;

    const MISSING: &str = "there is no pane 9; `cornercase status` lists them";

    fn found() -> Value {
        json!({"pane": 4, "tab": 3})
    }

    #[rstest]
    #[case::legacy_ok(Ok(found()), false, fixture!("control/responses/legacy-ok.json"))]
    #[case::legacy_error(Err(Refusal::new(Code::NotFound, MISSING)), false, fixture!("control/responses/legacy-error.json"))]
    #[case::structured_ok(Ok(found()), true, fixture!("control/responses/structured-ok.json"))]
    #[case::structured_error(
        Err(Refusal::new(Code::NotFound, MISSING)),
        true,
        fixture!("control/responses/structured-error.json")
    )]
    fn an_answer_is_written_as_its_fixture(
        #[case] reply: Result<Value, Refusal>,
        #[case] structured: bool,
        #[case] fixture: &str,
    ) {
        assert_eq!(contract::render(reply, structured).expect("an answer"), fixture.trim_end());
    }

    #[test]
    fn a_legacy_answer_reads_back_as_a_response() {
        let ok: Response = serde_json::from_str(fixture!("control/responses/legacy-ok.json")).expect("ok");
        let error: Response = serde_json::from_str(fixture!("control/responses/legacy-error.json")).expect("error");

        assert_eq!((ok, error), (Response::Ok(found()), Response::Error(MISSING.into())));
    }

    #[test]
    fn a_structured_error_reads_back_with_its_code() {
        let text = fixture!("control/responses/structured-error.json");

        let error: contract::Structured = serde_json::from_str(text).expect("an error");

        assert_eq!(error, contract::Structured::Error(Refusal::new(Code::NotFound, MISSING)));
    }
}

mod fresh;
mod watch_v1;

mod colours {
    use super::*;

    #[test]
    fn a_report_says_where_the_colours_come_from() {
        let theme = crate::test_util::theme(libghostty_vt::style::RgbColor { r: 251, g: 250, b: 246 });
        let report = Report { theme: Some(ThemeInfo::of(theme::ThemeFrom::Window, &theme)), ..Report::default() };

        let sent = serde_json::to_value(&report).expect("json");

        assert_eq!(sent["theme"], json!({"from": "window", "scheme": "light"}));
        assert!(serde_json::to_value(Report::default()).expect("json").get("theme").is_none());
    }
}

#[test]
fn a_close_from_an_older_command_does_not_unlock() {
    let request: Request =
        serde_json::from_str(r#"{"command": "close", "args": {"item": {"workspace": 4}, "remove_worktree": true}}"#)
            .expect("a request");

    assert_eq!(
        request.command,
        Command::Close(Close { item: Item::Workspace(4), remove_worktree: true, force: false, unlock: false })
    );
}

#[rstest::rstest]
#[case::add(r#"{"add": "write"}"#, Todo::Add("write".into()))]
#[case::list(r#""list""#, Todo::List)]
#[case::done(r#"{"done": 3}"#, Todo::Done(3))]
#[case::rm(r#"{"rm": 3}"#, Todo::Rm(3))]
#[case::edit(r#"{"edit": {"id": 3, "text": "again"}}"#, Todo::Edit { id: 3, text: "again".into() })]
#[case::undone(r#"{"undone": 3}"#, Todo::Undone(3))]
#[case::move_before(r#"{"move": {"id": 3, "before": 5}}"#, Todo::Move { id: 3, before: Some(5) })]
#[case::move_last(r#"{"move": {"id": 3}}"#, Todo::Move { id: 3, before: None })]
#[case::clear_done(r#""clear-done""#, Todo::ClearDone)]
#[case::restore(r#"{"restore": 7}"#, Todo::Restore(7))]
fn todo_actions_read_by_name(#[case] text: &str, #[case] expected: Todo) {
    let todo: Todo = serde_json::from_str(text).expect("a todo action");
    assert_eq!(todo, expected);
    assert_eq!(serde_json::from_str::<Todo>(&serde_json::to_string(&todo).expect("json")).expect("back"), expected);
}

#[test]
fn a_workspace_says_whether_its_flow_run_reached_its_end() {
    let run = RunStatus {
        end: "pull_request".into(),
        reached: true,
        close_when_merged: false,
        free_builds: false,
        exited: Vec::new(),
    };
    let with = WorkspaceInfo { run: Some(run), ..WorkspaceInfo::default() };

    let sent = serde_json::to_value(&with).expect("json");

    assert_eq!(sent["run"], json!({"end": "pull_request", "reached": true}));
    let closing = RunStatus {
        end: "pull_request".into(),
        reached: false,
        close_when_merged: true,
        free_builds: false,
        exited: Vec::new(),
    };
    let sent = serde_json::to_value(WorkspaceInfo { run: Some(closing), ..WorkspaceInfo::default() }).expect("json");
    assert_eq!(sent["run"], json!({"end": "pull_request", "reached": false, "close_when_merged": true}));
    let freeing = RunStatus {
        end: "pull_request".into(),
        reached: false,
        close_when_merged: true,
        free_builds: true,
        exited: Vec::new(),
    };
    let sent = serde_json::to_value(WorkspaceInfo { run: Some(freeing), ..WorkspaceInfo::default() }).expect("json");
    assert_eq!(sent["run"]["free_builds"], json!(true));
    assert!(serde_json::to_value(WorkspaceInfo::default()).expect("json").get("run").is_none());
}

#[test]
fn a_run_names_its_exited_roles_and_leaves_the_key_out_without_any() {
    let exited = RunStatus { end: "commits".into(), exited: vec!["coder".into()], ..RunStatus::default() };
    let sent = serde_json::to_value(WorkspaceInfo { run: Some(exited), ..WorkspaceInfo::default() }).expect("json");
    assert_eq!(sent["run"]["exited"], json!(["coder"]));

    let none = serde_json::to_value(RunStatus::default()).expect("json");
    assert!(none.get("exited").is_none());
}

#[test]
fn a_workspace_lists_the_files_it_shares_and_leaves_the_key_out_without_any() {
    let shared = SharedInfo { workspace: 12, count: 2, files: vec!["a.rs".into(), "b.rs".into()] };
    let with = WorkspaceInfo { shared: vec![shared], ..WorkspaceInfo::default() };

    let sent = serde_json::to_value(&with).expect("json");

    assert_eq!(sent["shared"], json!([{"workspace": 12, "count": 2, "files": ["a.rs", "b.rs"]}]));
    assert_eq!(serde_json::from_value::<WorkspaceInfo>(sent).expect("back"), with);
    assert!(serde_json::to_value(WorkspaceInfo::default()).expect("json").get("shared").is_none());
}

#[test]
fn a_merge_check_names_its_request_and_logs_what_it_was_asked() {
    let request: Request =
        serde_json::from_str(r#"{"command": "changes-merge-check", "args": {"workspace": 11, "with": 12}}"#)
            .expect("a request");

    assert_eq!(request.command.name(), "changes-merge-check");
    assert_eq!(
        request.command.fields(),
        [("workspace", "11".to_string()), ("with", "12".to_string()), ("base", "false".to_string())]
    );
}

#[test]
fn a_pull_request_from_an_older_server_reads_without_a_provider() {
    let older = r#"{"number": 482, "title": "x", "url": "u", "state": "open"}"#;
    let newer = r#"{"number": 486, "state": "open", "provider": "gitlab"}"#;

    let older: PullRequestInfo = serde_json::from_str(older).expect("an older pull request");
    let newer: PullRequestInfo = serde_json::from_str(newer).expect("a newer pull request");

    assert_eq!((older.number, older.provider.as_str()), (482, ""));
    assert_eq!(newer.provider, "gitlab");
}

#[test]
fn a_pull_request_from_an_older_server_reads_without_a_stack() {
    let older: PullRequestInfo = serde_json::from_str(r#"{"number": 482, "state": "open"}"#).expect("an older one");
    let newer = r#"{"number": 483, "stack": {"number": 484, "base": "main", "position": 2, "size": 3,
        "layers": [{"number": 482, "state": "open", "checks": "failing", "conflicts": false, "review": null}]}}"#;

    let newer: PullRequestInfo = serde_json::from_str(newer).expect("a newer one");

    assert_eq!(older.stack, None);
    let stack = newer.stack.expect("a stack");
    assert_eq!(
        (stack.number, stack.position, stack.size, stack.layers[0].checks.as_deref()),
        (484, 2, 3, Some("failing"))
    );
}

#[test]
fn processes_and_stop_process_name_their_arguments_and_the_first_is_chatty() {
    let request: Request =
        serde_json::from_str(r#"{"command": "processes", "args": {"pane": 4, "interval": 500}}"#).expect("a request");
    assert_eq!(request.command, Command::Processes(Processes { pane: Some(4), workspace: None, interval: Some(500) }));
    assert_eq!(request.command.name(), "processes");
    assert!(Command::chatty("processes") && !Command::chatty("stop-process"));
    let stop: Request =
        serde_json::from_str(r#"{"command": "stop-process", "args": {"pid": 41, "started": 9}}"#).expect("a request");
    assert_eq!(stop.command, Command::StopProcess(StopProcess { pid: 41, started: Some(9) }));
    assert_eq!(stop.command.name(), "stop-process");
}

#[test]
fn a_queue_show_logs_its_id_and_whether_it_reads_the_conversation() {
    let command = Command::QueueShow(QueueShow { id: 7, conversation: true });

    assert_eq!(command.fields(), [("id", "7".to_string()), ("conversation", "true".to_string())]);
}

#[test]
fn a_tunnel_failure_logs_its_port_and_size_but_never_its_text() {
    let command = Command::TunnelFailed(TunnelFailed { port: 3000, error: "the user said no".into() });

    assert_eq!(command.fields(), [("port", "3000".to_string()), ("bytes", "16".to_string())]);
}
