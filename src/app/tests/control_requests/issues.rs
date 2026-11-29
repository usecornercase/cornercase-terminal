#![cfg(unix)]

use rstest::rstest;
use serde_json::{Value, json};

use super::super::issue_list::{LIST, Setup, VIEW, checkout, listing, secrets_file, setup, shortcut};
use super::*;
use crate::control::issues::{Lists, PeopleInfo, ReadIssue, SourceInfo, SourceState, Sources};
use crate::issues::secrets;
use crate::test_util::write_executable;

const STORY: &str = r#"{"id":482,"name":"Returns page crashes","app_url":"https://app.shortcut.com/acme/story/482",
    "updated_at":"2026-09-30T00:00:00Z"}"#;
const MEMBERS: &str = r#"[{"id":"u1","profile":{"mention_name":"ana","name":"Ana Ruiz"}}]"#;

fn call(s: &mut Setup, command: &str, args: &Value) -> std::result::Result<Value, Refused> {
    asked(&mut s.app, &s.rx, command, args)
}

fn good<T: serde::de::DeserializeOwned>(s: &mut Setup, command: &str, args: &Value) -> T {
    match call(s, command, args) {
        Ok(value) => serde_json::from_value(value).expect("an answer"),
        Err(e) => panic!("{command} refused: {} {}", e.code, e.message),
    }
}

fn bad(s: &mut Setup, command: &str, args: &Value) -> Refused {
    match call(s, command, args) {
        Ok(value) => panic!("{command} was taken: {value}"),
        Err(refused) => refused,
    }
}

fn sources(s: &mut Setup) -> Sources {
    good(s, "issue-sources", &json!({}))
}

fn info<'a>(sources: &'a Sources, id: &str) -> &'a SourceInfo {
    sources.sources.iter().find(|source| source.source == id).expect("a source")
}

fn keys(lists: &Lists) -> Vec<&str> {
    lists.issues.iter().map(|issue| issue.key.as_str()).collect()
}

fn gh_calls(s: &Setup) -> usize {
    std::fs::read_to_string(s.config.path().join("gh.args")).map_or(0, |text| text.lines().count())
}

fn with_token(s: &mut Setup, routes: Vec<(&'static str, u16, &'static str)>) -> crate::test_util::FakeHttp {
    let server = shortcut(s, routes);
    secrets::write(&secrets_file(s), "shortcut_token", "t0k").expect("save token");
    server
}

fn other_project(s: &mut Setup) -> TempDir {
    let dir = TempDir::new();
    s.app.add_project(dir.path().to_path_buf(), AREA).expect("a second project");
    dir
}

#[test]
fn the_sources_say_what_each_tracker_still_needs() {
    let mut s = setup(true, "");
    let got = sources(&mut s);
    assert_eq!(
        (info(&got, "github").state, info(&got, "github").from.as_deref()),
        (SourceState::Connected, Some("gh"))
    );
    assert_eq!(info(&got, "shortcut").missing, ["token"]);
    assert_eq!(info(&got, "jira").missing, ["site", "email", "token"]);
    assert_eq!(info(&got, "plane").missing, ["workspace", "token"]);
    assert_eq!(info(&got, "gitlab").missing, ["token"]);
    assert_eq!(info(&got, "jira").fields, ["assignee", "reporter"]);
    assert_eq!(got.project, s.app.projects[0].id);
}

#[test]
fn an_asana_token_for_several_workspaces_is_saved_and_says_to_choose_one() {
    let mut s = setup(true, "");
    let two = r#"{"data":{"gid":"u-me","name":"Ana","workspaces":[{"gid":"w-1","name":"Acme"},{"gid":"w-2","name":"Beta"}]}}"#;
    let server = crate::test_util::FakeHttp::start(vec![("GET /users/me", 200, two)]);
    s.app.issues.api_at(Source::Asana, &server.url());
    let secret = json!({"action": "secret", "entry": {"key": "asana", "value": "t0k"}});
    good::<Value>(&mut s, "config", &secret);
    let got = sources(&mut s);
    let asana = info(&got, "asana");
    assert_eq!(asana.state, SourceState::Failing);
    assert!(asana.reason.as_deref().is_some_and(|reason| reason.contains("Beta")), "{asana:?}");
}

#[test]
fn a_folder_that_is_not_a_repository_has_no_github() {
    let mut s = setup(false, "");
    let got = sources(&mut s);
    assert_eq!(
        (info(&got, "github").state, info(&got, "github").missing.clone()),
        (SourceState::Missing, vec!["repository".to_string()])
    );
}

