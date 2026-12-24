use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const SHEBANG: &str = "#!/bin/sh\n";
const LAUNCHER: &str =
    if cfg!(target_os = "macos") { "#!/bin/dash\n. \"$0.body\"\n" } else { "#!/bin/sh\n. \"$0.body\"\n" };

pub(crate) fn write_executable(path: &Path, contents: &str) {
    if cfg!(windows) || !contents.starts_with(SHEBANG) || !launches(path, contents) {
        write_executable_file(path, contents);
    }
}

fn launches(path: &Path, contents: &str) -> bool {
    let mut body = path.as_os_str().to_owned();
    body.push(".body");
    std::fs::write(&body, contents).unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
    let _ = std::fs::remove_file(path);
    let linked = std::fs::hard_link(launcher(), path).is_ok();
    if !linked {
        let _ = std::fs::remove_file(&body);
    }
    linked
}

fn launcher() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let built = std::env::current_exe().expect("the test binary's path").with_file_name("cornercase-test-launcher");
        if std::fs::read_to_string(&built).ok().as_deref() != Some(LAUNCHER) {
            let made = built.with_extension(std::process::id().to_string());
            write_executable_file(&made, LAUNCHER);
            let mut permissions = std::fs::metadata(&made).expect("the launcher").permissions();
            permissions.set_readonly(true);
            std::fs::set_permissions(&made, permissions).expect("keep the launcher as it is");
            std::fs::rename(&made, &built).expect("put the launcher in place");
        }
        built
    })
}

pub(crate) fn write_executable_file(path: &Path, contents: &str) {
    if cfg!(windows) {
        std::fs::write(path, contents).unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
        return;
    }
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg("cat > \"$1\" && chmod 755 \"$1\"")
        .arg("sh")
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("run sh");
    std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), contents.as_bytes()).expect("write script");
    assert!(child.wait().expect("wait for sh").success(), "failed to write {}", path.display());
}
