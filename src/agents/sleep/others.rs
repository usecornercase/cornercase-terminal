use std::time::Duration;

use crate::process;

const LATE: Duration = Duration::from_secs(30);

const HELPERS: [&str; 1] = ["gitstatusd"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Others {
    Beside,
    Late,
    Unread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Watch {
    pub(crate) pane: u64,
    pub(crate) shell: Option<i32>,
    pub(crate) agent: Option<i32>,
    pub(crate) late: bool,
}

pub(crate) struct Probe<'a> {
    pub(crate) started: &'a dyn Fn(i32) -> Option<u64>,
    pub(crate) name: &'a dyn Fn(i32) -> Option<String>,
}

pub(crate) fn read(watch: &Watch) -> Option<Others> {
    let Some(shell) = watch.shell else { return Some(Others::Unread) };
    let probe = Probe { started: &process::start_stamp, name: &process::name };
    judge(&process::tree(shell), watch, &probe)
}

pub(crate) fn judge(tree: &[(i32, i32)], watch: &Watch, probe: &Probe<'_>) -> Option<Others> {
    if tree.is_empty() || tree.len() >= process::MAX_DESCENDANTS {
        return Some(Others::Unread);
    }
    let tree = without_helpers(tree, watch.agent, probe);
    let Some(agent) = watch.agent.filter(|&agent| Some(agent) != watch.shell) else {
        return (!tree.is_empty()).then_some(Others::Beside);
    };
    if !tree.iter().any(|&(pid, _)| pid == agent) {
        return Some(Others::Unread);
    }
    let above = above(&tree, agent);
    let below = below(&tree, agent);
    let other = |&(pid, _): &(i32, i32)| pid != agent && !above.contains(&pid) && !below.contains(&pid);
    if tree.iter().any(other) {
        return Some(Others::Beside);
    }
    if !watch.late || below.is_empty() {
        return None;
    }
    late(&below, agent, probe.started)
}

fn late(below: &[i32], agent: i32, started: &dyn Fn(i32) -> Option<u64>) -> Option<Others> {
    let Some(born) = started(agent) else { return Some(Others::Unread) };
    let stamps: Vec<Option<u64>> = below.iter().map(|&pid| started(pid)).collect();
    if stamps.contains(&None) {
        return Some(Others::Unread);
    }
    stamps.into_iter().flatten().any(|at| apart(born, at) > LATE).then_some(Others::Late)
}

fn without_helpers(tree: &[(i32, i32)], agent: Option<i32>, probe: &Probe<'_>) -> Vec<(i32, i32)> {
    let roots = tree.iter().map(|&(pid, _)| pid).filter(|&pid| Some(pid) != agent && shells_own(tree, pid, probe));
    let gone: Vec<i32> = roots.flat_map(|root| std::iter::once(root).chain(below(tree, root))).collect();
    tree.iter().copied().filter(|(pid, _)| !gone.contains(pid)).collect()
}

fn shells_own(tree: &[(i32, i32)], pid: i32, probe: &Probe<'_>) -> bool {
    let Some(name) = (probe.name)(pid) else { return false };
    if HELPERS.iter().any(|helper| name.starts_with(helper)) {
        return true;
    }
    let children: Vec<i32> = tree.iter().filter(|&&(_, up)| up == pid).map(|&(child, _)| child).collect();
    process::is_shell(&name) && !children.is_empty() && children.iter().all(|&child| shells_own(tree, child, probe))
}

fn above(tree: &[(i32, i32)], agent: i32) -> Vec<i32> {
    let mut found = Vec::new();
    let mut at = agent;
    while let Some(&(_, parent)) = tree.iter().find(|&&(pid, _)| pid == at) {
        if found.contains(&parent) {
            break;
        }
        found.push(parent);
        at = parent;
    }
    found
}

fn below(tree: &[(i32, i32)], agent: i32) -> Vec<i32> {
    let mut found = vec![agent];
    let mut at = 0;
    while at < found.len() {
        let parent = found[at];
        found.extend(tree.iter().filter(|&&(_, up)| up == parent).map(|&(pid, _)| pid));
        at += 1;
    }
    found.remove(0);
    found
}

fn apart(earlier: u64, later: u64) -> Duration {
    let ticks = later.saturating_sub(earlier);
    Duration::from_micros(ticks.saturating_mul(1_000_000) / imp::per_second().max(1))
}

#[cfg(target_os = "linux")]
mod imp {
    pub(super) fn per_second() -> u64 {
        rustix::param::clock_ticks_per_second()
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    pub(super) fn per_second() -> u64 {
        1_000_000
    }
}

#[cfg(test)]
mod tests;
