use std::path::{Path, PathBuf};

use super::Flow;
use crate::error::{Error, Result};
use crate::os::open_files;
use crate::persist;

pub(crate) const EXTENSION: &str = "toml";
const MAX_COPIES: u32 = 1000;
const MAX_SLUG: usize =
    persist::MAX_NAME - ("-".len() + MAX_COPIES.ilog10() as usize + 1) - (".".len() + EXTENSION.len());

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    BuiltIn,
    User(PathBuf),
    Project(PathBuf),
}

impl Origin {
    pub(crate) fn editable(&self) -> bool {
        !matches!(self, Self::BuiltIn)
    }

    pub(crate) fn path(&self) -> Option<&Path> {
        match self {
            Self::BuiltIn => None,
            Self::User(path) | Self::Project(path) => Some(path),
        }
    }

    #[cfg(test)]
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::BuiltIn => "built in",
            Self::User(_) => "yours",
            Self::Project(_) => "this project",
        }
    }

    pub(crate) fn whose(&self) -> &'static str {
        match self {
            Self::BuiltIn => "the built-in one",
            Self::User(_) => "yours",
            Self::Project(_) => "this project's",
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::User(_) => 0,
            Self::BuiltIn => 1,
            Self::Project(_) => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    pub(crate) flow: Flow,
    pub(crate) origin: Origin,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Listing {
    pub(crate) flows: Vec<Saved>,
    pub(crate) hidden: Vec<Flow>,
    pub(crate) broken: Vec<(PathBuf, String)>,
    pub(crate) unlisted: Vec<(PathBuf, String)>,
    pub(crate) builtins: Vec<String>,
    pub(crate) default: Option<String>,
    pub(crate) yours: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Chosen<'a> {
    pub(crate) hidden: &'a [String],
    pub(crate) order: &'a [String],
    pub(crate) default: &'a str,
}

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl Listing {
    pub(crate) fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Saved> {
        self.flows.iter().filter(move |saved| same_name(&saved.flow.name, name))
    }

    pub(crate) fn conflict(&self, saved: &Saved) -> Option<String> {
        conflict(&self.flows, &self.builtins, saved)
    }

    pub(crate) fn deleted(&self, name: &str) -> Option<&Flow> {
        self.hidden.iter().find(|flow| same_name(&flow.name, name))
    }

    pub(crate) fn default_flow(&self) -> Option<&Saved> {
        default_of(&self.flows, self.default.as_deref())
    }

    pub(crate) fn is_default(&self, saved: &Saved) -> bool {
        is_default(&self.flows, self.default.as_deref(), saved)
    }

    pub(crate) fn unread(&self, name: &str) -> Option<String> {
        if self.named(name).any(|saved| matches!(saved.origin, Origin::User(_))) {
            return None;
        }
        let yours = self.unlisted.iter().find(|(dir, _)| self.yours.as_deref() == Some(dir.as_path()));
        let found = self.named(name).next().is_some() || self.deleted(name).is_some();
        let (dir, reason) = if found { yours } else { yours.or_else(|| self.unlisted.first()) }?;
        Some(format!("cannot look for the flow `{}`: {} cannot be read ({reason})", name.trim(), dir.display()))
    }
}

pub(crate) fn default_of<'a>(flows: &'a [Saved], default: Option<&str>) -> Option<&'a Saved> {
    let name = default?;
    flows.iter().find(|saved| same_name(&saved.flow.name, name))
}

pub(crate) fn is_default(flows: &[Saved], default: Option<&str>, saved: &Saved) -> bool {
    default_of(flows, default)
        .is_some_and(|first| first.origin == saved.origin && same_name(&first.flow.name, &saved.flow.name))
}

pub(crate) fn tags(flows: &[Saved], builtins: &[String], default: Option<&str>, saved: &Saved) -> Vec<&'static str> {
    let mut tags = Vec::new();
    if is_default(flows, default, saved) {
        tags.push("default");
    }
    tags.extend(tag(builtins, saved));
    tags
}

pub(crate) fn tag_text(tags: &[&str]) -> Option<String> {
    (!tags.is_empty()).then(|| tags.join(" · "))
}

fn place(order: &[String], name: &str) -> usize {
    order.iter().position(|ordered| same_name(ordered, name)).unwrap_or(order.len())
}

pub(crate) fn dedup_names(names: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for name in names {
        if !kept.iter().any(|other| same_name(other, &name)) {
            kept.push(name);
        }
    }
    kept
}

pub(crate) fn reorder(
    stored: &[String],
    wanted: &[String],
    listed: &[String],
    known: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut front: Vec<String> = Vec::new();
    let mut after: Vec<Vec<String>> = vec![Vec::new(); wanted.len()];
    let mut anchor: Option<usize> = None;
    for name in stored {
        if let Some(i) = wanted.iter().position(|w| same_name(w, name)) {
            anchor = Some(i);
        } else if !listed.iter().any(|l| same_name(l, name)) && known(name) {
            match anchor {
                Some(i) => after[i].push(name.clone()),
                None => front.push(name.clone()),
            }
        }
    }
    let mut next = front;
    for (name, kept) in wanted.iter().zip(after) {
        next.push(name.trim().to_string());
        next.extend(kept);
    }
    dedup_names(next)
}

