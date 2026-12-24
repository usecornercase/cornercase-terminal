use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event::Event;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::graphics::Support;
use crate::host::notify::Channel;
use crate::host::open::{Browse, Failed, Link, Open, Opener};
use crate::host::sound::Cue;
use crate::host::theme::HostTheme;
use crate::os::fs::{Lock, create_private_dir_all, locked, make_private, owner_and_mode, uid};
use crate::os::socket::UnixStream;
use crate::paths;
use crate::{host::pointer, process};

pub(crate) const VERSION: u32 = 15;
pub(crate) const ASK: &[u8] = b"\x1b[5n";
pub const NESTED_ENV: &str = "CORNERCASE";
pub const REMOTE_ENV: &str = "CORNERCASE_REMOTE";
pub(crate) const RESTARTED_ENV: &str = "CORNERCASE_RESTARTED";
pub(crate) const TIED_ENV: &str = "CORNERCASE_TIED";
pub(crate) const BROWSER: &str = "browser";
const MAX_MESSAGE: usize = 64 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum ClientMessage {
    KillServer,
    Hello(Box<Hello>),
    Event(Event),
    Restart,
    Request(String),
    Graphics(Support),
    Activated(String),
    OpenFailed(Failed),
    Machines(Machines),
    Tunnels(Holding),
    Shown,
    Deflate,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Hello {
    pub(crate) version: u32,
    pub(crate) build: String,
    pub(crate) cols: u16,
    pub(crate) rows: u16,
    pub(crate) theme: HostTheme,
    pub(crate) notify: Channel,
    pub(crate) terminal: Option<String>,
    pub(crate) pointer: Option<pointer::Terminal>,
    pub(crate) graphics: Support,
    pub(crate) probe: String,
    pub(crate) zone: String,
    pub(crate) openers: Vec<Opener>,
    pub(crate) machines: Option<Machines>,
    pub(crate) answers: bool,
    pub(crate) trip: Option<Duration>,
    pub(crate) margins: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Machines {
    pub(crate) here: Option<String>,
    pub(crate) known: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum MachineOrder {
    Switch(Option<String>),
}

impl MachineOrder {
    pub(crate) fn id(&self) -> &'static str {
        match self {
            Self::Switch(None) => "switch here",
            Self::Switch(Some(_)) => "switch",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Holding {
    pub(crate) browse: bool,
    pub(crate) orders: u64,
    pub(crate) tunnels: Vec<Tunnel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tunnel {
    pub(crate) port: u16,
    pub(crate) local: Option<u16>,
    pub(crate) state: TunnelState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TunnelState {
    Opening,
    Up,
    Down(String),
    Closed,
}

impl TunnelState {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Up => "up",
            Self::Down(_) => "down",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TunnelOrder {
    Open(u16),
    Close(u16),
    Forget(u16),
}

impl TunnelOrder {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Open(_) => "open",
            Self::Close(_) => "close",
            Self::Forget(_) => "forget",
        }
    }

    pub(crate) fn port(self) -> u16 {
        match self {
            Self::Open(port) | Self::Close(port) | Self::Forget(port) => port,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum ServerMessage {
    Rejected(String),
    Frame(Vec<u8>),
    Detached,
    Shutdown,
    Restart(PathBuf),
    Response(String),
    Sound(Cue),
    Open(Open),
    Browse(Browse),
    Machine(MachineOrder),
    Tunnel(TunnelOrder),
    Link(Link),
    Paced { bytes: Vec<u8>, asks: u16 },
}

impl ServerMessage {
    pub(crate) fn said(self) -> Result<(String, u16), Self> {
        match self {
            Self::Response(text) => Ok((text, 0)),
            Self::Paced { bytes, asks } => Ok((String::from_utf8(bytes).unwrap_or_default(), asks)),
            other => Err(other),
        }
    }

    pub(crate) fn window_only(&self) -> bool {
        match self {
            Self::Sound(_) | Self::Open(_) | Self::Browse(_) | Self::Machine(_) | Self::Tunnel(_) | Self::Link(_) => {
                true
            }
            Self::Rejected(_)
            | Self::Frame(_)
            | Self::Paced { .. }
            | Self::Detached
            | Self::Shutdown
            | Self::Restart(_)
            | Self::Response(_) => false,
        }
    }
}

pub(crate) fn send<T: Serialize>(w: &mut impl Write, msg: &T) -> io::Result<()> {
    send_all(w, std::slice::from_ref(msg))
}

pub(crate) fn send_all<T: Serialize>(w: &mut impl Write, msgs: &[T]) -> io::Result<()> {
    let mut frames = Vec::new();
    for msg in msgs {
        let body = postcard::to_stdvec(msg).map_err(io::Error::other)?;
        let len = u32::try_from(body.len()).map_err(io::Error::other)?;
        frames.extend_from_slice(&len.to_le_bytes());
        frames.extend_from_slice(&body);
    }
    w.write_all(&frames)?;
    w.flush()
}

pub(crate) fn shown(w: &mut impl Write, times: u16) -> io::Result<()> {
    (0..times).try_for_each(|_| send(w, &ClientMessage::Shown))
}

pub(crate) fn recv<T: DeserializeOwned>(r: &mut impl Read) -> io::Result<Option<T>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let len = usize::try_from(u32::from_le_bytes(len)).map_err(io::Error::other)?;
    if len > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("message of {len} bytes is too big")));
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    postcard::from_bytes(&body).map(Some).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub(crate) fn undecoded(error: &io::Error) -> bool {
    matches!(error.get_ref(), Some(inner) if inner.is::<postcard::Error>())
}

pub(crate) fn try_lock(socket: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new().create(true).write(true).truncate(false).open(paths::lock(socket))?;
    locked(file, Lock::Exclusive)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Folder {
    Own,
    Given,
}

impl Folder {
    pub(crate) fn current() -> Self {
        if paths::custom_socket().is_some() { Self::Given } else { Self::Own }
    }
}

pub(crate) const MAX_SOCKET_PATH: usize = if cfg!(target_os = "macos") { 103 } else { 107 };

fn socket_folder(socket: &Path) -> io::Result<PathBuf> {
    match socket.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        Some(dir) => Ok(dir.to_path_buf()),
        None => std::env::current_dir(),
    }
}

#[cfg(unix)]
pub(crate) fn holds_a_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

#[cfg(windows)]
pub(crate) fn holds_a_file(_path: &Path) -> bool {
    false
}

pub(crate) fn check_socket_dir(socket: &Path, folder: Folder) -> Result<(), Error> {
    let length = socket.as_os_str().len();
    if length > MAX_SOCKET_PATH {
        return Err(Error::SocketTooLong {
            path: socket.to_path_buf(),
            length,
            max: MAX_SOCKET_PATH,
            custom: folder == Folder::Given,
        });
    }
    let dir = socket_folder(socket)?;
    create_private_dir_all(&dir)?;
    let meta = std::fs::symlink_metadata(&dir)?;
    let kind = meta.file_type();
    let (owner, mode) = owner_and_mode(&dir, &meta);
    let reason = unsafe_dir_reason(kind.is_symlink(), kind.is_dir(), owner, mode, own_uid());
    let refuse = |reason| Error::UnsafeSocketDir { path: dir.clone(), reason, custom: folder == Folder::Given };
    let tighten = || make_private(&dir);
    match reason {
        Some("can be written by other users") if folder == Folder::Own => {
            tighten().map_err(|_| refuse("can be written by other users"))
        }
        Some(reason) => Err(refuse(reason)),
        None if folder == Folder::Own && mode & 0o077 != 0 => Ok(tighten()?),
        None => Ok(()),
    }
}

pub(crate) fn socket_dir_is_safe(socket: &Path) -> bool {
    let Ok(dir) = socket_folder(socket) else { return false };
    let Ok(meta) = std::fs::symlink_metadata(&dir) else { return false };
    let kind = meta.file_type();
    let (owner, mode) = owner_and_mode(&dir, &meta);
    unsafe_dir_reason(kind.is_symlink(), kind.is_dir(), owner, mode, own_uid()).is_none()
}

fn unsafe_dir_reason(is_symlink: bool, is_dir: bool, owner: u32, mode: u32, uid: u32) -> Option<&'static str> {
    if is_symlink {
        Some("is a symbolic link")
    } else if !is_dir {
        Some("is not a folder")
    } else if owner != uid {
        Some("belongs to another user")
    } else if mode & 0o022 != 0 {
        Some("can be written by other users")
    } else {
        None
    }
}

pub fn own_uid() -> u32 {
    uid()
}

pub(crate) fn check_peer(stream: &UnixStream, uid: u32) -> Result<(), Error> {
    let peer = process::peer_uid(stream)?;
    if peer == uid { Ok(()) } else { Err(Error::OtherUser(peer)) }
}

#[cfg(test)]
mod tests;
