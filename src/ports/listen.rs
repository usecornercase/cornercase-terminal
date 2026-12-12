#[cfg(any(windows, test))]
use std::collections::HashSet;
use std::net::IpAddr;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
use std::net::{Ipv4Addr, Ipv6Addr};

#[cfg(any(windows, test))]
use crate::process;

pub(crate) use imp::read;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Listener {
    pub(crate) pid: i32,
    pub(crate) port: u16,
    pub(crate) address: IpAddr,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Read {
    pub(crate) listeners: Vec<Listener>,
    pub(crate) unread: Vec<i32>,
}

pub(crate) fn listeners(pids: &[i32]) -> Vec<Listener> {
    read(pids).map(|read| read.listeners).unwrap_or_default()
}

#[cfg(any(target_os = "linux", test))]
const LISTEN: &str = "0A";

#[cfg(any(target_os = "linux", test))]
fn listening_sockets(table: &str) -> Vec<(u64, IpAddr, u16)> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.get(3) != Some(&LISTEN) {
                return None;
            }
            let (address, port) = fields.get(1)?.split_once(':')?;
            let inode = fields.get(9)?.parse().ok()?;
            Some((inode, hex_address(address)?, u16::from_str_radix(port, 16).ok()?))
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn hex_address(hex: &str) -> Option<IpAddr> {
    let words = (0..hex.len() / 8)
        .map(|i| hex.get(i * 8..i * 8 + 8).and_then(|word| u32::from_str_radix(word, 16).ok()))
        .collect::<Option<Vec<u32>>>()?;
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_ne_bytes()).collect();
    match bytes.len() {
        4 => <[u8; 4]>::try_from(bytes).ok().map(|b| IpAddr::V4(Ipv4Addr::from(b))),
        16 => <[u8; 16]>::try_from(bytes).ok().map(|b| IpAddr::V6(Ipv6Addr::from(b)).to_canonical()),
        _ => None,
    }
}

#[cfg(any(target_os = "macos", test))]
mod socket_fdinfo {
    pub(super) const SIZE: usize = 792;
    pub(super) const KIND: usize = 256;
    pub(super) const PORT: usize = 268;
    pub(super) const FAMILIES: usize = 288;
    pub(super) const ADDRESS: usize = 312;
    pub(super) const STATE: usize = 344;
    pub(super) const TCP: i32 = 2;
    pub(super) const LISTENING: i32 = 1;
    pub(super) const IPV6: u8 = 2;
}

#[cfg(any(target_os = "macos", test))]
fn tcp_listener(info: &[u8]) -> Option<(IpAddr, u16)> {
    use socket_fdinfo::{ADDRESS, FAMILIES, IPV6, KIND, LISTENING, PORT, SIZE, STATE, TCP};
    let int = |at: usize| info.get(at..at + 4)?.try_into().ok().map(i32::from_ne_bytes);
    if info.len() != SIZE || int(KIND)? != TCP || int(STATE)? != LISTENING {
        return None;
    }
    let port = u16::from_be_bytes(info.get(PORT..PORT + 2)?.try_into().ok()?);
    let address: [u8; 16] = info.get(ADDRESS..ADDRESS + 16)?.try_into().ok()?;
    let address = if info.get(FAMILIES)? & IPV6 == 0 {
        IpAddr::V4(Ipv4Addr::new(address[12], address[13], address[14], address[15]))
    } else {
        IpAddr::V6(Ipv6Addr::from(address)).to_canonical()
    };
    Some((address, port))
}

#[cfg(any(windows, test))]
mod owner_module_table {
    pub(super) const ROWS: usize = 8;
    pub(super) const LISTEN: u32 = 2;

    pub(super) struct Row {
        pub(super) size: usize,
        pub(super) state: usize,
        pub(super) address: usize,
        pub(super) port: usize,
        pub(super) pid: usize,
        pub(super) created: usize,
        pub(super) ipv6: bool,
    }

    pub(super) const IPV4: Row = Row { size: 160, state: 0, address: 4, port: 8, pid: 20, created: 24, ipv6: false };
    pub(super) const IPV6: Row = Row { size: 192, state: 48, address: 0, port: 20, pid: 52, created: 56, ipv6: true };
}

#[cfg(any(windows, test))]
type Stamped = (Listener, Option<u64>);

#[cfg(any(windows, test))]
fn bytes_at<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}

#[cfg(any(windows, test))]
fn owned_listeners(table: &[u8], row: &owner_module_table::Row) -> Vec<Stamped> {
    let count = bytes_at(table, 0).map_or(0, u32::from_ne_bytes);
    let rows = table.get(owner_module_table::ROWS..).unwrap_or_default();
    rows.chunks_exact(row.size)
        .take(usize::try_from(count).unwrap_or(usize::MAX))
        .filter_map(|bytes| owned_listener(bytes, row))
        .collect()
}