#[test]
fn a_token_from_the_environment_says_so() {
    let mut s = setup(true, "");
    s.app.issues.set_env_token(Source::Linear, "x");
    let got = sources(&mut s);
    let linear = info(&got, "linear");
    assert_eq!(
        (linear.state, linear.from.as_deref(), linear.env.as_deref()),
        (SourceState::Connected, Some("env"), Some("LINEAR_API_KEY"))
    );
}

#[test]
fn a_saved_token_under_one_from_the_environment_is_shown_as_shadowed() {
    let mut s = setup(true, "");
    s.app.issues.set_env_token(Source::Linear, "x");
    assert!(!info(&sources(&mut s), "linear").shadowed);
    secrets::write(&secrets_file(&s), "linear_api_key", "saved").expect("save token");
    let got = sources(&mut s);
    assert_eq!((info(&got, "linear").from.as_deref(), info(&got, "linear").shadowed), (Some("env"), true));
}

mod a_rejected_token {
    use super::*;

    fn rejecting(s: &mut Setup) -> crate::test_util::FakeHttp {
        let routes = vec![
            ("GET /api/v3/member", 401, "{}"),
            ("GET /api/v3/members", 401, "{}"),
            ("GET /api/v3/search/stories", 401, "{}"),
            ("GET /api/v3/stories/482", 401, "{}"),
        ];
        shortcut(s, routes)
    }

    fn messages(s: &mut Setup) -> Vec<String> {
        let lists: Lists = good(s, "issue-list", &json!({"source": "shortcut"}));
        let people = bad(s, "issue-people", &json!({"source": "shortcut"}));
        let read = bad(s, "issue-read", &json!({"issue": "sc-482", "source": "shortcut"}));
        let reason = info(&sources(s), "shortcut").reason.clone();
        vec![
            lists.sources[0].error.clone().unwrap_or_default(),
            people.message,
            read.message,
            reason.unwrap_or_default(),
        ]
    }

    #[test]
    fn says_it_is_the_saved_one_and_how_to_replace_it() {
        let mut s = setup(true, "");
        let _server = rejecting(&mut s);
        secrets::write(&secrets_file(&s), "shortcut_token", "t0k").expect("save token");
        for message in messages(&mut s) {
            assert!(message.starts_with("Shortcut rejected the token"), "{message}");
            assert!(message.contains("saved") && message.contains("config secret shortcut"), "{message}");
        }
    }

    #[test]
    fn names_the_variable_it_came_from() {
        let mut s = setup(true, "");
        let _server = rejecting(&mut s);
        s.app.issues.set_env_token(Source::Shortcut, "t0k");
        for message in messages(&mut s) {
            assert!(message.contains("SHORTCUT_API_TOKEN") && message.contains("restart"), "{message}");
        }
    }
}

#[test]
fn a_failing_list_marks_the_source_until_one_works_or_it_is_forgotten() {
    let mut s = setup(true, "");
    let broken = with_token(&mut s, Vec::new());
    drop(broken);
    s.app.issues.api_at(Source::Shortcut, "http://127.0.0.1:1/api/v3");
    let lists: Lists = good(&mut s, "issue-list", &json!({"source": "shortcut"}));
    assert!(lists.sources[0].error.is_some(), "{lists:?}");
    let got = sources(&mut s);
    assert_eq!(info(&got, "shortcut").state, SourceState::Failing);
    assert!(info(&got, "shortcut").reason.is_some());

    s.app.forget_issues(Source::Shortcut);
    assert_eq!(info(&sources(&mut s), "shortcut").state, SourceState::Connected);

    let _server = shortcut(&mut s, Vec::new());
    let lists: Lists = good(&mut s, "issue-list", &json!({"source": "shortcut"}));
    assert_eq!(lists.sources[0].error, None);
    let got = sources(&mut s);
    assert_eq!(info(&got, "shortcut").state, SourceState::Connected);
    assert!(info(&got, "shortcut").account.is_some());
}

