use std::time::Instant;

use super::Origin;
use crate::app::App;
use crate::app::menus::MenuAction;
use crate::project::Hierarchy;
use crate::term::Term;

impl App {
    pub(in crate::app) fn sleep_entries(&self, tab: u64) -> Vec<MenuAction> {
        let agents = self.tab_agents(tab, None);
        let awake = agents.iter().any(|term| !term.asleep()).then_some(MenuAction::SleepTab(tab));
        let asleep = agents.iter().any(|term| term.asleep()).then_some(MenuAction::WakeTab(tab));
        awake.into_iter().chain(asleep).collect()
    }

    pub(in crate::app) fn sleep_entry(&self, pane: u64) -> Option<MenuAction> {
        let term = self.projects.pane_by(pane).filter(|term| term.agent.status().is_some())?;
        Some(if term.asleep() { MenuAction::WakeAgent(pane) } else { MenuAction::SleepAgent(pane) })
    }

    pub(in crate::app) fn sleep_menu_label(action: MenuAction) -> Option<String> {
        match action {
            MenuAction::SleepTab(_) | MenuAction::SleepAgent(_) => Some("sleep".into()),
            MenuAction::WakeTab(_) | MenuAction::WakeAgent(_) => Some("wake".into()),
            _ => None,
        }
    }

    pub(in crate::app) fn sleep_action(&mut self, action: MenuAction) -> Option<MenuAction> {
        let now = Instant::now();
        match action {
            MenuAction::SleepTab(tab) => {
                let panes = self.tab_agents(tab, Some(false)).iter().map(|term| term.id).collect();
                self.ask_sleep(panes, Origin::Window, now);
            }
            MenuAction::SleepAgent(pane) => self.ask_sleep(vec![pane], Origin::Window, now),
            MenuAction::WakeTab(tab) => {
                let panes: Vec<u64> = self.tab_agents(tab, Some(true)).iter().map(|term| term.id).collect();
                for pane in panes {
                    self.wake_or_toast(pane, now);
                }
            }
            MenuAction::WakeAgent(pane) => self.wake_or_toast(pane, now),
            other => return Some(other),
        }
        None
    }

    fn tab_agents(&self, tab: u64, asleep: Option<bool>) -> Vec<&Term> {
        let Some(at) = self.projects.tab_index(tab) else { return Vec::new() };
        let agents = self.projects.tab(at).panes.iter().filter(|term| term.agent.status().is_some());
        agents.filter(|term| asleep.is_none_or(|asleep| term.asleep() == asleep)).collect()
    }
}
