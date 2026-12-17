use std::path::{Path, PathBuf};

use ratatui::layout::Rect;

use crate::accounts::{Accounts, Seen};
use crate::agents::{Known, activity};
use crate::app::App;
use crate::error::Result;
use crate::flows::Role;
use crate::log;
use crate::state::PaneState;
use crate::term::Term;

pub(in crate::app) struct Dormant<'a> {
    pub(in crate::app) pane: &'a PaneState,
    pub(in crate::app) role: Option<&'a Role>,
    pub(in crate::app) run: Option<&'a Path>,
    pub(in crate::app) gone: &'a [(String, String)],
    pub(in crate::app) apart: bool,
}

impl App {
    pub(in crate::app) fn restored_term(
        &mut self,
        area: Rect,
        cwd: PathBuf,
        dormant: &Dormant<'_>,
        accounts: Accounts,
    ) -> Result<Term> {
        if !dormant.apart
            && let Some(term) = self.restore_asleep(area, &cwd, dormant, &accounts)?
        {
            return Ok(term);
        }
        self.spawn_in(area, cwd, dormant.run, accounts)
    }

    fn restore_asleep(
        &mut self,
        area: Rect,
        cwd: &Path,
        dormant: &Dormant<'_>,
        accounts: &Accounts,
    ) -> Result<Option<Term>> {
        let Dormant { pane, role, run, gone, .. } = *dormant;
        let Some(agent) = pane.agent.as_ref().filter(|_| pane.asleep) else { return Ok(None) };
        let lost = gone.iter().any(|(kind, name)| *kind == agent.kind && agent.account.as_ref() == Some(name));
        if lost || self.resume_line(role, agent, run).is_none() {
            return Ok(None);
        }
        let id = self.take_id();
        let size = self.pane_size(area);
        let mut term = Term::asleep_at(id, size, Some(cwd.to_path_buf()), self.terminal_theme())?;
        term.set_accounts(accounts.clone());
        if let Some(kind) = Known::of(&agent.kind) {
            let files = Some(pane.conversation_files.clone()).filter(|files| !files.is_empty());
            term.sleeps_as(Seen::known(kind, accounts.name(kind).map(str::to_string)), files);
        }
        term.resume = Some(agent.clone());
        term.agent = activity::Pane::asleep(&agent.kind, pane.done, pane.pending);
        log::info!("app", "agent kept asleep", pane = id, agent = agent.kind);
        Ok(Some(term))
    }
}
