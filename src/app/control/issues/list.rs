use std::thread;

use super::{source_named, stale};
use crate::app::App;
use crate::app::control::{Asker, Handled, json, malformed};
use crate::app::trackers::{IssueReply, Listing, Target, Ticket};
use crate::control::IssueList;
use crate::control::contract::Refusal;
use crate::control::issues::{IssueInfo, ListedInfo, Lists, Searched};
use crate::error::{Error, Result};
use crate::git;
use crate::issues::{self, Account, Client, Issue, Listed, Page, Query, Source, found_in};
use crate::log::{Job, Level};
use crate::project::Hierarchy;

const AT_ONCE: usize = 8;

struct Entry {
    target: Target,
    issues: Vec<Issue>,
    cached: bool,
    error: Option<String>,
    next: Option<String>,
    local: bool,
}

impl Entry {
    fn failed(target: Target, error: String) -> Self {
        Self { target, issues: Vec::new(), cached: false, error: Some(error), next: None, local: false }
    }

    fn repository_project(&self) -> Option<u64> {
        self.target.source.in_repository().then_some(self.target.project)
    }

    fn searched(&self, searched: bool) -> Option<Searched> {
        let has_list = self.error.is_none() || self.cached;
        (searched && has_list).then_some(if self.local || self.cached { Searched::Local } else { Searched::Tracker })
    }
}

struct Reached {
    asks: Vec<(Target, Client)>,
    epochs: Vec<(Source, u64)>,
    unavailable: Vec<(Source, String)>,
}

fn unavailable_entries(unavailable: Vec<(Source, String)>, project: u64) -> impl Iterator<Item = Entry> {
    unavailable.into_iter().map(move |(source, error)| Entry::failed(Target { source, project }, error))
}

fn list_all(asks: &[(Target, Client)], listing: &Listing) -> Vec<(Target, Result<Listed>)> {
    asks.chunks(AT_ONCE)
        .flat_map(|chunk| {
            thread::scope(|scope| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|(target, client)| (*target, scope.spawn(|| client.list(&listing.query, &listing.page))))
                    .collect();
                let joined = handles.into_iter().map(|(target, handle)| (target, handle.join()));
                joined.map(|(target, result)| (target, result.unwrap_or(Err(Error::Bug)))).collect::<Vec<_>>()
            })
        })
        .collect()
}

fn list_refusal(list: &IssueList, chosen: Option<Source>) -> std::result::Result<(), Refusal> {
    let paged = list.after.is_some();
    let checks = [
        (paged && chosen.is_none(), "a page continues one tracker's list: name its source"),
        (paged && list.cached, "a cached list has one page"),
        (paged && list.all_projects, "a page continues one project's list: name the project"),
        (paged && chosen == Some(Source::Asana), "Asana lists have no pages"),
        (list.all_projects && list.project.is_some(), "every project is listed: leave the project out"),
    ];
    checks.into_iter().find(|(refused, _)| *refused).map_or(Ok(()), |(_, why)| Err(malformed(why)))
}

fn list_query(list: &IssueList, chosen: Option<Source>) -> std::result::Result<Query, Refusal> {
    let people = [list.people[0].to_issues().map_err(malformed)?, list.people[1].to_issues().map_err(malformed)?];
    let named_person = people.iter().any(|who| matches!(who, issues::Who::Person(_) | issues::Who::User { .. }));
    if chosen.is_none() && named_person {
        return Err(malformed("a person belongs to one tracker: name its source"));
    }
    Ok(Query { closed: list.closed, people })
}

fn needle(page: &Page) -> String {
    page.search.to_lowercase()
}

impl App {
    pub(in crate::app::control) fn issue_list_request(
        &mut self,
        client: u64,
        asker: Asker,
        list: &IssueList,
    ) -> Handled {
        let (_, project) = self.issue_project(asker, list.project)?;
        let chosen = list.source.as_deref().map(source_named).transpose()?;
        let query = list_query(list, chosen)?;
        list_refusal(list, chosen)?;
        let search = list.query.as_deref().map(str::trim).unwrap_or_default().to_string();
        let listing = Listing { query, page: Page { search, after: list.after.clone() } };
        let targets = self.list_targets(project, chosen, list.all_projects);
        let reached = self.reach_targets(&targets);
        if list.cached || reached.asks.is_empty() {
            let Reached { asks, unavailable, .. } = reached;
            let mut entries = self.cached_entries(&asks, &listing);
            entries.extend(unavailable_entries(unavailable, project));
            return Ok(Some(json(&self.lists_answer(project, &entries, !listing.page.search.is_empty()))));
        }
        let job = Job::new(Level::Info, "issues", "list")
            .with("sources", reached.asks.len())
            .with("project", project)
            .with("all_projects", list.all_projects)
            .with("search", !listing.page.search.is_empty())
            .with("page", listing.page.after.is_some());
        let key = self.spawn_lists(project, listing, reached, job);
        self.wait_reading(client, key);
        Ok(None)
    }

    fn spawn_lists(&mut self, project: u64, listing: Listing, reached: Reached, job: Job) -> u64 {
        let Reached { asks, epochs, unavailable } = reached;
        let ticket = Ticket { key: self.clients.requests.key(), project, epochs };
        let key = ticket.key;
        let order: Vec<Target> = asks.iter().map(|(target, _)| *target).collect();
        let wanted = listing.clone();
        self.spawn_job(
            job,
            move || Ok(list_all(&asks, &wanted)),
            move |result, _| {
                let lists = result.unwrap_or_else(|_| order.into_iter().map(|t| (t, Err(Error::Bug))).collect());
                Some(ticket.replied(IssueReply::Lists { listing, lists, unavailable }))
            },
        );
        key
    }

