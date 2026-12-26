use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use parking_lot::Mutex;
use ratatui::layout::Rect;

use super::{Asker, Handled, conflict, json, malformed, sized};
use crate::accounts::login::{self, Login};
use crate::accounts::{self, Accounts, links, transfer};
use crate::agents::launch::Launch;
use crate::agents::{self, Known};
use crate::app::App;
use crate::app::event::AppEvent;
use crate::control::accounts::{AccountInfo, AgentInstalled, LoginInfo, ProfileInfo, ProviderInfo};
use crate::control::contract::{Code, Refusal};
use crate::control::{
    AccountAdd, AccountList, AccountLogin, AccountRemove, AccountRename, AccountUse, AccountsInfo, Ids, Item,
    ProfileDelete, ProfileNew, ProfileSet, ProfileUse,
};
use crate::log::{self, Job, Level};
use crate::os::fs::canonical;
use crate::project::{Hierarchy, WorkspaceAt};
use crate::time::Stamp;

mod in_use;

type Key = (Known, String);

#[derive(Debug, Default)]
pub(in crate::app) struct Logins {
    listed: Vec<(Known, Vec<String>)>,
    marks: Vec<Option<SystemTime>>,
    seen: HashMap<Key, LoginInfo>,
    running: HashSet<Key>,
    waiting: Vec<u64>,
    generation: u64,
    page_checked: Option<Instant>,
}

pub(in crate::app) struct AccountState {
    dir: PathBuf,
    removals: Mutex<HashMap<Key, transfer::Removal>>,
    default_homes: Option<PathBuf>,
    pub(in crate::app) logins: Logins,
}

impl Logins {
    pub(in crate::app) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::app) fn page_closed(&mut self) {
        self.page_checked = None;
    }

    pub(in crate::app) fn check_page(&mut self, now: Instant, every: Duration) -> Option<bool> {
        if self.page_checked.is_some_and(|at| now.duration_since(at) < every) {
            return None;
        }
        let first = self.page_checked.replace(now).is_none();
        Some(first)
    }
}

impl AccountState {
    pub(in crate::app) fn new(config_path: &Path) -> Self {
        let logins = Logins { listed: accounts::no_accounts(), ..Logins::default() };
        Self { dir: config_path.with_file_name("accounts"), removals: Mutex::default(), default_homes: None, logins }
    }

    pub(in crate::app) fn move_home(&self, kind: Known, name: &str, path: PathBuf) -> transfer::Home {
        let removal = self.removals.lock().entry((kind, name.to_string())).or_default().clone();
        transfer::Home::Named(path, removal)
    }

    fn removed(&mut self, kind: Known, name: &str) {
        if let Some(removal) = self.removals.get_mut().remove(&(kind, name.to_string())) {
            removal.invalidate();
        }
    }

    pub(in crate::app) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(in crate::app) fn set_dir(&mut self, dir: &Path) {
        self.dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    }

    pub(in crate::app) fn picked(&self, chosen: &BTreeMap<String, String>) -> Accounts {
        Accounts::of(&self.dir, chosen)
    }

    pub(in crate::app) fn default_home(&self, kind: Known) -> Option<PathBuf> {
        match &self.default_homes {
            Some(root) => kind.account().map(|_| root.join(kind.name())),
            None => accounts::default_home(kind),
        }
    }

    #[cfg(test)]
    pub(in crate::app) fn set_default_homes(&mut self, dir: &Path) {
        self.default_homes = Some(dir.to_path_buf());
    }
}

const PROFILE_MAX: usize = 32;
const SYSTEM: &str = "system";

fn known_login(listed: &[(Known, Vec<String>)], (kind, name): &Key) -> bool {
    listed.iter().any(|(k, names)| k == kind && (names.contains(name) || name.is_empty() && !names.is_empty()))
}

fn logs_in(kind: Known, account: &str) -> Result<(), Refusal> {
    if kind.account().is_some_and(|home| !home.login.is_empty()) {
        return Ok(());
    }
    let tab = if account.is_empty() { "with its own login" } else { "of that account" };
    Err(malformed(format!(
        "{} has no login command: start it in a tab {tab} and sign in from its first screen (`cornercase new-tab \
         --account {}={account} -- {}`)",
        kind.title(),
        kind.name(),
        kind.name()
    )))
}

