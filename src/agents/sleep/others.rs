use std::time::Duration;

use crate::process;

const LATE: Duration = Duration::from_secs(30);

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

pub(crate) fn read(watch: &Watch) -> Option<Others> {
    let shell = watch.shell?;
    judge(&process::tree(shell), watch, &process::start_stamp)
}

pub(crate) fn judge(tree: &[(i32, i32)], watch: &Watch, started: &dyn Fn(i32) -> Option<u64>) -> Option<Others> {
    let Some(agent) = watch.agent.filter(|&agent| Some(agent) != watch.shell) else {
        return (!tree.is_empty()).then_some(Others::Beside);
    };
    let above = above(tree, agent);
    let below = below(tree, agent);
    let other = |&(pid, _): &(i32, i32)| pid != agent && !above.contains(&pid) && !below.contains(&pid);
    if tree.iter().any(other) {
        return Some(Others::Beside);
    }
    if !watch.late || below.is_empty() {
        return None;
    }
    let Some(born) = started(agent) else { return Some(Others::Unread) };
    let late = |&pid: &i32| started(pid).is_some_and(|at| apart(born, at) > LATE);
    below.iter().any(late).then_some(Others::Late)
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
