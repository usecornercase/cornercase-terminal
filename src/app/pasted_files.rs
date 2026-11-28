use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::App;
use crate::files::pasted;
use crate::log::{Job, Level};
use crate::project::Hierarchy;

#[derive(Default)]
pub(super) struct PastedFiles {
    dir: Option<PathBuf>,
    kept: Vec<Kept>,
}

pub(in crate::app) struct Kept {
    pub(in crate::app) pane: u64,
    pub(in crate::app) paste: u64,
    pub(in crate::app) path: String,
    pub(in crate::app) dir: PathBuf,
}

impl PastedFiles {
    pub(super) fn folder(&self) -> Option<PathBuf> {
        self.dir.clone()
    }

    pub(super) fn folders(&self) -> Vec<PathBuf> {
        self.kept.iter().map(|kept| kept.dir.clone()).collect()
    }

    pub(in crate::app) fn keep(&mut self, kept: Kept) {
        self.kept.push(kept);
    }

    pub(in crate::app) fn find(&self, pane: u64, path: &str) -> Option<u64> {
        self.kept.iter().find(|kept| kept.pane == pane && kept.path == path).map(|kept| kept.paste)
    }

    pub(in crate::app) fn forget(&mut self, paste: u64) -> Option<PathBuf> {
        let at = self.kept.iter().position(|kept| kept.paste == paste)?;
        Some(self.kept.remove(at).dir)
    }

    fn gone(&mut self, alive: impl Fn(u64) -> bool) -> Vec<PathBuf> {
        let (gone, kept): (Vec<Kept>, _) =
            std::mem::take(&mut self.kept).into_iter().partition(|kept| !alive(kept.pane));
        self.kept = kept;
        gone.into_iter().map(|kept| kept.dir).collect()
    }
}

impl App {
    pub(crate) fn set_pasted_dir(&mut self, dir: &Path) {
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        self.clients.pasted.dir = Some(dir.clone());
        let before = SystemTime::now().checked_sub(pasted::KEEP_FOR).unwrap_or(SystemTime::UNIX_EPOCH);
        self.spawn_job(
            Job::new(Level::Debug, "files", "pasted swept"),
            move || {
                pasted::sweep(&dir, &[], before);
                Ok(())
            },
            |_, _| None,
        );
    }

    pub(super) fn forget_pasted(&mut self) {
        let projects = &self.projects;
        let gone = self.clients.pasted.gone(|pane| projects.pane_by(pane).is_some());
        if !gone.is_empty() {
            self.drop_pasted(gone);
        }
    }

    pub(in crate::app) fn drop_pasted(&self, dirs: Vec<PathBuf>) {
        self.spawn_job(
            Job::new(Level::Debug, "files", "pasted removed"),
            move || {
                pasted::remove(&dirs);
                Ok(())
            },
            |_, _| None,
        );
    }
}