pub(super) fn provider(name: &str) -> Result<Known, Refusal> {
    Known::of(name).filter(|kind| kind.account().is_some()).ok_or_else(|| {
        let known: Vec<&str> = accounts::supported().map(Known::name).collect();
        malformed(format!("`{name}` has no accounts; the agents with accounts are {}", known.join(", ")))
    })
}

fn unknown_profile(name: &str) -> Refusal {
    Refusal::new(Code::NotFound, format!("there is no profile `{name}`; `cornercase profile list` lists them"))
}

fn profile_name(name: &str) -> Result<String, Refusal> {
    let name = name.trim();
    if name.eq_ignore_ascii_case(SYSTEM) {
        return Err(malformed(format!(
            "`{name}` names each agent's own login; give the profile another name, or use `cornercase profile use \
             --system`"
        )));
    }
    if name.is_empty() || name.chars().count() > PROFILE_MAX || name.chars().any(crate::text::hidden) {
        return Err(malformed(format!(
            "`{name}` is not a valid profile name: give one of at most {PROFILE_MAX} characters, without control \
             characters"
        )));
    }
    Ok(name.to_string())
}

impl App {
    pub(in crate::app) fn requested_accounts(
        &self,
        profile: Option<&str>,
        chosen: &BTreeMap<String, String>,
    ) -> Result<Accounts, Refusal> {
        self.requested_accounts_from(None, profile, chosen)
    }

    pub(in crate::app) fn requested_accounts_from(
        &self,
        caller: Option<u64>,
        profile: Option<&str>,
        chosen: &BTreeMap<String, String>,
    ) -> Result<Accounts, Refusal> {
        let mut picked = match profile {
            None => caller
                .and_then(|pane| self.projects.pane_by(pane))
                .map_or_else(|| self.config.selected_accounts().clone(), |term| term.accounts().chosen()),
            Some("") => BTreeMap::new(),
            Some(name) => self.config.profiles.get(name).cloned().ok_or_else(|| unknown_profile(name))?,
        };
        for (name, account) in chosen {
            let kind = Known::of(name).filter(|kind| kind.account().is_some()).ok_or_else(|| {
                let known: Vec<&str> = accounts::supported().map(Known::name).collect();
                Refusal::new(
                    Code::NotFound,
                    format!("`{name}` has no accounts; the agents with accounts are {}", known.join(", ")),
                )
            })?;
            self.known_account(kind, account)?;
            if account.is_empty() {
                picked.remove(kind.name());
            } else {
                picked.insert(kind.name().to_string(), account.clone());
            }
        }
        Ok(Accounts::of(&self.accounts.dir, &picked))
    }

    pub(in crate::app) fn accounts_info(&self, login: Option<Ids>) -> AccountsInfo {
        let providers = accounts::list(&self.accounts.dir)
            .into_iter()
            .map(|(kind, names)| self.provider_info(kind, names))
            .collect();
        let active = self.config.active_profile().map(|(name, _)| name);
        let profiles = self
            .config
            .profiles
            .iter()
            .map(|(name, chosen)| ProfileInfo {
                name: name.clone(),
                accounts: chosen.clone(),
                active: active == Some(name.as_str()),
            })
            .collect();
        let tokens = login::tokens(|name| std::env::var_os(name));
        let profile = active.unwrap_or_default().to_string();
        AccountsInfo { providers, profiles, profile, login, tokens, agents: Vec::new(), projection: None }
    }

    fn checked_accounts_info(&self) -> AccountsInfo {
        let agents = agents::kinds(&self.config)
            .into_iter()
            .map(|agent| {
                let command = agents::command(&self.config, &agent);
                AgentInstalled { installed: agents::installed(&command), agent, command }
            })
            .collect();
        AccountsInfo { agents, ..self.accounts_info(None) }
    }

    fn provider_info(&self, kind: Known, names: Vec<String>) -> ProviderInfo {
        let default = self.accounts.default_home(kind);
        let accounts = names.into_iter().map(|name| self.account_info(kind, name, default.as_deref())).collect();
        ProviderInfo {
            provider: kind.name().to_string(),
            title: kind.title().to_string(),
            env: kind.account().map(|home| home.env.to_string()).unwrap_or_default(),
            accounts,
            system_label: self.saved_label(kind, "").to_string(),
            active: self.config.selected_accounts().get(kind.name()).cloned().unwrap_or_default(),
            system_path: default,
            system_login: self.accounts.logins.seen.get(&(kind, String::new())).cloned(),
        }
    }

