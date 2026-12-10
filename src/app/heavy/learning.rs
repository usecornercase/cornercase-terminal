use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use super::HeavyEvent;
use crate::app::App;
use crate::app::event::AppEvent;
use crate::heavy::Turn;
use crate::heavy::learned::{self, End, Figures, Key, Ran, Source};
use crate::log::{self, Job};
use crate::project::Hierarchy;
use crate::{git, persist, time};

impl App {
    pub(crate) fn set_heavy_learned(&mut self, path: PathBuf) {
        self.machines.heavy.learned = learned::load(&path);
        self.machines.heavy.learned_path = Some(path);
    }

    pub(in crate::app) fn heavy_key(&self, command: &[String], folder: Option<&str>, pane: Option<u64>) -> Key {
        let folder = folder.map(|folder| crate::os::fs::canonical(PathBuf::from(folder))).or_else(|| {
            let (path, _) = self.projects.tab_with_pane(pane?)?;
            Some(path.to_path_buf())
        });
        let Some(folder) = folder else { return Key::of(b"", b"", command) };
        let (project, within) = self.heavy_project(&folder);
        key_of(&project, &within, command)
    }

    fn heavy_project(&self, folder: &Path) -> (PathBuf, Vec<u8>) {
        if let Some((common, top)) = git::shared(folder) {
            return (common, inner(folder, &top));
        }
        let known = self.projects.iter().flat_map(|project| {
            let workspaces = project.workspaces.iter().map(|workspace| workspace.path.as_path());
            std::iter::once(project.path.as_path()).chain(workspaces).map(move |path| (&project.path, path))
        });
        let holder = known.filter(|(_, path)| folder.starts_with(path)).max_by_key(|(_, path)| path.as_os_str().len());
        holder.map_or_else(
            || (folder.to_path_buf(), Vec::new()),
            |(project, path)| (project.clone(), inner(folder, path)),
        )
    }

    pub(in crate::app) fn heavy_figures(&self, key: &Key, given: Option<u64>) -> (Figures, Option<Key>) {
        let learned = &self.machines.heavy.learned;
        let figures = learned.figures(key, given, self.config.heavy_memory());
        let origin = figures.source.learned().then(|| learned.origin(key)).flatten();
        (figures, origin)
    }

    pub(super) fn record_heavy(&mut self, turn: &Turn, end: End, now: Instant) {
        let Some((peak, took)) = turn.ran(now) else { return };
        let ran = Ran { peak, took, end };
        if !self.machines.heavy.learned.record(&turn.asked().key, &ran, time::now()) {
            return;
        }
        let ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX);
        log::info!("heavy", "run recorded", turn = turn.id(), peak = peak, ms = ms, end = end.name());
        self.save_heavy_learned();
    }

    fn save_heavy_learned(&mut self) {
        let state = &mut self.machines.heavy;
        let Some(path) = state.learned_path.clone() else { return };
        if state.saving {
            state.unsaved = true;
            return;
        }
        state.saving = true;
        state.unsaved = false;
        state.learned.prune(time::now());
        let learned = state.learned.clone();
        let job = Job::new(log::Level::Debug, "heavy", "save");
        self.spawn_job(
            job,
            move || Ok(persist::write(&path, &learned, true)?),
            |result, _| {
                if let Err(error) = result {
                    log::warning!("heavy", "cannot save what heavy commands used", error = error);
                }
                Some(AppEvent::Heavy(HeavyEvent::Saved))
            },
        );
    }

    pub(super) fn heavy_saved(&mut self) {
        let state = &mut self.machines.heavy;
        state.saving = false;
        if state.unsaved {
            self.save_heavy_learned();
        }
    }

    pub(in crate::app) fn forget_learned(&mut self, only: Option<&Key>) -> usize {
        let forgotten = self.machines.heavy.learned.forget(only);
        if forgotten > 0 {
            log::info!("heavy", "forgot what was measured", commands = forgotten);
            self.save_heavy_learned();
            self.refigure_waiting();
        }
        self.heavy_rows_changed();
        forgotten
    }

    fn refigure_waiting(&mut self) {
        let waiting: Vec<(u64, Key, Option<u64>)> = self
            .machines
            .heavy
            .turns
            .waiting()
            .map(|turn| {
                let asked = turn.asked();
                (turn.id(), asked.key.clone(), (asked.source == Source::Given).then_some(asked.needs))
            })
            .collect();
        for (turn, key, given) in waiting {
            let (figures, origin) = self.heavy_figures(&key, given);
            self.machines.heavy.turns.refigured(turn, figures, origin);
        }
        self.decide_heavy(Instant::now(), None);
    }
}

fn key_of(project: &Path, within: &[u8], command: &[String]) -> Key {
    Key::of(project.as_os_str().as_encoded_bytes(), within, command)
}

fn inner(folder: &Path, top: &Path) -> Vec<u8> {
    let rest = folder.strip_prefix(top).unwrap_or(Path::new(""));
    let words: Vec<&[u8]> = rest
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.as_encoded_bytes()),
            _ => None,
        })
        .collect();
    words.join(&b'/')
}

#[cfg(test)]
mod tests;