    fn list_targets(&self, project: u64, chosen: Option<Source>, all: bool) -> Vec<Target> {
        let here = |source| Target { source, project };
        if !all {
            return match chosen {
                Some(source) => vec![here(source)],
                None => self.issue_sources(project).into_iter().map(here).collect(),
            };
        }
        let mut targets: Vec<Target> = match chosen {
            Some(source) => (!source.in_repository()).then(|| here(source)).into_iter().collect(),
            None => self.issue_sources(project).into_iter().filter(|s| !s.in_repository()).map(here).collect(),
        };
        let gitlab = self.token(Source::Gitlab).is_some();
        targets.extend(self.projects.iter().filter(|open| !open.closing).filter_map(|open| {
            let source = self.repository_source(open.id, gitlab)?;
            chosen.is_none_or(|wanted| wanted == source).then_some(Target { source, project: open.id })
        }));
        targets
    }

    fn reach_targets(&self, targets: &[Target]) -> Reached {
        let mut reached = Reached { asks: Vec::new(), epochs: Vec::new(), unavailable: Vec::new() };
        for &target in targets {
            let source = target.source;
            if source.in_repository() && !self.in_git(target.project) {
                reached.unavailable.push((source, "this project is not in a git repository".to_string()));
            } else if let Some(api) = self.client(source, target.project) {
                reached
                    .epochs
                    .extend(reached.epochs.iter().all(|(s, _)| *s != source).then(|| (source, self.epoch(source))));
                reached.asks.push((target, api));
            } else {
                reached.unavailable.push((source, format!("{} is not connected", source.name())));
            }
        }
        reached
    }

    fn in_git(&self, project: u64) -> bool {
        self.projects.project_index(project).is_some_and(|p| git::branch(&self.projects[p].path).is_some())
    }

    fn cached_entries(&mut self, asks: &[(Target, Client)], listing: &Listing) -> Vec<Entry> {
        asks.iter().map(|(target, _)| self.cached_entry(*target, listing, None)).collect()
    }

    fn cached_entry(&mut self, target: Target, listing: &Listing, error: Option<String>) -> Entry {
        let key = self.cache_key(target.source, target.project, &listing.query);
        let found = self.issues.cache.get(&key);
        let needle = needle(&listing.page);
        let cached = found.is_some();
        let issues = found
            .unwrap_or_default()
            .into_iter()
            .filter(|issue| needle.is_empty() || found_in(issue, &needle))
            .collect();
        Entry { target, issues, cached, error, next: None, local: !needle.is_empty() }
    }

    fn lists_answer(&self, project: u64, entries: &[Entry], searched: bool) -> Lists {
        let sources = entries.iter().map(|entry| self.listed_info(entry, searched)).collect();
        let mut merged: Vec<(&Issue, &Entry)> =
            entries.iter().flat_map(|entry| entry.issues.iter().map(move |issue| (issue, entry))).collect();
        if entries.len() > 1 {
            merged.sort_by_key(|(issue, _)| issues::newest_first(issue));
        }
        let info = |(issue, entry): (&Issue, &Entry)| IssueInfo {
            branch: self.issue_branch(issue, entry.target.project),
            project: entry.repository_project(),
            ..IssueInfo::from(issue)
        };
        Lists { project, issues: merged.into_iter().map(info).collect(), sources }
    }

    fn listed_info(&self, entry: &Entry, searched: bool) -> ListedInfo {
        ListedInfo {
            source: entry.target.source.id().into(),
            count: entry.issues.len(),
            cached: entry.cached,
            account: self.issues.account(entry.target.source).map(Account::describe),
            error: entry.error.clone(),
            project: entry.repository_project(),
            next: entry.next.clone(),
            search: entry.searched(searched),
        }
    }

    pub(super) fn lists_replied(
        &mut self,
        ticket: &Ticket,
        listing: &Listing,
        lists: Vec<(Target, Result<Listed>)>,
        unavailable: Vec<(Source, String)>,
    ) {
        let mut entries: Vec<Entry> =
            lists.into_iter().map(|(target, result)| self.replied_entry(ticket, listing, target, result)).collect();
        entries.extend(unavailable_entries(unavailable, ticket.project));
        if let Some(pending) = self.clients.requests.take(ticket.key) {
            let answer = self.lists_answer(ticket.project, &entries, !listing.page.search.is_empty());
            self.refuse_or_answer(pending.client, Ok(json(&answer)));
        }
    }

    fn replied_entry(&mut self, ticket: &Ticket, listing: &Listing, target: Target, result: Result<Listed>) -> Entry {
        let source = target.source;
        if self.epoch_moved(&ticket.epochs, source) {
            return Entry::failed(target, stale(source, "it was listed"));
        }
        let result = self.rejected_from(source, result);
        if listing.page.plain() {
            self.note_list(source, target.project, &result);
        }
        self.listed_entry(target, listing, result)
    }

    fn listed_entry(&mut self, target: Target, listing: &Listing, result: Result<Listed>) -> Entry {
        match result {
            Ok(listed) => {
                if listing.page.plain() {
                    let key = self.cache_key(target.source, target.project, &listing.query);
                    self.issues.cache.put(key, listed.issues.clone());
                }
                if let Some(account) = &listed.account {
                    self.learn_account(target.source, account);
                }
                let Listed { issues, next, local, .. } = listed;
                Entry { target, issues, cached: false, error: None, next, local }
            }
            Err(error) if listing.page.after.is_some() => Entry::failed(target, error.to_string()),
            Err(error) => self.cached_entry(target, listing, Some(error.to_string())),
        }
    }
}