#[cfg(any(windows, test))]
fn owned_listener(bytes: &[u8], row: &owner_module_table::Row) -> Option<Stamped> {
    if u32::from_ne_bytes(bytes_at(bytes, row.state)?) != owner_module_table::LISTEN {
        return None;
    }
    let address = if row.ipv6 {
        IpAddr::from(bytes_at::<16>(bytes, row.address)?).to_canonical()
    } else {
        IpAddr::from(bytes_at::<4>(bytes, row.address)?)
    };
    let port = u16::from_be_bytes(bytes_at(bytes, row.port)?);
    let pid = u32::from_ne_bytes(bytes_at(bytes, row.pid)?).cast_signed();
    let created = u64::try_from(i64::from_ne_bytes(bytes_at(bytes, row.created)?)).ok();
    Some((Listener { pid, port, address }, created.and_then(process::filetime_micros)))
}

#[cfg(any(windows, test))]
fn still_owned(stamped: Vec<Stamped>, pids: &[i32], started: impl Fn(i32) -> Option<u64>) -> Vec<Listener> {
    let pids: HashSet<i32> = pids.iter().copied().collect();
    stamped
        .into_iter()
        .filter(|(listener, created)| {
            pids.contains(&listener.pid) && process::born_before(started(listener.pid), *created)
        })
        .map(|(listener, _)| listener)
        .collect()
}

#[cfg(target_os = "linux")]
mod imp {
    use std::collections::HashMap;
    use std::io::ErrorKind;
    use std::net::IpAddr;
    use std::path::Path;

    use super::{Listener, Read, listening_sockets};

    type Sockets = HashMap<u64, (IpAddr, u16)>;

    pub(crate) fn read(pids: &[i32]) -> Result<Read, String> {
        read_in(Path::new("/proc"), pids)
    }

    pub(super) fn read_in(proc: &Path, pids: &[i32]) -> Result<Read, String> {
        let mut sockets = Sockets::new();
        for (table, needed) in [("net/tcp", true), ("net/tcp6", false)] {
            match std::fs::read_to_string(proc.join(table)) {
                Ok(text) => sockets.extend(listening_sockets(&text).into_iter().map(|(inode, a, p)| (inode, (a, p)))),
                Err(error) if !needed && error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(format!("cannot read {}: {error}", proc.join(table).display())),
            }
        }
        let mut read = Read::default();
        if sockets.is_empty() {
            return Ok(read);
        }
        for &pid in pids {
            match of(proc, pid, &sockets) {
                Ok(found) => read.listeners.extend(found),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(_) => read.unread.push(pid),
            }
        }
        Ok(read)
    }