    pub(in crate::app) fn account_home(&self, kind: Option<Known>, account: Option<&str>) -> Option<PathBuf> {
        account.zip(kind).map(|(name, kind)| self.account_folder(kind, name))
    }

    fn account_folder(&self, kind: Known, name: &str) -> PathBuf {
        canonical(accounts::path(&self.accounts.dir, kind, name))
    }

    fn account_info(&self, kind: Known, name: String, default: Option<&Path>) -> AccountInfo {
        let path = self.account_folder(kind, &name);
        let unshared = default.map(|default| links::status(kind, default, &path)).unwrap_or_default();
        let login = self.accounts.logins.seen.get(&(kind, name.clone())).cloned();
        let label = self.saved_label(kind, &name).to_string();
        AccountInfo { name, path, unshared, login, label }
    }

    fn account_marks(&self) -> Vec<Option<SystemTime>> {
        let modified = |path: PathBuf| fs::metadata(path).and_then(|meta| meta.modified()).ok();
        std::iter::once(modified(self.accounts.dir.clone()))
            .chain(accounts::supported().map(|kind| modified(self.accounts.dir.join(kind.name()))))
            .collect()
    }

    pub(in crate::app) fn watch_accounts(&mut self) {
        let marks = self.account_marks();
        if marks != self.accounts.logins.marks {
            self.relist_accounts_with(marks);
        }
    }

    pub(in crate::app) fn relist_accounts(&mut self) {
        let marks = self.account_marks();
        self.relist_accounts_with(marks);
    }

    fn relist_accounts_with(&mut self, marks: Vec<Option<SystemTime>>) {
        let listed = accounts::list(&self.accounts.dir);
        let known = |key: &Key| known_login(&listed, key);
        self.accounts.logins.seen.retain(|key, _| known(key));
        if listed != self.accounts.logins.listed {
            self.accounts.logins.generation += 1;
        }
        self.accounts.logins.listed = listed;
        self.accounts.logins.marks = marks;
    }

    pub(in crate::app) fn checking_logins(&self) -> Vec<(Known, String)> {
        let mut running: Vec<(Known, String)> = self.accounts.logins.running.iter().cloned().collect();
        running.sort_by(|a, b| (a.0.name(), &a.1).cmp(&(b.0.name(), &b.1)));
        running
    }

    pub(in crate::app) fn check_logins(&mut self) -> bool {
        let wanted: Vec<Key> = self
            .accounts
            .logins
            .listed
            .iter()
            .filter(|(kind, names)| !names.is_empty() && kind.account().is_some_and(|home| home.status.is_some()))
            .flat_map(|(kind, names)| std::iter::once(String::new()).chain(names.iter().cloned()).map(|n| (*kind, n)))
            .collect();
        for key in wanted {
            self.check_login(key);
        }
        !self.accounts.logins.running.is_empty()
    }

    fn check_login(&mut self, (kind, name): Key) {
        if !self.accounts.logins.running.insert((kind, name.clone())) {
            return;
        }
        let home = if name.is_empty() {
            None
        } else {
            let chosen = BTreeMap::from([(kind.name().to_string(), name.clone())]);
            let Some(account) = Accounts::of(&self.accounts.dir, &chosen).get(kind).cloned() else {
                self.accounts.logins.running.remove(&(kind, name));
                return;
            };
            Some(account.home)
        };
        let system = self.accounts.default_home(kind);
        let program = agents::command(&self.config, kind.name());
        let job =
            Job::new(Level::Debug, "accounts", "login check").with("provider", kind.name()).with("account", &name);
        self.spawn_job(
            job,
            move || {
                Ok(match &home {
                    Some(home) => login::check(kind, &program, home),
                    None => login::check_system(kind, &program, system.as_deref()),
                })
            },
            move |result, _| {
                Some(AppEvent::Login(kind, name, result.unwrap_or_else(|_| Login::of(login::State::Failed))))
            },
        );
    }

