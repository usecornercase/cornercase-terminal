use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{check, path, valid};
use crate::agents::Known;
use crate::error::Error;

const ASIDE: &str = "~removing-";

pub(crate) fn remove(root: &Path, kind: Known, name: &str) -> Result<(), Error> {
    remove_with(root, kind, name, |dir| fs::remove_dir_all(dir))
}

fn remove_with(
    root: &Path,
    kind: Known,
    name: &str,
    delete: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), Error> {
    check(kind, name, valid)?;
    let dir = path(root, kind, name);
    if !fs::symlink_metadata(&dir).is_ok_and(|meta| meta.is_dir()) {
        return Err(Error::Account(format!("there is no {} account `{name}`", kind.name())));
    }
    let aside = set_aside(root, kind, name, &dir)?;
    let Err(e) = delete(&aside) else { return Ok(()) };
    Err(Error::Account(match fs::rename(&aside, &dir) {
        Ok(()) => format!(
            "could not delete `{}`: {e}; it was put back, but the files deleted before the error are gone",
            dir.display()
        ),
        Err(back) => {
            format!("could not delete `{}`: {e}, nor put it back at `{}`: {back}", aside.display(), dir.display())
        }
    }))
}

fn set_aside(root: &Path, kind: Known, name: &str, dir: &Path) -> Result<PathBuf, Error> {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
    let aside = path(root, kind, &format!("{name}{ASIDE}{millis}"));
    fs::rename(dir, &aside).map_err(|e| {
        Error::Account(format!("could not set `{}` aside to delete it: {e}; nothing was deleted", dir.display()))
    })?;
    Ok(aside)
}

#[cfg(test)]
mod tests;
