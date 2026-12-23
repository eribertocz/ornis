//! The local call of Linux: a Unix socket in a folder where only the account of the receiver writes.

use crate::deadline::Deadline;
use crate::door::{CallError, Caller, Receiver, Serve};
use crate::framing::{check_size, read_message, write_message};
use crate::{ANSWER_TIME, MESSAGE_TIME};
use rustix::net::sockopt::socket_peercred;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The two accounts of the socket open it, and no other.
const SOCKET_MODE: u32 = 0o660;
/// The bits of a mode with which another account writes in a folder.
const OTHERS_WRITE: u32 = 0o022;

/// A stream that ends with its deadline.
struct Limited {
    stream: UnixStream,
    deadline: Deadline,
}

impl Limited {
    fn new(stream: UnixStream, time: Duration) -> Self {
        Self {
            stream,
            deadline: Deadline::after(time),
        }
    }

    fn left(&self) -> std::io::Result<Option<Duration>> {
        self.deadline.left().map(Some).map_err(|_| ErrorKind::TimedOut.into())
    }
}

impl Read for Limited {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        self.stream.set_read_timeout(self.left()?)?;
        self.stream.read(bytes)
    }
}

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.stream.set_write_timeout(self.left()?)?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

/// Whether the system says that the other end of `stream` runs as the user `user`.
fn is_of(stream: &UnixStream, user: u32) -> Result<bool, CallError> {
    let peer = socket_peercred(stream).map_err(|error| CallError::Failed(error.kind()))?;
    Ok(peer.uid.as_raw() == user)
}

/// The end that answers.
#[derive(Debug)]
pub struct SocketReceiver {
    listener: UnixListener,
    allowed: u32,
}

impl SocketReceiver {
    /// Receive at `path` the calls of the user `user`, whose group `group` may open the socket. The
    /// folder of `path` belongs to this process and nobody else writes in it; what is left there of
    /// an earlier run is replaced.
    pub fn listen(path: &Path, user: u32, group: u32) -> Result<Self, CallError> {
        check_folder(path)?;
        match std::fs::symlink_metadata(path) {
            Ok(left) if left.file_type().is_socket() => std::fs::remove_file(path)?,
            Ok(_) => return Err(CallError::Unsafe),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let listener = UnixListener::bind(path)?;
        std::os::unix::fs::chown(path, None, Some(group))?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(SOCKET_MODE))?;
        Ok(Self {
            listener,
            allowed: user,
        })
    }
}

/// Refuse a folder of another account, one where another account writes, or one that is a link.
fn check_folder(path: &Path) -> Result<(), CallError> {
    let folder = path.parent().ok_or(CallError::Unsafe)?;
    let metadata = std::fs::symlink_metadata(folder)?;
    let own = metadata.uid() == rustix::process::geteuid().as_raw();
    let closed = metadata.permissions().mode() & OTHERS_WRITE == 0;
    (metadata.is_dir() && own && closed)
        .then_some(())
        .ok_or(CallError::Unsafe)
}

impl Receiver for SocketReceiver {
    fn serve_next(&mut self, serve: Serve<'_>) -> Result<(), CallError> {
        let (stream, _) = self.listener.accept()?;
        if !is_of(&stream, self.allowed)? {
            return Err(CallError::Stranger);
        }
        let mut stream = Limited::new(stream, MESSAGE_TIME);
        let message = read_message(&mut stream)?;
        let answer = serve(&message);
        stream.deadline = Deadline::after(MESSAGE_TIME);
        write_message(&mut stream, &answer)
    }
}

/// The end that asks.
#[derive(Clone, Debug)]
pub struct SocketCaller {
    path: PathBuf,
    receiver: u32,
}

impl SocketCaller {
    /// Call at `path` the receiver that runs as the user `receiver`.
    pub fn new(path: impl Into<PathBuf>, receiver: u32) -> Self {
        Self {
            path: path.into(),
            receiver,
        }
    }
}

impl Caller for SocketCaller {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        check_size(message)?;
        let stream = UnixStream::connect(&self.path)?;
        if !is_of(&stream, self.receiver)? {
            return Err(CallError::Taken);
        }
        let mut stream = Limited::new(stream, ANSWER_TIME);
        write_message(&mut stream, message)?;
        read_message(&mut stream)
    }
}