pub(crate) fn rename(order: &mut Vec<String>, old: &str, new: &str) {
    for name in order.iter_mut().filter(|name| same_name(name, old)) {
        new.trim().clone_into(name);
    }
    *order = dedup_names(std::mem::take(order));
}

pub(crate) fn conflict(flows: &[Saved], builtins: &[String], saved: &Saved) -> Option<String> {
    let name = saved.flow.name.trim();
    match flows.iter().find(|other| same_name(&other.flow.name, &saved.flow.name)) {
        Some(first) if first.origin != saved.origin => {
            Some(format!("{} is also named `{name}` and runs instead", first.origin.whose()))
        }
        _ => (matches!(saved.origin, Origin::Project(_)) && builtins.iter().any(|built| same_name(built, name)))
            .then(|| format!("the deleted built-in `{name}` keeps its name: give this one another")),
    }
}

pub(crate) fn hide(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|hidden| same_name(hidden, name)) {
        names.push(name.trim().to_string());
    }
}

pub(crate) fn unhide(names: &mut Vec<String>, name: &str) -> bool {
    let before = names.len();
    names.retain(|hidden| !same_name(hidden, name));
    names.len() != before
}

pub(crate) fn edits_builtin(builtins: &[String], saved: &Saved) -> bool {
    matches!(saved.origin, Origin::User(_)) && builtins.iter().any(|name| same_name(name, &saved.flow.name))
}

pub(crate) fn tag(builtins: &[String], saved: &Saved) -> Option<&'static str> {
    match saved.origin {
        Origin::Project(_) => Some("this project"),
        Origin::User(_) if edits_builtin(builtins, saved) => Some("edited"),
        Origin::User(_) | Origin::BuiltIn => None,
    }
}

pub(crate) fn project_dir(project: &Path) -> PathBuf {
    project.join(".cornercase").join("flows")
}

pub(crate) fn list(builtins: Vec<Flow>, chosen: Chosen, user: &Path, project: Option<&Path>) -> Listing {
    let mut listing = Listing {
        builtins: builtins.iter().map(|flow| flow.name.clone()).collect(),
        flows: builtins.into_iter().map(|flow| Saved { flow, origin: Origin::BuiltIn }).collect(),
        yours: Some(user.to_path_buf()),
        ..Listing::default()
    };
    read_dir(user, Origin::User, &mut listing);
    if let Some(project) = project {
        read_dir(project, Origin::Project, &mut listing);
    }
    drop_shadowed(&mut listing);
    hide_flows(&mut listing, chosen.hidden);
    let order = chosen.order;
    listing.flows.sort_by_key(|saved| {
        (place(order, &saved.flow.name), saved.flow.name.trim().to_lowercase(), saved.origin.rank())
    });
    listing.default = default_of(&listing.flows, Some(chosen.default.trim()).filter(|name| !name.is_empty()))
        .map(|saved| saved.flow.name.clone());
    listing
}

fn drop_shadowed(listing: &mut Listing) {
    let yours: Vec<String> = listing
        .flows
        .iter()
        .filter(|saved| matches!(saved.origin, Origin::User(_)))
        .map(|saved| saved.flow.name.clone())
        .collect();
    listing
        .flows
        .retain(|saved| saved.origin != Origin::BuiltIn || !yours.iter().any(|n| same_name(n, &saved.flow.name)));
}

fn hide_flows(listing: &mut Listing, hidden: &[String]) {
    let (gone, kept): (Vec<Saved>, Vec<Saved>) = std::mem::take(&mut listing.flows)
        .into_iter()
        .partition(|saved| saved.origin == Origin::BuiltIn && hidden.iter().any(|n| same_name(n, &saved.flow.name)));
    listing.flows = kept;
    listing.hidden = gone.into_iter().map(|saved| saved.flow).collect();
    listing.hidden.sort_by_key(|flow| flow.name.trim().to_lowercase());
}

fn read_dir(dir: &Path, origin: fn(PathBuf) -> Origin, listing: &mut Listing) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries.map(|entry| entry.map(|entry| entry.path())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => return listing.unlisted.push((dir.to_path_buf(), error.to_string())),
    };
    read_entries(dir, entries, origin, listing);
}

fn read_entries(
    dir: &Path,
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    origin: fn(PathBuf) -> Origin,
    listing: &mut Listing,
) {
    let added = listing.broken.len();
    for path in flow_files(dir, entries, listing) {
        let text = std::fs::read_to_string(&path);
        read_flow(dir, (path, text), origin, listing);
    }
    listing.broken[added..].sort_by(|(a, _), (b, _)| a.cmp(b));
}