    fn of(proc: &Path, pid: i32, sockets: &Sockets) -> std::io::Result<Vec<Listener>> {
        let found = std::fs::read_dir(proc.join(pid.to_string()).join("fd"))?
            .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
            .filter_map(|link| link.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok())
            .filter_map(|inode: u64| sockets.get(&inode))
            .map(|&(address, port)| Listener { pid, port, address })
            .collect();
        Ok(found)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_int;
    use std::ptr::null_mut;

    use super::{Listener, Read, socket_fdinfo, tcp_listener};

    const PROC_PIDFDSOCKETINFO: c_int = 3;

    enum Failed {
        Gone,
        Unread,
    }

    #[expect(clippy::unnecessary_wraps, reason = "every system reads the same way; macOS has no table to miss")]
    pub(crate) fn read(pids: &[i32]) -> Result<Read, String> {
        let mut read = Read::default();
        for &pid in pids {
            match of(pid) {
                Ok(found) => read.listeners.extend(found),
                Err(Failed::Gone) => {}
                Err(Failed::Unread) => read.unread.push(pid),
            }
        }
        Ok(read)
    }

    fn of(pid: i32) -> Result<Vec<Listener>, Failed> {
        let mut found = Vec::new();
        let sockets = u32::try_from(libc::PROX_FDTYPE_SOCKET).map_err(|_| Failed::Unread)?;
        for fd in descriptors(pid)?.iter().filter(|fd| fd.proc_fdtype == sockets) {
            if let Some((address, port)) = socket(pid, fd.proc_fd)? {
                found.push(Listener { pid, port, address });
            }
        }
        Ok(found)
    }

    fn failed(gone: c_int) -> Failed {
        let error = std::io::Error::last_os_error().raw_os_error();
        if error == Some(libc::ESRCH) || error == Some(gone) { Failed::Gone } else { Failed::Unread }
    }

    fn descriptors(pid: i32) -> Result<Vec<libc::proc_fdinfo>, Failed> {
        let size = size_of::<libc::proc_fdinfo>();
        let needed = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, null_mut(), 0) };
        let count = usize::try_from(needed).ok().filter(|n| *n > 0).ok_or_else(|| failed(libc::ESRCH))? / size + 16;
        let mut fds: Vec<libc::proc_fdinfo> = vec![unsafe { std::mem::zeroed() }; count];
        let bytes = c_int::try_from(count * size).map_err(|_| Failed::Unread)?;
        let read = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), bytes) };
        let read = usize::try_from(read).ok().filter(|n| *n > 0).ok_or_else(|| failed(libc::ESRCH))?;
        fds.truncate(read / size);
        Ok(fds)
    }

    fn socket(pid: i32, fd: i32) -> Result<Option<(std::net::IpAddr, u16)>, Failed> {
        let mut info = [0_u8; socket_fdinfo::SIZE];
        let size = c_int::try_from(info.len()).map_err(|_| Failed::Unread)?;
        let read = unsafe { libc::proc_pidfdinfo(pid, fd, PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), size) };
        match read {
            ..=0 => match failed(libc::EBADF) {
                Failed::Gone => Ok(None),
                Failed::Unread => Err(Failed::Unread),
            },
            read if read == size => Ok(tcp_listener(&info)),
            _ => Ok(None),
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::mem::offset_of;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP_STATE_LISTEN, MIB_TCP6ROW_OWNER_MODULE, MIB_TCP6TABLE_OWNER_MODULE,
        MIB_TCPROW_OWNER_MODULE, MIB_TCPTABLE_OWNER_MODULE, TCP_TABLE_OWNER_MODULE_LISTENER,
    };
    use windows_sys::Win32::Networking::WinSock::{ADDRESS_FAMILY, AF_INET, AF_INET6};

    use super::owner_module_table::{IPV4, IPV6, LISTEN, ROWS};
    use super::{Read, Stamped, owned_listeners, still_owned};
    use crate::process;

    const ATTEMPTS: usize = 4;

    const _: () = assert!(
        offset_of!(MIB_TCPTABLE_OWNER_MODULE, table) == ROWS
            && offset_of!(MIB_TCP6TABLE_OWNER_MODULE, table) == ROWS
            && MIB_TCP_STATE_LISTEN.cast_unsigned() == LISTEN
    );

    const _: () = assert!(
        size_of::<MIB_TCPROW_OWNER_MODULE>() == IPV4.size
            && offset_of!(MIB_TCPROW_OWNER_MODULE, dwState) == IPV4.state
            && offset_of!(MIB_TCPROW_OWNER_MODULE, dwLocalAddr) == IPV4.address
            && offset_of!(MIB_TCPROW_OWNER_MODULE, dwLocalPort) == IPV4.port
            && offset_of!(MIB_TCPROW_OWNER_MODULE, dwOwningPid) == IPV4.pid
            && offset_of!(MIB_TCPROW_OWNER_MODULE, liCreateTimestamp) == IPV4.created
    );

    const _: () = assert!(
        size_of::<MIB_TCP6ROW_OWNER_MODULE>() == IPV6.size
            && offset_of!(MIB_TCP6ROW_OWNER_MODULE, dwState) == IPV6.state
            && offset_of!(MIB_TCP6ROW_OWNER_MODULE, ucLocalAddr) == IPV6.address
            && offset_of!(MIB_TCP6ROW_OWNER_MODULE, dwLocalPort) == IPV6.port
            && offset_of!(MIB_TCP6ROW_OWNER_MODULE, dwOwningPid) == IPV6.pid
            && offset_of!(MIB_TCP6ROW_OWNER_MODULE, liCreateTimestamp) == IPV6.created
    );

    pub(crate) fn read(pids: &[i32]) -> Result<Read, String> {
        let listeners = still_owned(stamped()?, pids, process::start_stamp);
        Ok(Read { listeners, unread: Vec::new() })
    }

    pub(super) fn stamped() -> Result<Vec<Stamped>, String> {
        let mut found = Vec::new();
        for (family, row) in [(AF_INET, &IPV4), (AF_INET6, &IPV6)] {
            let table = table(family).ok_or_else(|| format!("cannot read the TCP table of address family {family}"))?;
            found.extend(owned_listeners(&table, row));
        }
        Ok(found)
    }

    fn table(family: ADDRESS_FAMILY) -> Option<Vec<u8>> {
        let mut size = 0;
        for _ in 0..ATTEMPTS {
            let mut words = vec![0_u64; usize::try_from(size).ok()?.div_ceil(8)];
            let status = listening_table(&mut words, &mut size, family);
            if status != ERROR_INSUFFICIENT_BUFFER {
                return (status == NO_ERROR).then(|| words.iter().flat_map(|word| word.to_ne_bytes()).collect());
            }
        }
        None
    }

    fn listening_table(into: &mut [u64], size: &mut u32, family: ADDRESS_FAMILY) -> u32 {
        let table = if into.is_empty() { null_mut() } else { into.as_mut_ptr().cast() };
        unsafe { GetExtendedTcpTable(table, size, 0, u32::from(family), TCP_TABLE_OWNER_MODULE_LISTENER, 0) }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use super::Read;

    pub(crate) fn read(_pids: &[i32]) -> Result<Read, String> {
        Err("cornercase cannot read the ports of this system".into())
    }
}

#[cfg(test)]
mod tests;