    pub(in crate::app) fn login_checked(&mut self, kind: Known, name: String, found: Login) {
        let key = (kind, name);
        self.accounts.logins.running.remove(&key);
        log::debug!("accounts", "login checked", provider = kind.name(), account = key.1, state = found.state.name());
        if known_login(&self.accounts.logins.listed, &key) {
            let checked = Stamp(SystemTime::now()).to_string();
            let info = LoginInfo { state: found.state, email: found.email, plan: found.plan, checked };
            self.accounts.logins.seen.insert(key, info);
        }
        self.refresh_accounts_page();
        if !self.accounts.logins.running.is_empty() {
            return;
        }
        let reply = Ok(json(&self.checked_accounts_info()));
        for key in std::mem::take(&mut self.accounts.logins.waiting) {
            if let Some(pending) = self.clients.requests.take(key) {
                self.refuse_or_answer(pending.client, reply.clone());
            }
        }
    }

    pub(super) fn account_list_request(&mut self, client: u64, list: &AccountList) -> Option<serde_json::Value> {
        self.relist_accounts();
        if !list.check {
            return Some(json(&self.accounts_info(None)));
        }
        if !self.check_logins() {
            return Some(json(&self.checked_accounts_info()));
        }
        let key = self.clients.requests.key();
        self.pend_reading(client, key);
        self.accounts.logins.waiting.push(key);
        None
    }

    fn account_exists(&self, kind: Known, name: &str) -> Result<(), Refusal> {
        if accounts::names(&self.accounts.dir, kind).iter().any(|known| known == name) {
            return Ok(());
        }
        Err(Refusal::new(
            Code::NotFound,
            format!("there is no {} account `{name}`; `cornercase account list` lists them", kind.name()),
        ))
    }

    pub(in crate::app) fn account_add_request(
        &mut self,
        asker: Asker,
        add: &AccountAdd,
        area: Option<Rect>,
        now: Instant,
    ) -> Handled {
        let kind = provider(&add.provider)?;
        self.check_new_account(kind, &add.name)?;
        let place = if add.login { Some(self.login_place(asker, add.workspace, area)?) } else { None };
        let default = self.accounts.default_home(kind);
        let dir = accounts::add(&self.accounts.dir, kind, &add.name, default.as_deref()).map_err(|e| e.to_string())?;
        log::info!("accounts", "account added", provider = kind.name(), account = add.name, path = dir.display());
        self.relist_accounts();
        let Some(place) = place else { return Ok(Some(json(&self.accounts_info(None)))) };
        let login = AccountLogin {
            provider: add.provider.clone(),
            account: add.name.clone(),
            workspace: add.workspace,
            focus: add.focus,
        };
        let (ids, projection) = self.open_login_tab(asker, &login, place, now).map_err(|refusal| {
            Refusal::new(refusal.code, format!("the account `{}` was added, but {}", add.name, refusal.message))
        })?;
        Ok(Some(json(&AccountsInfo { projection, ..self.accounts_info(Some(ids)) })))
    }

    pub(in crate::app) fn account_login_request(
        &mut self,
        asker: Asker,
        login: &AccountLogin,
        area: Option<Rect>,
        now: Instant,
    ) -> Handled {
        let kind = provider(&login.provider)?;
        logs_in(kind, &login.account)?;
        self.known_account(kind, &login.account)?;
        let place = self.login_place(asker, login.workspace, area)?;
        let (ids, projection) = self.open_login_tab(asker, login, place, now)?;
        let pane = ids.pane.unwrap_or_default();
        log::info!("accounts", "login tab opened", provider = kind.name(), account = login.account, pane = pane);
        Ok(Some(json(&AccountsInfo { projection, ..self.accounts_info(Some(ids)) })))
    }

    fn check_new_account(&self, kind: Known, name: &str) -> Result<(), Refusal> {
        if !accounts::valid_new(name) {
            return Err(malformed(format!("`{name}` is not a valid account name: {}", accounts::rule())));
        }
        let names = accounts::names(&self.accounts.dir, kind);
        if names.iter().any(|known| known == name) {
            return Err(conflict(self.config.account_taken(kind.name(), name)));
        }
        if let Some(taken) = accounts::lock_taken(&self.accounts.dir, kind, name) {
            return Err(conflict(taken));
        }
        match self.config.label_taken(kind.name(), name, &names, name) {
            Some(taken) => Err(conflict(taken)),
            None => Ok(()),
        }
    }