#[test]
fn the_places_mark_where_the_asker_is() {
    let mut s = setup(true, "");
    let _folder = other_project(&mut s);
    let got = sources(&mut s);
    assert_eq!(got.places.len(), 2);
    assert_eq!(got.places.iter().map(|place| place.here).collect::<Vec<_>>(), [true, false]);
    let pane = s.app.projects[1].workspaces[0].tabs[0].panes[0].id;
    let by = asked_by(&mut s.app, &s.rx, Some(pane), "issue-sources", &json!({})).expect("sources");
    let by: Sources = serde_json::from_value(by).expect("sources");
    assert_eq!(by.places.iter().map(|place| place.here).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn a_list_answers_with_the_branch_start_would_use() {
    let mut s = listing();
    let lists: Lists = good(&mut s, "issue-list", &json!({"source": "github"}));
    assert_eq!(keys(&lists), ["#7", "#3"]);
    assert_eq!(lists.issues[0].branch, "issue-7-fix-the-login");
    assert_eq!(lists.sources[0].error, None);
}

#[test]
fn the_filters_reach_the_tracker() {
    let mut s = listing();
    let people = json!([{"person": {"handle": "bo"}}, "me"]);
    let _: Lists = good(&mut s, "issue-list", &json!({"source": "github", "closed": true, "people": people}));
    let args = std::fs::read_to_string(s.config.path().join("gh.args")).expect("gh arguments");
    assert!(args.contains("--state all") && args.contains("--assignee bo") && args.contains("--author @me"), "{args}");
}

#[test]
fn a_cached_list_asks_nobody() {
    let mut s = listing();
    let first: Lists = good(&mut s, "issue-list", &json!({"source": "github"}));
    let calls = gh_calls(&s);
    let again: Lists = good(&mut s, "issue-list", &json!({"source": "github", "cached": true}));
    assert_eq!((keys(&again), again.sources[0].cached, gh_calls(&s)), (keys(&first), true, calls));
    let other: Lists = good(&mut s, "issue-list", &json!({"source": "github", "cached": true, "closed": true}));
    assert_eq!((other.issues.len(), other.sources[0].cached), (0, false));
}

#[test]
fn a_failing_tracker_keeps_its_cached_list_and_says_why() {
    let mut s = listing();
    let _: Lists = good(&mut s, "issue-list", &json!({"source": "github"}));
    write_executable(&s.config.path().join("gh"), "#!/bin/sh\necho boom >&2\nexit 1\n");
    let lists: Lists = good(&mut s, "issue-list", &json!({"source": "github"}));
    assert_eq!((keys(&lists), lists.sources[0].cached), (vec!["#7", "#3"], true));
    assert!(lists.sources[0].error.as_deref().is_some_and(|e| e.contains("boom")), "{lists:?}");
}

#[test]
fn several_trackers_are_merged_newest_first() {
    let mut s = listing();
    let _server = with_token(&mut s, Vec::new());
    let lists: Lists = good(&mut s, "issue-list", &json!({}));
    let sources: Vec<&str> = lists.issues.iter().map(|issue| issue.source.as_str()).collect();
    assert_eq!(sources, ["shortcut", "github", "github"], "{lists:?}");
    assert_eq!(lists.sources.len(), 2);
}

#[test]
fn a_list_is_refused_for_what_it_cannot_mean() {
    let mut s = listing();
    let person = json!([{"person": {"handle": "bo"}}, "anyone"]);
    assert_eq!(bad(&mut s, "issue-list", &json!({"people": person})).code, "malformed");
    assert_eq!(bad(&mut s, "issue-list", &json!({"source": "bugzilla"})).code, "malformed");
    assert_eq!(bad(&mut s, "issue-list", &json!({"project": 9999})).code, "not-found");
}

#[test]
fn a_tracker_that_changes_while_it_is_listed_is_not_cached() {
    let mut s = listing();
    let _server = with_token(&mut s, Vec::new());
    let text = json!({"contract": 1, "command": "issue-list", "args": {"source": "shortcut"}}).to_string();
    s.app.request(CLIENT, &text, Some(AREA), Instant::now());
    s.app.forget_issues(Source::Shortcut);
    let mut got = Vec::new();
    wait_until("the answer", || {
        drain(&mut s.app, &s.rx);
        got.extend(s.app.take_answers());
        !got.is_empty()
    });
    let lists: Lists = serde_json::from_value(reply_of(&got[0].1).expect("a list")).expect("lists");
    assert!(lists.sources[0].error.as_deref().is_some_and(|e| e.contains("settings changed")), "{lists:?}");
    let cached: Lists = good(&mut s, "issue-list", &json!({"source": "shortcut", "cached": true}));
    assert_eq!(cached.issues.len(), 0);
}

#[test]
fn an_issue_is_read_with_its_body_comments_and_prompt() {
    let mut s = listing();
    let read: ReadIssue = good(&mut s, "issue-read", &json!({"issue": "#7"}));
    assert_eq!((read.issue.key.as_str(), read.body.as_str()), ("#7", "It **breaks**."));
    assert_eq!(read.comments[0].author, "bo");
    assert!(read.info.contains(&"open".to_string()) && !read.prompt.is_empty(), "{read:?}");
}

#[test]
fn an_issue_of_another_repository_is_refused() {
    let mut s = listing();
    let refusal = bad(&mut s, "issue-read", &json!({"issue": "https://github.com/other/repo/issues/7"}));
    assert_eq!(refusal.code, "failed");
    assert!(refusal.message.contains("not an issue of this project"), "{}", refusal.message);
}

#[test]
fn an_issue_of_a_tracker_that_is_not_connected_is_a_conflict() {
    let mut s = listing();
    let refusal = bad(&mut s, "issue-read", &json!({"issue": "ENG-1", "source": "linear"}));
    assert_eq!(refusal.code, "conflict");
    assert!(refusal.message.contains("Linear is not connected"), "{}", refusal.message);
}

#[test]
fn the_people_a_filter_can_name_are_listed_and_cached() {
    let mut s = listing();
    let server = with_token(&mut s, vec![("GET /api/v3/members", 200, MEMBERS)]);
    let people: PeopleInfo = good(&mut s, "issue-people", &json!({"source": "shortcut"}));
    assert_eq!((people.people[0].handle.as_str(), people.fields[0].as_str()), ("ana", "owner"));
    let calls = server.requests().len();
    let again: PeopleInfo = good(&mut s, "issue-people", &json!({"source": "shortcut", "cached": true}));
    assert_eq!((again.people, again.cached, server.requests().len()), (people.people, true, calls));
    assert_eq!(bad(&mut s, "issue-people", &json!({"source": "linear"})).code, "conflict");
}

#[test]
fn start_with_an_issue_works_in_a_worktree_named_after_it_and_sends_the_prompt() {
    let mut s = listing();
    let done: Done = good(&mut s, "start", &json!({"issue": "#7"}));
    assert!(done.ids.pane.is_some());
    assert_eq!(s.app.projects[0].workspaces.len(), 2);
    let workspace = &s.app.projects[0].workspaces[1];
    assert_eq!(workspace.name.as_deref(), Some("#7 Fix the login"));
    assert_eq!(workspace.tabs.len(), 1);
    wait_until("the agent got the prompt", || {
        drain(&mut s.app, &s.rx);
        s.app.refresh(Instant::now());
        std::fs::read_to_string(checkout(&s).join("got")).is_ok_and(|got| got.contains('u'))
    });
    let again: Done = good(&mut s, "start", &json!({"issue": "#7"}));
    assert!(again.ids.pane.is_some() && again.ids.pane != done.ids.pane);
    assert_eq!((s.app.projects[0].workspaces.len(), s.app.projects[0].workspaces[1].tabs.len()), (2, 2));
}

#[test]
fn an_issue_that_is_not_tied_to_a_repository_asks_where() {
    let mut s = listing();
    let _folder = other_project(&mut s);
    let _server = with_token(&mut s, vec![("GET /api/v3/stories/482", 200, STORY)]);
    let refusal = bad(&mut s, "start", &json!({"issue": "sc-482"}));
    assert_eq!(refusal.code, "conflict");
    assert!(
        refusal.message.contains("(where you are)") && refusal.message.contains("--project ID"),
        "{}",
        refusal.message
    );
    assert_eq!(s.app.projects[0].workspaces.len(), 1);

    let project = s.app.projects[0].id;
    let done: Done = good(&mut s, "start", &json!({"issue": "sc-482", "project": project}));
    assert!(done.ids.pane.is_some());
    let name = s.app.projects[0].workspaces[1].name.clone();
    assert_eq!(name.as_deref(), Some("sc-482 Returns page crashes"));
    let checkout = std::fs::read_dir(s.worktrees.path().join(s.app.projects[0].path.file_name().expect("name")))
        .expect("worktrees")
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(checkout, ["sc-482-returns-page-crashes"]);
}

#[test]
fn an_issue_in_a_workspace_opens_a_tab_named_after_it() {
    let mut s = listing();
    let _folder = other_project(&mut s);
    let _server = with_token(&mut s, vec![("GET /api/v3/stories/482", 200, STORY)]);
    let workspace = s.app.projects[1].workspaces[0].id;
    let done: Done = good(&mut s, "start", &json!({"issue": "sc-482", "workspace": workspace}));
    assert!(done.ids.pane.is_some());
    let tabs = &s.app.projects[1].workspaces[0].tabs;
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[1].label(&s.app.config), "sc-482 Returns page crashes");
}

#[test]
fn a_source_without_an_issue_is_malformed() {
    let mut s = listing();
    assert_eq!(bad(&mut s, "start", &json!({"source": "github"})).code, "malformed");
    assert_eq!(s.app.projects[0].workspaces.len(), 1);
}

#[rstest]
#[case::words_after_the_issue_s_prompt(" only the API\n", "Work on #7: Fix the login only the API")]
#[case::a_blank_prompt_is_the_issue_s_alone(" \n", "Work on #7: Fix the login")]
fn start_adds_your_words_to_the_issue_s_prompt(#[case] prompt: &str, #[case] expected: &str) {
    let mut s = listing();
    s.app.config.prompt = "Work on {key}: {title}".into();
    let done: Done = good(&mut s, "start", &json!({"issue": "#7", "prompt": prompt}));
    assert!(done.ids.pane.is_some());
    assert_eq!(s.app.projects[0].workspaces[1].name.as_deref(), Some("#7 Fix the login"));
    wait_until("the agent got the prompt", || {
        drain(&mut s.app, &s.rx);
        s.app.refresh(Instant::now());
        std::fs::read_to_string(checkout(&s).join("got")).is_ok_and(|got| got == expected)
    });
}

#[test]
fn a_lookup_that_hangs_times_out_naming_what_it_waits_for() {
    let mut s = setup(true, "sleep 30");
    let refusal = bad(&mut s, "start", &json!({"issue": "#7", "timeout": 1}));
    assert!(refusal.message.contains("is still looking the issue up"), "{}", refusal.message);
}

#[test]
fn a_client_that_leaves_during_the_lookup_opens_nothing() {
    let mut s = setup(
        true,
        "sleep 1\ncat <<'EOF'\n{\"number\":7,\"title\":\"Fix\",\"state\":\"OPEN\",\"labels\":[],\"author\":{\"login\":\"a\"},\"updatedAt\":\"\",\"url\":\"u\"}\nEOF",
    );
    let text = json!({"contract": 1, "command": "start", "args": {"issue": "#7"}}).to_string();
    s.app.request(CLIENT, &text, Some(AREA), Instant::now());
    s.app.forget(CLIENT);
    let event = s.rx.recv_timeout(Duration::from_secs(20)).expect("the lookup answers");
    s.app.handle_event(event, AREA).expect("handle event");
    drain(&mut s.app, &s.rx);
    assert_eq!((s.app.projects[0].workspaces.len(), s.app.take_answers().len()), (1, 0));
}

#[test]
fn a_profile_changed_during_the_lookup_still_gives_the_tab_its_accounts() {
    let mut s = setup(true, &format!("sleep 1\ncat <<'EOF'\n{VIEW}\nEOF"));
    let root = s.config.path().join("accounts");
    crate::accounts::add(&root, crate::agents::Known::Claude, "work", None).expect("add the account");
    let chosen = [("claude".to_string(), "work".to_string())].into_iter().collect();
    s.app.config.profiles.insert("Work".into(), chosen);
    let text = json!({"command": "start", "args": {"issue": "#7", "profile": "Work"}}).to_string();
    s.app.request(CLIENT, &text, Some(AREA), Instant::now());
    s.app.config.profiles.clear();
    let event = s.rx.recv_timeout(Duration::from_secs(20)).expect("the lookup answers");
    s.app.handle_event(event, AREA).expect("handle event");
    let mut answers = Vec::new();
    wait_until("the worktree's tab opens", || {
        drain(&mut s.app, &s.rx);
        answers.extend(s.app.take_answers());
        s.app.projects[0].workspaces.len() == 2
    });
    assert!(answers.iter().all(|(_, answer)| !answer.contains("error")), "{answers:?}");
    let term = s.app.projects[0].workspaces[1].tabs[0].pane().expect("the tab's pane");
    assert_eq!(term.accounts().name(crate::agents::Known::Claude), Some("work"));
}

#[test]
fn an_issue_started_from_a_pane_takes_that_pane_s_accounts() {
    let mut s = listing();
    let root = s.config.path().join("accounts");
    for name in ["personal", "work"] {
        crate::accounts::add(&root, crate::agents::Known::Claude, name, None).expect("add the account");
    }
    let opened: Done = good(&mut s, "new-tab", &json!({"accounts": {"claude": "personal"}}));
    s.app.config.active_accounts.insert("claude".into(), "work".into());

    let started = asked_by(&mut s.app, &s.rx, opened.ids.pane, "start", &json!({"issue": "#7"}));

    let done: Done = serde_json::from_value(started.expect("started")).expect("done");
    let term = pane(&s.app, done.ids.pane.expect("the new pane"));
    assert_eq!(term.accounts().name(crate::agents::Known::Claude), Some("personal"));
}

#[rstest]
#[case::issues("issues")]
#[case::start_issue_prompt("start-issue-prompt")]
fn the_contract_lists_the_issues_features(#[case] feature: &str) {
    let mut s = listing();
    let described = good::<Value>(&mut s, "contract", &json!({}));
    assert!(described["features"].as_array().expect("features").contains(&json!(feature)));
}

mod branch_names {
    use super::*;

    fn branches(s: &Setup) -> Vec<String> {
        let mut found: Vec<String> = s.app.projects[0].workspaces.iter().filter_map(|w| git::branch(&w.path)).collect();
        found.sort();
        found
    }

    #[test]
    fn the_template_names_what_lists_reads_and_starts_say() {
        let mut s = listing();
        s.app.config.issue_branch = "feat/{key}-{slug}".into();
        let lists: Lists = good(&mut s, "issue-list", &json!({"source": "github"}));
        assert_eq!(lists.issues[0].branch, "feat/7-fix-the-login");
        let read: Value = good(&mut s, "issue-read", &json!({"issue": "#7"}));
        assert_eq!(read["issue"]["branch"], "feat/7-fix-the-login");
        let _: Done = good(&mut s, "start", &json!({"issue": "#7"}));
        assert!(branches(&s).contains(&"feat/7-fix-the-login".to_string()), "{:?}", branches(&s));
    }

    #[test]
    fn an_explicit_branch_and_name_win_over_the_template() {
        let mut s = listing();
        s.app.config.issue_branch = "feat/{key}-{slug}".into();
        let project = s.app.projects[0].id;
        let args = json!({"issue": "#7", "project": project, "worktree": "ana/7", "workspace_name": "login"});
        let _: Done = good(&mut s, "start", &args);
        let workspace = &s.app.projects[0].workspaces[1];
        assert_eq!((git::branch(&workspace.path), workspace.name.as_deref()), (Some("ana/7".into()), Some("login")));
    }

    fn flow_ready() -> Setup {
        let mut s = listing();
        let fake = s.config.path().join("claude");
        write_executable(&fake, "#!/bin/sh\nexec sleep 60\n");
        s.app.config.agent = "claude".into();
        s.app.config.agent_commands.insert("claude".into(), fake.display().to_string());
        s.app.config.issue_branch = "feat/{key}-{slug}".into();
        s.app.config.prompt = "Work on {key}: {title}".into();
        s
    }

    #[rstest]
    #[case::without_a_prompt_the_template_s(
        r##"{"name":"Quick","issue":"#7"}"##,
        "feat/7-fix-the-login",
        "#7 Fix the login",
        "Work on #7: Fix the login"
    )]
    #[case::a_blank_prompt_keeps_the_template_s(
        r##"{"name":"Quick","issue":"#7","prompt":" \n"}"##,
        "feat/7-fix-the-login",
        "#7 Fix the login",
        "Work on #7: Fix the login"
    )]
    #[case::a_prompt_of_its_own_replaces_it(
        r##"{"name":"Quick","issue":"#7","prompt":"Fix #7, a test first\n"}"##,
        "feat/7-fix-the-login",
        "#7 Fix the login",
        "Fix #7, a test first"
    )]
    #[case::a_prompt_a_branch_and_a_name_of_their_own(
        r##"{"name":"Quick","issue":"#7","prompt":"Fix it","worktree":"ana/7","workspace_name":"Login"}"##,
        "ana/7",
        "Login",
        "Fix it"
    )]
    fn a_flow_from_an_issue_takes_its_task_branch_and_name(
        #[case] request: &str,
        #[case] branch: &str,
        #[case] name: &str,
        #[case] task: &str,
    ) {
        let mut s = flow_ready();
        let args: Value = serde_json::from_str(request).expect("request");
        let _: Value = good(&mut s, "flow-run", &args);
        let workspace = &s.app.projects[0].workspaces[1];
        assert_eq!(git::branch(&workspace.path).as_deref(), Some(branch));
        assert_eq!(workspace.name.as_deref(), Some(name));
        assert_eq!(s.app.runs.all()[0].task, task);
    }

    #[test]
    fn a_workspace_name_needs_an_issue() {
        let mut s = listing();
        let refusal = bad(&mut s, "flow-run", &json!({"name": "Quick", "prompt": "x", "workspace_name": "Login"}));
        assert_eq!(refusal.code, "malformed");
    }

    #[test]
    fn the_contract_lists_the_feature() {
        let mut s = listing();
        let described = good::<Value>(&mut s, "contract", &json!({}));
        assert!(described["features"].as_array().expect("features").contains(&json!("issue-names")));
    }
}

