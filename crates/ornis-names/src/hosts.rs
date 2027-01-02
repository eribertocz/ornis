//! The names of the installation in the `hosts` file of the system (NET-2.10), so that every program of this
//! computer finds them with no network and no name server. The rest of the file stays byte for byte.

use crate::{InstallationName, ServiceName};
use std::fmt;
use std::io::{ErrorKind, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The address of every name: this computer itself.
const OWN: &str = "127.0.0.1";
/// The lines around the names, for the person who reads the file.
const BEGIN: &str = "# Ornis: begin";
/// The last of them.
const END: &str = "# Ornis: end";
/// The end of the line that a person adds by hand with the assistant of names (NET-2.6), by which it is found again.
pub const BY_HAND: &str = "# Ornis";
/// What some editors write at the start of a text.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// Why the file was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostsError {
    /// Another line gives one of the names this address: `ORN_NET_NAME_TAKEN`.
    Taken(IpAddr),
    /// The system failed.
    Failed(ErrorKind),
}

impl From<std::io::Error> for HostsError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.kind())
    }
}

impl fmt::Display for HostsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken(address) => write!(formatter, "{} {address}", crate::NAME_TAKEN),
            Self::Failed(kind) => write!(formatter, "the hosts file failed: {kind}"),
        }
    }
}

impl std::error::Error for HostsError {}

/// The lines of the names of `installation`, without their ends.
pub fn hosts_lines(installation: &InstallationName) -> Vec<String> {
    let names = ServiceName::all(installation);
    let names = names.iter().map(|name| format!("{OWN} {}", name.host()));
    let begin = std::iter::once(BEGIN.to_owned());
    begin.chain(names).chain([END.to_owned()]).collect()
}

/// The lines of `text`, each with its end.
fn lines_of(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split_inclusive(|byte| *byte == b'\n')
}

