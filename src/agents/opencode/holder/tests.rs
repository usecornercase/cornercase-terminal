use rstest::rstest;

use super::*;
#[cfg(unix)]
use crate::agents::opencode::fake::FakeOpencode;
use crate::test_util::TempDir;

#[rstest]
#[case::default("/home/a/.local/share/opencode/opencode.db", None, true)]
#[case::a_channel("/home/a/.local/share/opencode/opencode-beta-2.db", None, true)]
#[case::its_write_ahead_log("/home/a/.local/share/opencode/opencode.db-wal", None, false)]
#[case::another_database("/home/a/.local/share/other/app.db", None, false)]
#[case::configured("/srv/state/agent.sqlite", Some("agent.sqlite"), true)]
#[case::not_the_configured_one("/home/a/.local/share/opencode/opencode.db", Some("agent.sqlite"), false)]
fn the_database_is_known_by_its_name(#[case] path: &str, #[case] named: Option<&str>, #[case] expected: bool) {
    assert_eq!(is_database(Path::new(path), named), expected);
}

#[rstest]
#[case::by_default(None, "service.json")]
#[case::a_channel_that_shares_it(Some("beta"), "service.json")]
#[case::a_channel_of_its_own(Some("my/fork"), "service-my-fork.json")]
fn each_channel_registers_its_service_in_a_file(#[case] channel: Option<&str>, #[case] expected: &str) {
    assert_eq!(registration_name(channel), expected);
}

#[rstest]
#[case::a_window(&["opencode"], false)]
#[case::another_server(&["opencode", "--server", "http://vps:4096"], true)]
#[case::another_server_in_one_word(&["opencode", "--server=http://vps:4096"], true)]
fn a_window_on_another_server_has_no_database_here(#[case] args: &[&str], #[case] expected: bool) {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    assert_eq!(elsewhere(&args), expected);
}

#[cfg(unix)]
#[test]
fn a_window_reads_the_database_of_the_registered_service() {
    let (fake, project, home) = (FakeOpencode::new(), TempDir::new(), TempDir::new());
    let window = fake.window(project.path());
    assert_eq!(held(window.pid()), None);

    let service = fake.service(home.path());

    let expected = Held { client: window.pid(), holder: service.pid(), database: fake.database.clone() };
    assert_eq!(held(window.pid()), Some(expected));
}

#[cfg(unix)]
#[test]
fn a_registered_pid_that_is_not_opencode_is_ignored() {
    let (fake, project) = (FakeOpencode::new(), TempDir::new());
    let window = fake.window(project.path());
    drop(fake.service(project.path()));
    let other = crate::test_util::Sleeper::holding(Path::new("other"), project.path(), &[], &fake.database);
    let registration = fake.dir.path().join("state/opencode/service.json");
    std::fs::write(registration, format!(r#"{{"pid":{}}}"#, other.pid())).expect("register another program");

    assert_eq!(held(window.pid()), None);
}

#[cfg(unix)]
#[test]
fn a_registered_pid_that_is_another_window_is_ignored() {
    let (fake, project) = (FakeOpencode::new(), TempDir::new());
    let window = fake.window(project.path());
    drop(fake.service(project.path()));
    let other = fake.start(project.path());
    let registration = fake.dir.path().join("state/opencode/service.json");
    std::fs::write(registration, format!(r#"{{"pid":{}}}"#, other.pid())).expect("register another window");

    assert_eq!(held(window.pid()), None);
}

#[cfg(unix)]
#[test]
fn a_standalone_window_is_the_parent_of_the_server_that_holds_the_database() {
    let (fake, launched, project) = (FakeOpencode::new(), TempDir::new(), TempDir::new());
    let window = fake.standalone(launched.path(), project.path());

    let found = held(window.pid()).expect("its server is found");

    assert_eq!((found.client, found.database), (window.pid(), fake.database.clone()));
    assert_ne!(found.holder, window.pid());
}

#[cfg(windows)]
#[test]
fn finds_the_database_a_process_holds() {
    let dir = TempDir::new();
    let path = dir.path().join("opencode.db");
    let opencode = crate::test_util::holding(&path, &[]);
    let database = path.canonicalize().expect("canonical database");
    let expected = Some(Held { client: opencode.pid(), holder: opencode.pid(), database });

    crate::test_util::wait_until("the database is found", || held(opencode.pid()) == expected);
}