mod search_pages_and_projects {
    use super::*;
    use crate::control::issues::Searched;
    use crate::test_util::git_repo;

    const ROWS: &str = "limit=100; prev=; for a in \"$@\"; do [ \"$prev\" = --limit ] && limit=$a; prev=$a; done\n\
        [ \"$limit\" -gt 150 ] && limit=150\nprintf '['; i=1\nwhile [ $i -le $limit ]; do [ $i -gt 1 ] && printf ','\n\
        printf '{\"number\":%d,\"title\":\"t%d\",\"state\":\"OPEN\",\"url\":\"u\"}' $i $i; i=$((i+1)); done; printf ']'";

    fn gh_args(s: &Setup) -> String {
        std::fs::read_to_string(s.config.path().join("gh.args")).unwrap_or_default()
    }

    fn list(s: &mut Setup, args: &Value) -> Lists {
        good(s, "issue-list", args)
    }

    #[test]
    fn a_query_reaches_gh_and_the_source_says_the_tracker_searched() {
        let mut s = listing();
        let lists = list(&mut s, &json!({"source": "github", "query": "  login "}));
        assert!(gh_args(&s).contains("--search=login"), "{}", gh_args(&s));
        assert_eq!(lists.sources[0].search, Some(Searched::Tracker));
    }

