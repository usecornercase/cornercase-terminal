use crate::agents::Known;
use crate::app::App;
use crate::app::bots::Live;
use crate::app::closed_agents::Kept;
use crate::machines::memory::{is_auto, is_here};
use crate::project::Hierarchy;
use crate::queue::State;
use crate::recap::Choice;

const SHOWN: usize = 3;

struct Use {
    clause: String,
    short: String,
    fix: String,
}

struct Item {
    full: String,
    short: String,
}

struct Words {
    one: [&'static str; 2],
    many: [&'static str; 2],
    short: [&'static str; 2],
}

pub(in crate::app) struct Uses {
    lead: String,
    found: Vec<Use>,
}

impl Uses {
    pub(in crate::app) fn message(&self) -> String {
        let clauses: Vec<&str> = self.found.iter().map(|used| used.clause.as_str()).collect();
        let fixes: Vec<&str> = self.found.iter().map(|used| used.fix.as_str()).collect();
        format!("{}: {}. To remove it, first {}.", self.lead, clauses.join("; "), fixes.join("; "))
    }

    pub(in crate::app) fn notice(&self) -> String {
        let shorts: Vec<&str> = self.found.iter().map(|used| used.short.as_str()).collect();
        format!("{}: {}", self.lead, shorts.join(", "))
    }
}

fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] if items.len() <= SHOWN => format!("{} and {last}", first.join(", ")),
        [..] => format!("{} and {} more", items[..SHOWN].join(", "), items.len() - SHOWN),
    }
}

fn item(full: String, short: impl Into<String>) -> Item {
    Item { full, short: short.into() }
}

fn used(items: &[Item], words: &Words, fix: String) -> Option<Use> {
    let single = items.len() == 1;
    let [before, after] = if single { words.one } else { words.many };
    let full: Vec<String> = items.iter().map(|item| item.full.clone()).collect();
    let short: Vec<String> = items.iter().map(|item| item.short.clone()).collect();
    let name = words.short[usize::from(!single)];
    (!items.is_empty()).then(|| Use {
        clause: format!("{before}{}{after}", listed(&full)),
        short: format!("{name}{}", listed(&short)),
        fix,
    })
}

fn quoted(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', r"'\''"))
    }
}

impl App {
    pub(in crate::app) fn account_in_use(&self, kind: Known, name: &str) -> Option<Uses> {
        let found: Vec<Use> = [
            self.panes_on(kind, name),
            self.closed_on(kind, name),
            self.queued_on(kind, name),
            self.starts_on(kind, name),
            self.bots_on(kind, name),
            self.profiles_on(kind, name),
            self.recap_on(kind, name),
            self.default_on(kind, name),
        ]
        .into_iter()
        .flatten()
        .collect();
        let lead = format!("the {} account `{name}` is in use, so nothing was removed", kind.name());
        (!found.is_empty()).then_some(Uses { lead, found })
    }

    fn panes_on(&self, kind: Known, name: &str) -> Option<Use> {
        let on = |accounts: Option<&str>| accounts == Some(name);
        let panes: Vec<u64> = self
            .projects
            .terms()
            .filter(|term| on(term.accounts().name(kind)) || term.agent_account() == Some((kind, Some(name))))
            .map(|term| term.id)
            .collect();
        let items: Vec<Item> = panes
            .iter()
            .map(|pane| {
                item(format!("{pane} ({})", self.pane_place(*pane).as_deref().unwrap_or("no tab")), pane.to_string())
            })
            .collect();
        let words = Words { one: ["pane ", " uses it"], many: ["panes ", " use it"], short: ["pane ", "panes "] };
        used(&items, &words, self.panes_fix(kind, &panes))
    }

    fn panes_fix(&self, kind: Known, panes: &[u64]) -> String {
        let agent = kind.name();
        let seat = panes.iter().find_map(|pane| self.seat(*pane).map(|(run, _)| run.id));
        let free = panes.iter().find(|pane| self.seat(**pane).is_none());
        let mut fixes = Vec::new();
        if let Some(pane) = free {
            let command = format!("cornercase account restart {agent} OTHER --pane {pane}");
            fixes.push(format!("move the panes to another account (`{command}`) or close them"));
        }
        if let Some(run) = seat {
            let command = format!("cornercase flow account --run {run} --account {agent}=OTHER");
            fixes.push(format!("change the flow team's account (`{command}`, or the Flow panel)"));
        }
        fixes.join("; ")
    }

    fn closed_on(&self, kind: Known, name: &str) -> Option<Use> {
        let kept: Vec<&Kept> = self.agents.closed.all().filter(|kept| kept_on(kept, kind, name)).collect();
        let items: Vec<Item> = kept
            .iter()
            .map(|kept| match self.projects.workspace_index(kept.workspace) {
                Some(at) => {
                    item(format!("{} (workspace {})", self.place_name(at), kept.workspace), self.place_name(at))
                }
                None => item(format!("workspace {}", kept.workspace), format!("workspace {}", kept.workspace)),
            })
            .collect();
        let words = Words {
            one: ["the closed agents of ", " would reopen on it"],
            many: ["the closed agents of ", " would reopen on it"],
            short: ["closed agents of ", "closed agents of "],
        };
        let workspace = kept.first().map_or(0, |kept| kept.workspace);
        used(&items, &words, format!("forget the closed agents (`cornercase agents forget --workspace {workspace}`)"))
    }

