#[cfg(test)]
pub(crate) use imp::too_many;
pub(crate) use imp::{exhausted, raise};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Raised {
    pub(crate) was: Option<u64>,
    pub(crate) now: Option<u64>,
}

#[cfg(any(unix, test))]
fn raised(soft: Option<u64>, hard: Option<u64>, cap: Option<u64>) -> Option<u64> {
    let ceiling = match (hard, cap) {
        (Some(hard), Some(cap)) => Some(hard.min(cap)),
        (hard, cap) => hard.or(cap),
    };
    match (soft, ceiling) {
        (Some(soft), Some(ceiling)) => Some(soft.max(ceiling)),
        _ => None,
    }
}

#[cfg(unix)]
mod imp {
    use std::io;

    use rustix::io::Errno;
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    use super::{Raised, raised};

    pub(crate) fn raise() -> io::Result<Option<Raised>> {
        let limit = getrlimit(Resource::Nofile);
        let soft = raised(limit.current, limit.maximum, cap());
        if soft != limit.current {
            setrlimit(Resource::Nofile, Rlimit { current: soft, maximum: limit.maximum })?;
        }
        Ok(Some(Raised { was: limit.current, now: getrlimit(Resource::Nofile).current }))
    }

    pub(crate) fn exhausted(error: &io::Error) -> bool {
        let code = error.raw_os_error();
        code == Some(Errno::MFILE.raw_os_error()) || code == Some(Errno::NFILE.raw_os_error())
    }

    #[cfg(test)]
    pub(crate) fn too_many() -> io::Error {
        io::Error::from_raw_os_error(Errno::MFILE.raw_os_error())
    }

    #[cfg(target_os = "macos")]
    fn cap() -> Option<u64> {
        const OPEN_MAX: u64 = 10_240;
        per_process().map(|most| most.min(OPEN_MAX)).or(Some(OPEN_MAX))
    }

    #[cfg(not(target_os = "macos"))]
    fn cap() -> Option<u64> {
        None
    }

    #[cfg(target_os = "macos")]
    fn per_process() -> Option<u64> {
        use std::ffi::c_void;
        use std::ptr;

        let mut most: libc::c_int = 0;
        let mut size = size_of::<libc::c_int>();
        let read = unsafe {
            libc::sysctlbyname(
                c"kern.maxfilesperproc".as_ptr(),
                (&raw mut most).cast::<c_void>(),
                &raw mut size,
                ptr::null_mut(),
                0,
            )
        };
        if read == 0 { u64::try_from(most).ok().filter(|most| *most > 0) } else { None }
    }
}

#[cfg(windows)]
mod imp {
    use std::io;

    use windows_sys::Win32::Foundation::ERROR_TOO_MANY_OPEN_FILES;
    use windows_sys::Win32::Networking::WinSock::WSAEMFILE;

    use super::Raised;

    #[expect(clippy::unnecessary_wraps, reason = "the same signature as the Unix imp, which can fail")]
    pub(crate) fn raise() -> io::Result<Option<Raised>> {
        Ok(None)
    }

    pub(crate) fn exhausted(error: &io::Error) -> bool {
        let code = error.raw_os_error();
        code == Some(WSAEMFILE) || code == i32::try_from(ERROR_TOO_MANY_OPEN_FILES).ok()
    }

    #[cfg(test)]
    pub(crate) fn too_many() -> io::Error {
        io::Error::from_raw_os_error(WSAEMFILE)
    }
}

pub(crate) fn describe(limit: Option<u64>) -> String {
    limit.map_or_else(|| "unlimited".to_string(), |limit| limit.to_string())
}

#[cfg(test)]
mod tests;