    #[test]
    fn a_plain_list_says_nothing_of_a_search() {
        let mut s = listing();
        let lists = list(&mut s, &json!({"source": "github"}));
        assert_eq!((lists.sources[0].search, lists.sources[0].next.as_deref()), (None, None));
        assert!(!gh_args(&s).contains("--search"), "{}", gh_args(&s));
    }

    #[test]
    fn a_searched_list_is_not_cached() {
        let mut s = listing();
        let _ = list(&mut s, &json!({"source": "github", "query": "login"}));
        let calls = gh_calls(&s);
        let held = list(&mut s, &json!({"source": "github", "cached": true}));
        assert_eq!((held.issues.len(), held.sources[0].cached, gh_calls(&s)), (0, false, calls));
    }

    #[test]
    fn a_cached_list_with_a_query_filters_what_is_held_without_asking() {
        let mut s = listing();
        let _ = list(&mut s, &json!({"source": "github"}));
        let calls = gh_calls(&s);
        let held = list(&mut s, &json!({"source": "github", "cached": true, "query": "LOGIN"}));
        assert_eq!((keys(&held), held.sources[0].search, gh_calls(&s)), (vec!["#7"], Some(Searched::Local), calls));
    }

    #[test]
    fn a_full_page_gives_next_and_after_gives_the_rest_without_repeats() {
        let mut s = setup(true, ROWS);
        let first = list(&mut s, &json!({"source": "github"}));
        assert_eq!((first.issues.len(), first.sources[0].next.as_deref()), (100, Some("100")));
        let rest = list(&mut s, &json!({"source": "github", "after": "100"}));
        assert_eq!((rest.issues.len(), rest.sources[0].next.as_deref()), (50, None));
        let seen: Vec<&str> = keys(&first);
        assert!(keys(&rest).iter().all(|key| !seen.contains(key)), "{:?}", keys(&rest));
        assert_eq!(gh_calls(&s), 2);
    }