fn read_flow(
    dir: &Path,
    (path, text): (PathBuf, std::io::Result<String>),
    origin: fn(PathBuf) -> Origin,
    listing: &mut Listing,
) {
    let read = text.map_err(|error| {
        if open_files::exhausted(&error) {
            unlist(dir, &error, listing);
        }
        error.to_string()
    });
    match read.and_then(|text| parse(&text)) {
        Ok(flow) => listing.flows.push(Saved { flow, origin: origin(path) }),
        Err(reason) => listing.broken.push((path.clone(), Error::FlowFile { path, reason }.to_string())),
    }
}

fn unlist(dir: &Path, error: &std::io::Error, listing: &mut Listing) {
    if !listing.unlisted.iter().any(|(unlisted, _)| unlisted == dir) {
        listing.unlisted.push((dir.to_path_buf(), error.to_string()));
    }
}

fn flow_files(
    dir: &Path,
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    listing: &mut Listing,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for entry in entries {
        match entry {
            Ok(path) if path.extension().is_some_and(|ext| ext == EXTENSION) => paths.extend(flow_file(path, listing)),
            Err(error) => unlist(dir, &error, listing),
            Ok(_) => {}
        }
    }
    paths.sort();
    paths
}

fn flow_file(path: PathBuf, listing: &mut Listing) -> Option<PathBuf> {
    match std::fs::metadata(&path) {
        Ok(metadata) => metadata.is_file().then_some(path),
        Err(error) => {
            let reason = Error::FlowFile { path: path.clone(), reason: error.to_string() }.to_string();
            listing.broken.push((path, reason));
            None
        }
    }
}

pub(crate) fn read(path: &Path) -> Result<Flow> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::FlowFile { path: path.to_path_buf(), reason: e.to_string() })?;
    parse(&text).map_err(|reason| Error::FlowFile { path: path.to_path_buf(), reason })
}

pub(crate) fn parse(text: &str) -> std::result::Result<Flow, String> {
    let mut flow: Flow = toml::from_str(text).map_err(|e| match e.span() {
        Some(span) => format!("line {}: {}", text[..span.start.min(text.len())].matches('\n').count() + 1, e.message()),
        None => e.message().to_string(),
    })?;
    super::ORCHESTRATOR.clone_into(&mut flow.orchestrator.name);
    if flow.version > super::VERSION {
        return Err("it was made by a newer cornercase".to_string());
    }
    if let Some(role) =
        flow.roles.iter().find(|role| role.own_worktree()).filter(|_| flow.version < flow.file_version())
    {
        return Err(format!(
            "it gives `{}` a worktree of its own, which needs `version = {}`: an older cornercase would run it in \
             the shared worktree",
            role.name.trim(),
            flow.file_version()
        ));
    }
    flow.version = super::VERSION;
    Ok(flow)
}

pub(crate) fn to_text(flow: &Flow) -> std::result::Result<String, String> {
    let versioned = Flow { version: flow.file_version(), ..flow.clone() };
    toml::to_string(&versioned).map_err(|e| e.to_string())
}

pub(crate) fn file_name(name: &str) -> String {
    let mut slug = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug[..slug.floor_char_boundary(MAX_SLUG)].trim_end_matches('-');
    if slug.is_empty() { "flow".to_string() } else { slug.to_string() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Folder {
    Yours,
    Project,
}

impl Folder {
    fn kind(self) -> persist::Kind {
        match self {
            Self::Yours => persist::Kind::Private,
            Self::Project => persist::Kind::Synced,
        }
    }
}

#[cfg(test)]
pub(crate) fn save(dir: &Path, flow: &Flow, previous: Option<&Path>) -> Result<PathBuf> {
    save_in(dir, flow, previous, Folder::Yours)
}

pub(crate) fn save_in(dir: &Path, flow: &Flow, previous: Option<&Path>, folder: Folder) -> Result<PathBuf> {
    let text = to_text(flow).map_err(|reason| Error::FlowFile { path: dir.to_path_buf(), reason })?;
    let stem = file_name(&flow.name);
    let path = (1..=MAX_COPIES)
        .map(|n| if n == 1 { stem.clone() } else { format!("{stem}-{n}") })
        .map(|stem| dir.join(format!("{stem}.{EXTENSION}")))
        .find(|path| Some(path.as_path()) == previous || !path.exists())
        .ok_or_else(|| Error::FlowFile { path: dir.to_path_buf(), reason: "too many flows share its name".into() })?;
    persist::write_bytes(&path, text.as_bytes(), folder.kind())?;
    if let Some(previous) = previous.filter(|previous| *previous != path) {
        std::fs::remove_file(previous)?;
    }
    Ok(path)
}

pub(crate) fn delete(path: &Path) -> Result<()> {
    std::fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests;
