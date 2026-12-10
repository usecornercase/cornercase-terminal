use std::io;
use std::process::Command;

use super::*;

#[cfg(unix)]
fn shell(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

#[cfg(windows)]
fn shell(script: &str) -> Command {
    let mut command = Command::new("cmd");
    command.args(["/d", "/c", script]);
    command
}

mod running_through {
    use super::*;

    #[test]
    fn the_exit_code_is_the_command_s() {
        assert_eq!(run_through(&mut shell("exit 3"), None).expect("ran"), Ended::Code(3));
    }

    #[test]
    fn a_lower_priority_still_runs_the_command() {
        assert_eq!(run_through(&mut shell("exit 0"), Some(10)).expect("ran"), Ended::Code(0));
    }

    #[test]
    fn a_program_that_is_not_there_is_not_found() {
        let tmp = crate::test_util::TempDir::new();
        let error = run_through(&mut Command::new(tmp.path().join("missing")), None).expect_err("not started");

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn a_command_killed_by_a_signal_ends_with_it() {
        let ended = run_through(&mut shell("kill -TERM $$"), None).expect("ran");

        assert_eq!(ended, Ended::Signal(signal_hook::consts::SIGTERM));
    }

    #[cfg(unix)]
    #[rstest::rstest]
    #[case::lowered(Some(10))]
    #[case::left(None)]
    fn the_priority_is_lowered_only_when_asked(#[case] nice: Option<i32>) {
        let tmp = crate::test_util::TempDir::new();
        let file = tmp.path().join("nice");
        let script = format!("ps -o nice= -p $$ > '{}'", file.display());
        let own = rustix::process::getpriority_process(None).expect("own priority");

        run_through(&mut shell(&script), nice).expect("ran");

        let read: i32 = std::fs::read_to_string(&file).expect("written").trim().parse().expect("a number");
        assert_eq!(read, nice.map_or(own, |nice| own.max(nice)));
    }

    #[cfg(windows)]
    #[rstest::rstest]
    #[case::lowered(Some(10))]
    #[case::left(None)]
    fn the_priority_is_lowered_only_when_asked(#[case] nice: Option<i32>) {
        let tmp = crate::test_util::TempDir::new();
        let file = tmp.path().join("class");
        let class = |pid: &str| format!("(Get-Process -Id {pid}).PriorityClass.ToString()");
        let script = format!(
            "({} + ' ' + {}) | Out-File -Encoding ascii -FilePath '{}'",
            class("$PID"),
            class(&std::process::id().to_string()),
            file.display()
        );
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);

        run_through(&mut command, nice).expect("ran");

        let read = std::fs::read_to_string(&file).expect("written");
        let (child, parent) = read.trim().split_once(' ').expect("two classes");
        assert_eq!(child, if nice.is_some() { "BelowNormal" } else { parent });
    }
}

mod ending {
    use super::*;

    #[rstest::rstest]
    #[case::success(0, 0)]
    #[case::failure(3, 3)]
    #[case::a_code_past_a_byte(259, 3)]
    #[case::a_failure_whose_low_byte_is_zero(256, 1)]
    #[case::a_negative_failure(-1_073_741_819, 5)]
    #[case::a_negative_failure_whose_low_byte_is_zero(-1_073_741_824, 1)]
    fn ends_with_the_command_s_code(#[case] code: i32, #[case] byte: u8) {
        assert_eq!(end_as(Ended::Code(code)), byte);
    }
}