    #[test]
    fn a_later_page_is_not_cached_either() {
        let mut s = setup(true, ROWS);
        let _ = list(&mut s, &json!({"source": "github", "after": "100"}));
        let held = list(&mut s, &json!({"source": "github", "cached": true}));
        assert!(!held.sources[0].cached, "{held:?}");
    }

    #[test]
    fn a_failed_search_keeps_the_source_connected_and_answers_the_held_list_filtered() {
        let mut s = listing();
        let _ = list(&mut s, &json!({"source": "github"}));
        write_executable(&s.config.path().join("gh"), "#!/bin/sh\necho boom >&2\nexit 1\n");
        let lists = list(&mut s, &json!({"source": "github", "query": "login"}));
        let entry = &lists.sources[0];
        assert_eq!((keys(&lists), entry.cached, entry.search), (vec!["#7"], true, Some(Searched::Local)));
        assert!(entry.error.as_deref().is_some_and(|e| e.contains("boom")), "{lists:?}");
        assert_eq!(info(&sources(&mut s), "github").state, SourceState::Connected);
    }

    #[test]
    fn a_failed_later_page_answers_its_error_alone() {
        let mut s = listing();
        let _ = list(&mut s, &json!({"source": "github"}));
        write_executable(&s.config.path().join("gh"), "#!/bin/sh\necho boom >&2\nexit 1\n");
        let lists = list(&mut s, &json!({"source": "github", "after": "100"}));
        assert_eq!((lists.issues.len(), lists.sources[0].cached), (0, false));
        assert!(lists.sources[0].error.is_some(), "{lists:?}");
    }