/// `line` without its end.
fn without_end(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

/// The address that `line` gives to one of `names`.
fn address_in(line: &[u8], names: &[ServiceName]) -> Option<IpAddr> {
    let text = String::from_utf8_lossy(line);
    let mut words = text
        .split('#')
        .next()?
        .trim_start_matches('\u{feff}')
        .split_whitespace();
    let address: IpAddr = words.next()?.parse().ok()?;
    let is_ours = |word: &str| {
        let word = word.trim_end_matches('.');
        names.iter().any(|name| name.host().eq_ignore_ascii_case(word))
    };
    words.any(is_ours).then_some(address)
}

/// The same, when it is not this computer itself.
fn other_address(line: &[u8], names: &[ServiceName]) -> Option<IpAddr> {
    address_in(line, names).filter(|address| *address != IpAddr::from([127, 0, 0, 1]))
}

/// Whether `line` is the one that the assistant of NET-2.6 writes for one of `names`.
fn is_by_hand(line: &[u8], names: &[ServiceName]) -> bool {
    without_end(line).ends_with(BY_HAND.as_bytes()) && address_in(line, names).is_some()
}

/// `text` without the lines `recorded`, each once, whatever else was changed since: also when only some of
/// them are left.
pub fn without_lines(text: &[u8], recorded: &[String]) -> Vec<u8> {
    let mut left: Vec<&[u8]> = recorded.iter().map(|line| line.as_bytes()).collect();
    let (mark, text) = match text.strip_prefix(BYTE_ORDER_MARK) {
        Some(rest) => (BYTE_ORDER_MARK, rest),
        None => (&[][..], text),
    };
    let mut kept = mark.to_vec();
    for line in lines_of(text) {
        if let Some(position) = left.iter().position(|own| *own == without_end(line)) {
            left.remove(position);
        } else {
            kept.extend_from_slice(line);
        }
    }
    kept
}

/// `text` with the names of `installation`, in the place of the lines `recorded`. They go first, so that
/// removing them gives back exactly what was there, whatever its last line is. Only the lines that the assistant of NET-2.6
/// wrote for these names go: run here, or before the installation moved here, they would give another address.
pub fn with_names(text: &[u8], installation: &InstallationName, recorded: &[String]) -> Result<Vec<u8>, HostsError> {
    let names = ServiceName::all(installation);
    let others = without_lines(text, recorded);
    let others: Vec<u8> = lines_of(&others)
        .filter(|line| !is_by_hand(line, &names))
        .collect::<Vec<_>>()
        .concat();
    if let Some(address) = lines_of(&others).find_map(|line| other_address(line, &names)) {
        return Err(HostsError::Taken(address));
    }
    let end = if cfg!(windows) { "\r\n" } else { "\n" };
    let lines = hosts_lines(installation).into_iter().map(|line| line + end);
    let (mark, others) = match others.strip_prefix(BYTE_ORDER_MARK) {
        Some(rest) => (BYTE_ORDER_MARK, rest),
        None => (&[][..], others.as_slice()),
    };
    Ok([mark, lines.collect::<String>().as_bytes(), others].concat())
}

/// The `hosts` file of a computer.
pub trait HostsFile: Send + Sync {
    /// Its content; nothing when there is no such file.
    fn read(&self) -> Result<Vec<u8>, HostsError>;

    /// Replace it whole: it is on the disk when it returns.
    fn write(&self, text: &[u8]) -> Result<(), HostsError>;
}

/// The file of this computer.
#[derive(Clone, Debug)]
pub struct SystemHosts {
    path: PathBuf,
}

impl SystemHosts {
    /// The file `path`: `/etc/hosts`, or `System32\drivers\etc\hosts` in the folder of Windows.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

/// Bring the names of the folder of `path` to the disk, where the system asks for it.
fn sync_folder(path: &Path) -> std::io::Result<()> {
    match path.parent() {
        Some(folder) if cfg!(unix) => std::fs::File::open(folder)?.sync_all(),
        _ => Ok(()),
    }
}

impl HostsFile for SystemHosts {
    fn read(&self) -> Result<Vec<u8>, HostsError> {
        match std::fs::read(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            read => Ok(read?),
        }
    }

    fn write(&self, text: &[u8]) -> Result<(), HostsError> {
        let new = self.path.with_file_name("hosts.ornis-new");
        match std::fs::remove_file(&new) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let written = (|| {
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
            file.write_all(text)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // Every account reads it, whatever the mask of this process.
                let mode = self
                    .path
                    .metadata()
                    .map_or(0o644, |found| found.permissions().mode() & 0o777);
                file.set_permissions(std::fs::Permissions::from_mode(mode))?;
            }
            file.sync_all()?;
            drop(file);
            std::fs::rename(&new, &self.path)?;
            sync_folder(&self.path)
        })();
        if written.is_err() {
            let _removed = std::fs::remove_file(&new);
        }
        Ok(written?)
    }
}

/// What does each change of the simulated file, or fails before or after it (ARC-4.4). It gives whether the
/// change says that it was done.
pub type HostsGate = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

/// A `hosts` file in memory, for tests. Its copies are the same.
#[derive(Clone)]
pub struct SimulatedHosts {
    gate: HostsGate,
    text: Arc<Mutex<Vec<u8>>>,
}

impl SimulatedHosts {
    /// A file with `text`, whose changes go through `gate`.
    pub fn new(text: &[u8], gate: HostsGate) -> Self {
        Self {
            gate,
            text: Arc::new(Mutex::new(text.to_vec())),
        }
    }
}

impl HostsFile for SimulatedHosts {
    fn read(&self) -> Result<Vec<u8>, HostsError> {
        Ok(self.text.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }

    fn write(&self, text: &[u8]) -> Result<(), HostsError> {
        let is_done = (self.gate)(&mut || *self.text.lock().unwrap_or_else(PoisonError::into_inner) = text.to_vec());
        is_done.then_some(()).ok_or(HostsError::Failed(ErrorKind::Other))
    }
}
