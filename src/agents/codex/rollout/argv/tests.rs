use rstest::rstest;

use super::*;

const ID: &str = "019a1234-5678-7000-8000-000000000001";
const OTHER: &str = "019a1234-5678-7000-8000-000000000002";

#[rstest]
#[case::bare(&["resume", ID])]
#[case::generated(&["resume", "--sandbox", "read-only", "-m", "gpt-5.4", "-c", "a=1", ID])]
#[case::global(&["-c", ID, "resume", ID, "--no-daemon"])]
#[case::equals(&["resume", "--model=gpt-5.4", ID, "--sandbox=workspace-write"])]
#[case::separator(&["resume", "--", ID])]
#[case::ordinary_prompt(&["resume", ID, "continue here"])]
#[case::uuid_prompt(&["resume", ID, OTHER])]
#[case::options_and_prompt(&["resume", "--sandbox", "read-only", ID, "--model=gpt-5.4", "continue here", "--search"])]
#[case::separator_before_id_and_prompt(&["resume", "--", ID, "--last"])]
#[case::separator_before_prompt(&["resume", ID, "--", "--no-daemon"])]
#[case::separator_alone(&["resume", ID, "--"])]
#[case::separator_after_prompt(&["resume", ID, "continue here", "--"])]
fn accepts_an_explicit_id_at_the_session_position(#[case] args: &[&str]) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert_eq!(launch(&args), Launch::Exact(ID));
}

#[rstest]
#[case::name(&["resume", "name"])]
#[case::name_with_uuid_prompt(&["resume", "name", OTHER])]
#[case::picker(&["resume"])]
#[case::recent_with_uuid_prompt(&["resume", "--last", OTHER])]
#[case::fork(&["fork", ID])]
#[case::exec(&["exec", "resume", ID])]
#[case::prompt(&[ID])]
#[case::excess_positionals(&["resume", ID, OTHER, "extra"])]
#[case::excess_positionals_after_separator(&["resume", "--", ID, OTHER, "extra"])]
#[case::excess_literals_like_an_option(&["resume", ID, "--", "--model", "text"])]
#[case::excess_literals(&["resume", ID, "--", "one", "two"])]
#[case::literal_after_a_prompt(&["resume", ID, "continue here", "--", "extra"])]
#[case::model(&["resume", "-m", ID])]
#[case::config(&["resume", "--config", ID])]
#[case::unknown_flag(&["resume", "--unknown", ID])]
#[case::missing_value_after_id(&["resume", ID, "--model"])]
#[case::profile(&["resume", "--profile", ID])]
#[case::image(&["resume", "--image", ID, ID])]
fn cannot_get_the_id_from_another_argument(#[case] args: &[&str]) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert!(!matches!(launch(&args), Launch::Exact(_)));
}

#[rstest]
#[case::bare(&[])]
#[case::with_prompt(&["Start a new chat"])]
#[case::model(&["--model", "gpt-5.4", "Start a new chat"])]
#[case::prompt_named_like_a_command(&["--", "login"])]
fn supported_interactive_launches_can_use_folder_evidence(#[case] args: &[&str]) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert_eq!(launch(&args), Launch::Unnamed);
    assert!(daemon_compatible(&args));
}

#[rstest]
#[case::profile(&["-p", "work"])]
#[case::strict(&["--strict-config"])]
#[case::embedded(&["--no-daemon"])]
#[case::configuration(&["--config=model_reasoning_effort=high"])]
#[case::different_working_directory(&["--cd", "another-folder"])]
#[case::after_the_prompt(&["fix it", "--no-daemon"])]
#[case::after_the_thread_id(&["resume", ID, "--profile", "work"])]
fn standalone_or_overridden_launches_cannot_use_folder_evidence(#[case] args: &[&str]) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert!(!daemon_compatible(&args));
}

#[rstest]
#[case::picker(&["resume"])]
#[case::picker_of_every_folder(&["resume", "--all"])]
#[case::most_recent(&["resume", "--last"])]
#[case::most_recent_with_a_prompt(&["resume", "--last", "continue here"])]
#[case::name(&["resume", "a name"])]
#[case::fork(&["fork"])]
#[case::fork_of_a_thread(&["fork", ID])]
#[case::options_after_the_prompt(&["fix it", "--search"])]
#[case::image(&["-i", "shot.png"])]
#[case::images_before_a_prompt(&["-i", "a.png", "b.png", "--", "fix it"])]
#[case::image_with_equals(&["--image=a.png", "fix it"])]
#[case::feature(&["--enable", "web_search_request"])]
#[case::disabled_feature(&["--disable=web_search_request"])]
fn a_launch_without_a_thread_id_can_use_folder_evidence(#[case] args: &[&str]) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert_eq!(launch(&args), Launch::Unnamed);
    assert!(daemon_compatible(&args));
}

#[rstest]
#[case::bare(&[], true)]
#[case::resume(&["resume", ID], true)]
#[case::fork(&["fork", ID], true)]
#[case::agents(&["agents"], true)]
#[case::prompt(&["fix it"], true)]
#[case::literal_prompt(&["--", "exec"], true)]
#[case::unparsed(&["--unrecognized", "exec"], true)]
#[case::exec(&["exec", "say hi"], false)]
#[case::review(&["review"], false)]
#[case::login_status(&["login", "status"], false)]
#[case::servers(&["mcp", "list"], false)]
#[case::own_server(&["mcp-server"], false)]
#[case::app_server_after_an_option(&["-c", "a=1", "app-server"], false)]
#[case::file_helper(&["--codex-run-as-fs-helper"], false)]
#[case::patch_helper(&["--codex-run-as-apply-patch", "a patch"], false)]
#[case::exec_helper(&["--codex-run-as-arg0-exec-helper"], false)]
#[case::windows_sandbox(&["--run-as-windows-sandbox"], false)]
#[case::other_windows_sandbox(&["--__codex-windows-mxc", "a command"], false)]
fn only_some_commands_hold_a_chat_on_the_daemon(#[case] args: &[&str], #[case] expected: bool) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert_eq!(chats(&args), expected);
}

#[rstest]
#[case::bare(&[], false)]
#[case::resume(&["resume", ID], false)]
#[case::prompt(&["--", "--cd"], false)]
#[case::another_folder(&["--cd", "/elsewhere"], true)]
#[case::another_folder_short(&["resume", ID, "-C=/elsewhere"], true)]
#[case::every_folder(&["resume", "--all"], true)]
#[case::agents(&["agents"], true)]
#[case::unparsed(&["--unrecognized"], true)]
fn some_commands_may_work_outside_their_own_folder(#[case] args: &[&str], #[case] expected: bool) {
    let args: Vec<_> = args.iter().map(|arg| (*arg).into()).collect();
    assert_eq!(may_leave_its_folder(&args), expected);
}
