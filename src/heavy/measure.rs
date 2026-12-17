use crate::process;

pub(crate) type Measure = fn(&[(u64, i32)]) -> Vec<(u64, Option<u64>)>;

pub(crate) fn measure(roots: &[(u64, i32)]) -> Vec<(u64, Option<u64>)> {
    let listing = process::listing();
    let measured = roots.iter().map(|&(turn, pid)| (turn, listing.as_ref().ok().and_then(|_| tree_footprint(pid))));
    measured.collect()
}

fn tree_footprint(pid: i32) -> Option<u64> {
    let root = process::footprint(pid)?;
    let rest = process::descendants(pid).into_iter().filter_map(process::footprint);
    Some(rest.fold(root, u64::saturating_add))
}

#[cfg(test)]
mod tests;