    #[rstest]
    #[case::a_page_without_a_source(json!({"after": "100"}), "name its source")]
    #[case::a_page_of_a_cached_list(json!({"source": "github", "after": "100", "cached": true}), "one page")]
    #[case::a_page_of_every_project(json!({"source": "github", "after": "100", "all_projects": true}), "name the project")]
    #[case::a_page_of_asana(json!({"source": "asana", "after": "o-2"}), "Asana lists have no pages")]
    #[case::every_project_and_one(json!({"all_projects": true, "project": 1}), "leave the project out")]
    fn a_list_is_refused_for_a_page_or_projects_it_cannot_mean(#[case] args: Value, #[case] why: &str) {
        let mut s = listing();
        let args = match args.get("project") {
            Some(_) => json!({"all_projects": true, "project": s.app.projects[0].id}),
            None => args,
        };
        let refused = bad(&mut s, "issue-list", &args);
        assert_eq!(refused.code, "malformed");
        assert!(refused.message.contains(why), "{}", refused.message);
    }

    fn two_repositories() -> (Setup, TempDir) {
        let lists = format!("pwd >> \"$0.dirs\"\ncat <<'EOF'\n{LIST}\nEOF");
        let mut s = setup(true, &lists);
        let second = git_repo(&[("README", "hi")]);
        s.app.add_project(second.path().to_path_buf(), AREA).expect("a second project");
        (s, second)
    }