    fn queued_on(&self, kind: Known, name: &str) -> Option<Use> {
        let entries: Vec<(u64, &str, bool)> = self
            .panels
            .queued
            .queue()
            .entries
            .iter()
            .filter(|entry| matches!(entry.state, State::Pending | State::Starting))
            .filter(|entry| entry.task.machine.as_deref().is_none_or(|machine| is_auto(machine) || is_here(machine)))
            .filter(|entry| entry.task.accounts.get(kind.name()).is_some_and(|used| used == name))
            .map(|entry| (entry.id, entry.task.label.as_str(), entry.state == State::Starting))
            .collect();
        let items: Vec<Item> =
            entries.iter().map(|(id, label, _)| item(format!("{id} ({label})"), id.to_string())).collect();
        let words = Words {
            one: ["queue entry ", " starts on it"],
            many: ["queue entries ", " start on it"],
            short: ["queue entry ", "queue entries "],
        };
        used(&items, &words, queue_fix(&entries))
    }

    fn starts_on(&self, kind: Known, name: &str) -> Option<Use> {
        let held = self.clients.requests.starting_accounts().any(|accounts| accounts.name(kind) == Some(name));
        held.then(|| Use {
            clause: "an agent is still starting with it".to_string(),
            short: "a start in progress".to_string(),
            fix: "wait for the start to finish (a few seconds), then move its panes to another account or close them"
                .to_string(),
        })
    }

    fn bots_on(&self, kind: Known, name: &str) -> Option<Use> {
        let bots: Vec<(&str, &str)> = self
            .panels
            .bots
            .live
            .iter()
            .filter(|live| live.bot.agent == kind.name() && bot_on(live, name))
            .map(|live| (live.bot.id.as_str(), live.bot.name.as_str()))
            .collect();
        let items: Vec<Item> = bots.iter().map(|(_, bot)| item(format!("`{bot}`"), format!("`{bot}`"))).collect();
        let words =
            Words { one: ["bot ", " answers on it"], many: ["bots ", " answer on it"], short: ["bot ", "bots "] };
        let first = bots.first().map_or("", |(id, _)| *id);
        let edit = format!("give the bots another account (`cornercase bot edit {first} --account OTHER`)");
        used(&items, &words, format!("{edit}, and wait for the turns and routine runs already on it to end"))
    }

    fn profiles_on(&self, kind: Known, name: &str) -> Option<Use> {
        let active = self.config.active_profile().map(|(active, _)| active);
        let profiles: Vec<&str> = self
            .config
            .profiles
            .iter()
            .filter(|(_, chosen)| chosen.get(kind.name()).is_some_and(|used| used == name))
            .map(|(profile, _)| profile.as_str())
            .collect();
        let items: Vec<Item> = profiles
            .iter()
            .map(|profile| {
                let mark = if active == Some(*profile) { " (active)" } else { "" };
                item(format!("`{profile}`{mark}"), format!("`{profile}`"))
            })
            .collect();
        let words = Words {
            one: ["the profile ", " names it"],
            many: ["the profiles ", " name it"],
            short: ["profile ", "profiles "],
        };
        let first = quoted(profiles.first().copied().unwrap_or_default());
        used(
            &items,
            &words,
            format!("change the profiles (`cornercase profile set --provider {} -- {first}`)", kind.name()),
        )
    }

    fn recap_on(&self, kind: Known, name: &str) -> Option<Use> {
        let configured = self.config.recap_account.trim() == name && self.recap_agent(None) == kind;
        let running = Choice::ALL
            .iter()
            .map(|choice| self.panels.recap.run(*choice))
            .any(|run| run.running && run.options.agent == kind.name() && run.options.account.as_deref() == Some(name));
        let fix = match (configured, running) {
            (true, true) => {
                "pick another account for the recap in Settings › Recap and wait for the recap now running to end"
            }
            (true, false) => "pick another account for the recap in Settings › Recap",
            _ => "wait for the recap now running to end",
        };
        (configured || running).then(|| Use {
            clause: "the recap writes with it".to_string(),
            short: "the recap".to_string(),
            fix: fix.to_string(),
        })
    }

    fn default_on(&self, kind: Known, name: &str) -> Option<Use> {
        let default = self.config.active_accounts.get(kind.name()).is_some_and(|used| used == name);
        default.then(|| Use {
            clause: "it is the default".to_string(),
            short: "the default".to_string(),
            fix: format!(
                "pick another default (`cornercase account use {} OTHER`, or `--system` for the agent's own login, \
                 or Settings › Accounts)",
                kind.name()
            ),
        })
    }
}

fn queue_fix(entries: &[(u64, &str, bool)]) -> String {
    let mut fixes = Vec::new();
    if let Some((id, ..)) = entries.iter().find(|(.., starting)| !starting) {
        fixes.push(format!("remove the queue entries (`cornercase queue remove {id}`)"));
    }
    if entries.iter().any(|(.., starting)| *starting) {
        fixes.push(
            "wait for the entries already starting to finish (`queue remove` refuses them), then move their panes to \
             another account or close them"
                .to_string(),
        );
    }
    fixes.join("; ")
}

fn bot_on(live: &Live, name: &str) -> bool {
    let named = |account: &Option<String>| account.as_deref() == Some(name);
    named(&live.bot.account)
        || live.turn.as_ref().is_some_and(|turn| named(&turn.account))
        || live.runs.iter().any(|run| named(&run.account))
}

fn kept_on(kept: &Kept, kind: Known, name: &str) -> bool {
    kept.tabs.iter().flat_map(|tab| &tab.panes).any(|pane| {
        pane.accounts.get(kind.name()).is_some_and(|used| used == name)
            || pane
                .agent
                .as_ref()
                .is_some_and(|agent| agent.kind == kind.name() && agent.account.as_deref() == Some(name))
    })
}
