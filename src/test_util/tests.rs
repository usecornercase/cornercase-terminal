use std::process::Command;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

mod temp_dir {
    use super::*;

    #[test]
    fn skips_a_folder_a_dead_process_left_behind() {
        let base = TempDir::new();
        std::fs::create_dir(base.path().join("stem-0")).expect("a leftover");
        std::fs::create_dir(base.path().join("stem-1")).expect("a leftover");
        let mut counter = 0..;

        let dir = fresh_dir(base.path(), "stem", || counter.next().expect("a number"));

        assert_eq!(dir, base.path().join("stem-2"));
        assert!(dir.is_dir());
    }
}

mod free_port {
    use super::*;

    #[test]
    fn gives_a_different_port_each_time() {
        let (a, b) = (free_port(), free_port());

        assert_ne!(a, b);
    }

    #[test]
    fn leaves_the_next_process_ports_of_its_own() {
        let ports = |pid| u32::from(first_port(pid))..u32::from(first_port(pid)) + PORTS_PER_PROCESS;

        assert_eq!(ports(700).end, ports(701).start);
        assert!(ports(1_499).end < 32_768, "below the ports a system hands out");
    }
}

mod fake_program {
    use super::*;

    #[test]
    fn is_found_on_the_path_by_its_name_and_answers() {
        let dir = TempDir::new();
        let gh = fake_program(dir.path(), "gh");
        std::fs::write(gh.with_extension("out"), "fake gh").expect("write the answer");
        std::fs::write(gh.with_extension("code"), "4").expect("write the code");

        let output = Command::new("gh").args(["auth", "status"]).env("PATH", dir.path()).output().expect("run gh");

        let recorded = std::fs::read_to_string(gh.with_extension("args")).expect("read the arguments");
        assert_eq!((output.status.code(), output.stdout.as_slice()), (Some(4), b"fake gh".as_slice()));
        assert_eq!(recorded, "auth status\n");
    }

    #[test]
    fn runs_under_its_own_name_while_held() {
        let dir = TempDir::new();
        let claude = fake_program(dir.path(), "claude");
        std::fs::write(claude.with_extension("hold"), "").expect("hold it");
        let mut child = Command::new(&claude).spawn().expect("start the fake claude");
        let pid = i32::try_from(child.id()).expect("pid fits in i32");

        wait_until("it runs as claude", || crate::process::name(pid).as_deref() == Some("claude"));
        std::fs::remove_file(claude.with_extension("hold")).expect("release it");

        wait_until("it exits once released", || child.try_wait().expect("check the fake").is_some());
    }

    #[test]
    fn listens_on_the_forward_it_is_given_and_fails_like_ssh_when_it_is_taken() {
        let dir = TempDir::new();
        let ssh = fake_program(dir.path(), "ssh");
        std::fs::write(ssh.with_extension("forward"), "").expect("make it listen");
        let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("take a port");
        let port = taken.local_addr().expect("the port").port();

        let output = Command::new(&ssh).args(["-L", &format!("127.0.0.1:{port}:localhost:80")]).output().expect("run");

        assert_eq!(output.status.code(), Some(255));
        assert!(String::from_utf8_lossy(&output.stderr).contains(&format!("bind 127.0.0.1:{port}")));
    }

    #[test]
    fn is_made_once_however_many_ask_for_it_at_the_same_time() {
        let dir = TempDir::new();
        let program = dir.path().join("names").join("claude");
        let (made, start) = (AtomicUsize::new(0), Barrier::new(8));
        let ask = || {
            start.wait();
            make_once(&program, || {
                made.fetch_add(1, Ordering::Relaxed);
                std::fs::write(&program, "").expect("make it");
            });
        };

        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(ask);
            }
        });

        assert_eq!(made.into_inner(), 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn has_one_name_only_since_macos_can_kill_a_program_with_several() {
        use std::os::unix::fs::MetadataExt;

        let dir = TempDir::new();
        let program = fake_program(dir.path(), "claude");

        assert_eq!(std::fs::metadata(program).expect("the program").nlink(), 1);
    }

    #[test]
    fn is_built_beside_the_test_binary_rather_than_in_the_shared_temp_folder() {
        let test_binary = std::env::current_exe().expect("the test binary's path");

        assert_eq!(built_program().parent(), test_binary.parent());
    }
}

#[cfg(unix)]
mod gate {
    use super::*;

    #[test]
    fn ends_once_its_folder_is_gone() {
        let dir = TempDir::new();
        let script = dir.path().join("gated");
        write_executable(&script, &format!("#!/bin/sh\ntouch \"$0.waits\"\n{}\n", gate("$0.go")));
        let mut fake = Running::spawn(&mut Command::new(&script));
        wait_until("the fake waits at its gate", || script.with_extension("waits").exists());

        drop(dir);

        wait_until("the fake ends on its own", || fake.0.try_wait().expect("check the fake").is_some());
    }
}

#[test]
fn a_written_executable_runs() {
    let dir = TempDir::new();
    let (name, script) =
        if cfg!(windows) { ("hello.cmd", "@echo hello %1\r\n") } else { ("hello", "#!/bin/sh\necho hello \"$1\"\n") };
    write_executable(&dir.path().join(name), script);

    let output = Command::new(dir.path().join(name)).arg("there").output().expect("run the script");

    assert_eq!(String::from_utf8_lossy(&output.stdout).trim_end(), "hello there");
}

#[cfg(unix)]
#[test]
fn scripts_share_a_launcher_and_each_runs_its_own_body() {
    use std::os::unix::fs::MetadataExt;

    let dir = TempDir::new();
    let (one, two) = (dir.path().join("one"), dir.path().join("two"));
    write_executable(&one, "#!/bin/sh\necho \"${0##*/} $1\"\n");
    write_executable(&two, "#!/bin/sh\necho before\n");
    write_executable(&two, "#!/bin/sh\necho \"now $1\"\n");
    let says = |script: &Path| {
        let output = Command::new(script).arg("there").output().expect("run the script");
        String::from_utf8_lossy(&output.stdout).trim_end().to_string()
    };
    let of = |path: &Path| std::fs::metadata(path).expect("a file");

    assert_eq!((says(&one), says(&two)), ("one there".into(), "now there".into()));
    let one_volume = of(&std::env::current_exe().expect("the test binary")).dev() == of(dir.path()).dev();
    assert_eq!(of(&one).ino() == of(&two).ino(), one_volume);
}