    fn login_place(
        &mut self,
        asker: Asker,
        workspace: Option<u64>,
        area: Option<Rect>,
    ) -> Result<(Rect, WorkspaceAt), Refusal> {
        let area = sized(area)?;
        let at = match workspace {
            Some(id) => self.usable_workspace(id)?,
            None => self.here_workspace(asker)?,
        };
        Ok((area, at))
    }

    fn login_line(&self, kind: Known) -> String {
        std::iter::once(agents::command(&self.config, kind.name()))
            .chain(kind.account().into_iter().flat_map(|home| home.login.iter().map(ToString::to_string)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn open_login_tab(
        &mut self,
        asker: Asker,
        login: &AccountLogin,
        (area, at): (Rect, WorkspaceAt),
        now: Instant,
    ) -> Result<(Ids, Option<u64>), Refusal> {
        let kind = provider(&login.provider)?;
        let (chosen, name) = if login.account.is_empty() {
            (BTreeMap::new(), kind.name())
        } else {
            (BTreeMap::from([(kind.name().to_string(), login.account.clone())]), login.account.as_str())
        };
        let given = Accounts::of(&self.accounts.dir, &chosen);
        let tab = self
            .push_tab_in(at, area, Some(format!("{name} login")), given)
            .map_err(|e| format!("its login tab could not open: {e}"))?;
        let ids = self.ids_of_tab(tab);
        let pane = ids.pane.unwrap_or_default();
        self.adopt(pane, asker.caller);
        let projection = self.show_if(asker.view, login.focus, Item::Pane(pane))?;
        self.agents.launches.add(Launch::command(pane, self.login_line(kind), now));
        Ok((ids, projection))
    }

    pub(in crate::app) fn account_remove_request(&mut self, remove: &AccountRemove) -> Handled {
        let kind = provider(&remove.provider)?;
        self.account_exists(kind, &remove.name)?;
        self.readable_config()?;
        if let Some(uses) = self.account_in_use(kind, &remove.name) {
            log::info!("accounts", "account in use, not removed", provider = kind.name(), account = remove.name);
            return Err(conflict(uses.message()));
        }
        accounts::remove(&self.accounts.dir, kind, &remove.name).map_err(|e| e.to_string())?;
        self.accounts.removed(kind, &remove.name);
        self.forget_restarts_to(kind, &remove.name);
        log::info!("accounts", "account removed", provider = kind.name(), account = remove.name);
        self.relist_accounts();
        let (provider, name) = (kind.name(), remove.name.as_str());
        self.change_config_for(|config| config.forget_account(provider, name))?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    fn saved_label(&self, kind: Known, name: &str) -> &str {
        self.config.account_names.get(kind.name()).and_then(|labels| labels.get(name)).map_or("", String::as_str)
    }

    pub(super) fn known_account(&self, kind: Known, name: &str) -> Result<(), Refusal> {
        if name.is_empty() { Ok(()) } else { self.account_exists(kind, name) }
    }

    pub(in crate::app) fn account_rename_request(&mut self, rename: &AccountRename) -> Handled {
        let kind = provider(&rename.provider)?;
        self.readable_config()?;
        self.known_account(kind, &rename.account)?;
        let label = rename.label.trim().to_string();
        if label.chars().count() > PROFILE_MAX || label.chars().any(crate::text::hidden) {
            return Err(malformed(format!(
                "`{label}` is not a valid account name: give one of at most {PROFILE_MAX} characters, without control \
                 characters"
            )));
        }
        let account = rename.account.clone();
        if !label.is_empty() {
            let names = accounts::names(&self.accounts.dir, kind);
            if let Some(taken) = self.config.label_taken(kind.name(), &label, &names, &account) {
                return Err(conflict(taken));
            }
        }
        let provider = kind.name().to_string();
        log::info!("accounts", "account renamed", provider = provider, account = account, cleared = label.is_empty());
        self.change_config_for(|config| {
            let labels = config.account_names.entry(provider.clone()).or_default();
            if label.is_empty() {
                labels.remove(&account);
            } else {
                labels.insert(account, label);
            }
            if labels.is_empty() {
                config.account_names.remove(&provider);
            }
        })?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    pub(in crate::app) fn account_use_request(&mut self, chosen: &AccountUse) -> Handled {
        let kind = provider(&chosen.provider)?;
        self.readable_config()?;
        self.known_account(kind, &chosen.account)?;
        let (provider, account) = (kind.name().to_string(), chosen.account.clone());
        log::info!("accounts", "account used", provider = provider, account = account);
        self.change_config_for(|config| {
            let mut selected = config.selected_accounts().clone();
            if account.is_empty() {
                selected.remove(&provider);
            } else {
                selected.insert(provider, account);
            }
            config.active_accounts = selected;
            config.profile.clear();
        })?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    pub(in crate::app) fn profile_new_request(&mut self, new: &ProfileNew) -> Handled {
        let name = profile_name(&new.name)?;
        self.readable_config()?;
        if self.config.profiles.contains_key(&name) {
            return Err(conflict(format!("the profile `{name}` already exists")));
        }
        for (provider_name, account) in &new.accounts {
            self.account_exists(provider(provider_name)?, account)?;
        }
        let chosen = new.accounts.clone();
        self.change_config_for(|config| drop(config.profiles.insert(name, chosen)))?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    pub(in crate::app) fn profile_set_request(&mut self, set: &ProfileSet) -> Handled {
        self.readable_config()?;
        if !self.config.profiles.contains_key(&set.name) {
            return Err(unknown_profile(&set.name));
        }
        let kind = match (&set.provider, &set.account) {
            (Some(name), account) => Some((provider(name)?, account.clone())),
            (None, Some(_)) => return Err(malformed("say which agent the account is for")),
            (None, None) if set.rename.is_none() => {
                return Err(malformed("say what changes: an agent's account, or a new name"));
            }
            (None, None) => None,
        };
        if let Some((kind, Some(account))) = &kind {
            self.account_exists(*kind, account)?;
        }
        let rename = set.rename.as_deref().map(profile_name).transpose()?.filter(|to| *to != set.name);
        if let Some(to) = rename.as_ref().filter(|to| self.config.profiles.contains_key(*to)) {
            return Err(conflict(format!("the profile `{to}` already exists")));
        }
        let name = set.name.clone();
        self.change_config_for(|config| {
            let Some(mut chosen) = config.profiles.remove(&name) else { return };
            match kind {
                Some((kind, Some(account))) => drop(chosen.insert(kind.name().to_string(), account)),
                Some((kind, None)) => drop(chosen.remove(kind.name())),
                None => {}
            }
            let to = rename.unwrap_or_else(|| name.clone());
            if config.profile == name {
                config.profile.clone_from(&to);
            }
            config.profiles.insert(to, chosen);
        })?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    pub(in crate::app) fn profile_use_request(&mut self, wanted: &ProfileUse) -> Handled {
        self.readable_config()?;
        if !wanted.name.is_empty() && !self.config.profiles.contains_key(&wanted.name) {
            return Err(unknown_profile(&wanted.name));
        }
        let name = wanted.name.clone();
        self.change_config_for(|config| {
            if name.is_empty() {
                config.active_accounts.clear();
            }
            config.profile = name;
        })?;
        Ok(Some(json(&self.accounts_info(None))))
    }

    pub(in crate::app) fn profile_delete_request(&mut self, delete: &ProfileDelete) -> Handled {
        self.readable_config()?;
        if !self.config.profiles.contains_key(&delete.name) {
            return Err(unknown_profile(&delete.name));
        }
        let name = delete.name.clone();
        self.change_config_for(|config| {
            config.profiles.remove(&name);
            if config.profile == name {
                config.profile.clear();
            }
        })?;
        Ok(Some(json(&self.accounts_info(None))))
    }
}

impl App {
    pub(in crate::app) fn has_accounts(&self) -> bool {
        self.accounts.logins.listed.iter().any(|(_, names)| !names.is_empty())
    }

    pub(in crate::app) fn listed_accounts(&self) -> &[(Known, Vec<String>)] {
        &self.accounts.logins.listed
    }
}

#[cfg(test)]
#[cfg(unix)]
impl App {
    pub(in crate::app) fn account_login(&self, kind: Known, name: &str) -> Option<&LoginInfo> {
        self.accounts.logins.seen.get(&(kind, name.to_string()))
    }

    pub(in crate::app) fn checking_login(&self, kind: Known, name: &str) -> bool {
        self.accounts.logins.running.contains(&(kind, name.to_string()))
    }
}
