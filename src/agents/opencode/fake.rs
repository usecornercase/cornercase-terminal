#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use serde_json::{Value, json};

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

    pub(crate) fn upgrade(&self) {
        let schema = fixture!("opencode/2.6.1/schema.sql");
        rusqlite::Connection::open(&self.database)
            .and_then(|db| db.execute_batch(&schema.replace("TABLE `project`", "TABLE IF NOT EXISTS `project`")))
            .expect("add the tables of 2.x");
    }

    pub(crate) fn window(&self, cwd: &Path) -> Running {
        let bin = self.dir.path().join("window");
        let program = bin.join("opencode");
        if !program.exists() {
            std::fs::create_dir_all(&bin).expect("create the window's folder");
            fake_program(&bin, "opencode");
            std::fs::write(program.with_extension("hold"), "").expect("keep it running");
        }
        let mut command = Command::new(&program);
        command.env("XDG_CACHE_HOME", self.dir.path().join("cache"));
        command.env("XDG_STATE_HOME", self.dir.path().join("state"));
        let window = Running(command.current_dir(cwd).spawn().expect("start the window"));
        let started = || crate::process::args(window.pid()).first().is_some_and(|arg| Path::new(arg) == program);
        wait_until("the window starts", started);
        window
    }

    pub(crate) fn service(&self, cwd: &Path) -> Running {
        let mut command = Command::new(&self.script);
        command.arg(&self.database).arg(self.dir.path()).args(["serve", "--service"]).current_dir(cwd);
        let service = Running(command.spawn().expect("start the service"));
        wait_until("the service holds the database", || open_files(service.pid()).contains(&self.database));
        let state = self.dir.path().join("state/opencode");
        std::fs::create_dir_all(&state).expect("create the state folder");
        let registration = json!({"id": "fake", "version": "2.6.1", "pid": service.pid()}).to_string();
        std::fs::write(state.join("service.json"), registration).expect("register the service");
        service
    }

    pub(crate) fn standalone(&self, launched: &Path, cwd: &Path) -> Running {
        let quote = |path: &Path| crate::agents::quote(&path.to_string_lossy());
        let script = self.dir.path().join("standalone/opencode");
        std::fs::create_dir_all(script.parent().expect("a folder")).expect("create the folder");
        let [server, database, dir, cwd] = [&self.script, &self.database, self.dir.path(), cwd].map(quote);
        let body = format!("#!/bin/sh\n{server} {database} {dir} serve --stdio &\ncd {cwd}\nwait\n");
        write_executable(&script, &body);
        let window = Running(Command::new(&script).current_dir(launched).spawn().expect("start opencode"));
        wait_until("its server holds the database", || {
            crate::process::descendants(window.pid()).iter().any(|&child| open_files(child).contains(&self.database))
        });
        window
    }

    pub(crate) fn write_v2(&self, session: &str, cwd: &Path, rows: &str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("time").as_millis();
        let now = i64::try_from(now).expect("milliseconds");
        let db = rusqlite::Connection::open(&self.database).expect("open the database");
        db.execute(
            "INSERT INTO session_v2 (id, project_id, slug, directory, version, time_created, time_updated) \
             VALUES (?1, 'global', 'fake', ?2, '2.6.1', ?3, ?3) \
             ON CONFLICT(id) DO UPDATE SET time_updated = excluded.time_updated",
            rusqlite::params![session, cwd.to_string_lossy(), now],
        )
        .expect("write the session");
        for row in rows.lines() {
            let row: Value = serde_json::from_str(row).expect("a row");
            db.execute(
                "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data) \
                 SELECT ?1, ?2, ?3, COALESCE(MAX(seq), 0) + 1, 0, 0, ?4 FROM session_message",
                rusqlite::params![row["id"].as_str(), session, row["type"].as_str(), row["data"].to_string()],
            )
            .expect("write a message");
            for (ordinal, part) in row["parts"].as_array().into_iter().flatten().enumerate() {
                db.execute(
                    "INSERT INTO session_part (message_id, session_id, ordinal, type, time_created, time_updated, data) \
                     VALUES (?1, ?2, ?3, ?4, 0, 0, ?5)",
                    rusqlite::params![
                        row["id"].as_str(),
                        session,
                        i64::try_from(ordinal).expect("a small number"),
                        part["type"].as_str(),
                        part.to_string()
                    ],
                )
                .expect("write a part");
            }
        }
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