    fn gh_dirs(s: &Setup) -> Vec<String> {
        let text = std::fs::read_to_string(s.config.path().join("gh.dirs")).unwrap_or_default();
        let mut dirs: Vec<String> = text.lines().map(String::from).collect();
        dirs.sort();
        dirs
    }

    #[test]
    fn every_project_asks_an_account_tracker_once_and_each_repository_once() {
        let (mut s, _second) = two_repositories();
        let server = with_token(&mut s, Vec::new());
        let ids = [s.app.projects[0].id, s.app.projects[1].id];

        let lists = list(&mut s, &json!({"all_projects": true}));

        let searches = server.requests().iter().filter(|r| r.starts_with("GET /api/v3/search/stories")).count();
        let dirs = gh_dirs(&s);
        assert_eq!((searches, dirs.len()), (1, 2), "{dirs:?}");
        assert_ne!(dirs[0], dirs[1]);
        let github: Vec<Option<u64>> =
            lists.sources.iter().filter(|e| e.source == "github").map(|e| e.project).collect();
        assert_eq!(github, [Some(ids[0]), Some(ids[1])]);
        let shortcut: Vec<Option<u64>> =
            lists.sources.iter().filter(|e| e.source == "shortcut").map(|e| e.project).collect();
        assert_eq!(shortcut, [None]);
        for project in ids {
            let count = lists.issues.iter().filter(|i| i.source == "github" && i.project == Some(project)).count();
            assert_eq!(count, 2, "{lists:?}");
        }
        assert!(lists.issues.iter().filter(|i| i.source == "shortcut").all(|i| i.project.is_none()));
    }

    #[test]
    fn every_project_skips_a_folder_that_is_no_repository() {
        let mut s = listing();
        let _folder = other_project(&mut s);
        let lists = list(&mut s, &json!({"all_projects": true}));
        assert_eq!(lists.sources.len(), 1, "{lists:?}");
        assert_eq!((lists.sources[0].error.clone(), lists.sources[0].project), (None, Some(s.app.projects[0].id)));
    }

    #[test]
    fn every_project_with_a_source_lists_only_that_tracker() {
        let (mut s, _second) = two_repositories();
        let server = with_token(&mut s, Vec::new());
        let lists = list(&mut s, &json!({"all_projects": true, "source": "github"}));
        assert!(lists.sources.iter().all(|e| e.source == "github") && lists.sources.len() == 2, "{lists:?}");
        assert_eq!(server.requests(), Vec::<String>::new());
    }
}
