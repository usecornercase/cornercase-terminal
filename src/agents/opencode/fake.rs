#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use serde_json::json;

use crate::process::open_files;
use crate::test_util::{Sleeper, TempDir, fake_program, fixture, wait_until, write_executable};

pub(crate) struct Running(Child);

impl Running {
    pub(crate) fn pid(&self) -> i32 {
        i32::try_from(self.0.id()).expect("pid fits in i32")
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

pub(crate) struct FakeOpencode {
    pub(crate) dir: TempDir,
    pub(crate) script: PathBuf,
    pub(crate) database: PathBuf,
}

impl FakeOpencode {
    pub(crate) const SESSION: &str = "ses_fake";

    pub(crate) fn new() -> Self {
        let dir = TempDir::new();
        let data = dir.path().join("data/opencode");
        let cache = dir.path().join("cache/opencode");
        for folder in [&data, &cache] {
            std::fs::create_dir_all(folder).expect("create opencode folders");
        }
        let database = data.join("opencode.db");
        rusqlite::Connection::open(&database)
            .and_then(|db| {
                db.execute_batch(fixture!("opencode/1.18.35/schema.sql"))?;
                db.execute(
                    "INSERT INTO project (id, worktree, time_created, time_updated, sandboxes) \
                     VALUES ('global', '/', 0, 0, '[]')",
                    [],
                )
            })
            .expect("create the database");
        std::fs::write(cache.join("models.json"), fixture!("opencode/1.18.35/models.json")).expect("write models.json");
        let script = dir.path().join("bin/opencode");
        std::fs::create_dir_all(script.parent().expect("bin folder")).expect("create bin folder");
        write_executable(
            &script,
            "#!/bin/sh\nexec 3< \"$1\"\nwhile [ -d \"$2\" ] && [ ! -e \"$2/quit\" ]; do sleep 0.02; done\n",
        );
        Self { dir, script, database }
    }

    pub(crate) fn command_line(&self) -> String {
        let quote = |path: &Path| crate::agents::quote(&path.to_string_lossy());
        format!(
            "env XDG_CACHE_HOME={} XDG_STATE_HOME={} {} {} {}",
            quote(&self.dir.path().join("cache")),
            quote(&self.dir.path().join("state")),
            quote(&self.script),
            quote(&self.database),
            quote(self.dir.path()),
        )
    }

    pub(crate) fn start(&self, cwd: &Path) -> Sleeper {
        let cache = self.dir.path().join("cache");
        Sleeper::holding(&self.script, cwd, &[("XDG_CACHE_HOME", &cache.to_string_lossy())], &self.database)
    }

    fn program(&self, cwd: &Path) -> Command {
        let bin = self.dir.path().join("window");
        let program = bin.join("opencode");
        if !program.exists() {
            std::fs::create_dir_all(&bin).expect("create the program's folder");
            fake_program(&bin, "opencode");
            std::fs::write(program.with_extension("hold"), "").expect("keep it running");
        }
        let mut command = Command::new(program);
        command.env("XDG_CACHE_HOME", self.dir.path().join("cache"));
        command.env("XDG_STATE_HOME", self.dir.path().join("state"));
        command.current_dir(cwd);
        command
    }

    pub(crate) fn window(&self, cwd: &Path) -> Running {
        let mut command = self.program(cwd);
        let window = Running(command.spawn().expect("start the window"));
        let started = |arg: &String| Path::new(arg) == Path::new(command.get_program());
        wait_until("the window starts", || crate::process::args(window.pid()).first().is_some_and(started));
        window
    }

    pub(crate) fn service(&self, cwd: &Path) -> Running {
        let database = std::fs::File::open(&self.database).expect("open the database to hold");
        let mut command = self.program(cwd);
        command.args(["serve", "--service"]).stdin(database);
        let service = Running(command.spawn().expect("start the service"));
        wait_until("the service runs", || crate::process::args(service.pid()).iter().any(|arg| arg == "serve"));
        let state = self.dir.path().join("state/opencode");
        std::fs::create_dir_all(&state).expect("create the state folder");
        let registration = json!({"id": "fake", "version": "2.6.1", "pid": service.pid()}).to_string();
        std::fs::write(state.join("service.json"), registration).expect("register the service");
        service
    }

    pub(crate) fn standalone(&self, launched: &Path, folder: &Path) -> Running {
        let quote = |path: &Path| crate::agents::quote(&path.to_string_lossy());
        let script = self.dir.path().join("standalone/opencode");
        std::fs::create_dir_all(script.parent().expect("a folder")).expect("create the folder");
        let [server, database, dir, cwd] = [&self.script, &self.database, self.dir.path(), folder].map(quote);
        let body = format!("#!/bin/sh\n{server} {database} {dir} serve --stdio &\ncd {cwd}\nwait\n");
        write_executable(&script, &body);
        let window = Running(Command::new(&script).current_dir(launched).spawn().expect("start opencode"));
        wait_until("its server holds the database", || {
            crate::process::descendants(window.pid()).iter().any(|&child| open_files(child).contains(&self.database))
        });
        wait_until("it is in its folder", || crate::process::cwd(window.pid()).as_deref() == Some(folder));
        window
    }

    pub(crate) fn write(&self, session: &str, cwd: &Path, messages: &str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("time").as_millis();
        let now = i64::try_from(now).expect("milliseconds");
        let db = rusqlite::Connection::open(&self.database).expect("open the database");
        db.execute(
            "INSERT INTO session (id, project_id, slug, directory, title, version, time_created, time_updated) \
             VALUES (?1, 'global', 'fake', ?2, 'fake', '1.18.35', ?3, ?3) \
             ON CONFLICT(id) DO UPDATE SET directory = excluded.directory, time_updated = excluded.time_updated",
            rusqlite::params![session, cwd.to_string_lossy(), now],
        )
        .expect("write the session");
        for data in messages.lines().filter(|line| !line.trim().is_empty()) {
            let (count, last): (i64, i64) = db
                .query_row("SELECT COUNT(*), COALESCE(MAX(time_created), 0) FROM message", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .expect("count messages");
            db.execute(
                "INSERT INTO message (id, session_id, time_created, time_updated, data) VALUES (?1, ?2, ?3, ?3, ?4)",
                rusqlite::params![format!("msg_{count:06}"), session, now.max(last + 1), data],
            )
            .expect("write a message");
        }
    }

    pub(crate) fn parts(&self, session: &str, message: &str, parts: &str) {
        let db = rusqlite::Connection::open(&self.database).expect("open the database");
        for data in parts.lines().filter(|line| !line.trim().is_empty()) {
            let count: i64 = db.query_row("SELECT COUNT(*) FROM part", [], |r| r.get(0)).expect("count parts");
            db.execute(
                "INSERT INTO part (id, message_id, session_id, time_created, time_updated, data) \
                 VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
                rusqlite::params![format!("prt_{count:06}"), message, session, count, data],
            )
            .expect("write a part");
        }
    }

    pub(crate) fn quit(&self) {
        std::fs::write(self.dir.path().join("quit"), "").expect("signal fake opencode");
    }
}

impl Drop for FakeOpencode {
    fn drop(&mut self) {
        self.quit();
    }
}
