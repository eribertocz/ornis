//! What the assistant of names knows (NET-2.6): the address of this computer now, the one that its pages of steps showed
//! last, and when another device last arrived. What a person added by hand in a router or in a device does not follow a
//! change of address, so a notice says it.

use crate::network::Change;
use crate::network::names::own;
use ornis_clock::{Clock, Monotonic};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use ornis_names::Interfaces;
use ornis_notices::Cause;
use serde::{Deserialize, Serialize};
use std::io;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// The file, in the state folder. It is there once a page of steps was opened.
pub const NAMES_FILE: &str = "names.json";
/// How long the computer has another address before the notice.
const CHANGED: Duration = Duration::from_secs(10 * 60);

/// The document of `names.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    version: Version<1>,
    /// The address that the assistant showed last.
    address: Ipv4Addr,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(NAMES_FILE).ok_or(DiskError::Refused)
}

/// What changes.
#[derive(Default)]
struct Known {
    shown: Option<Ipv4Addr>,
    /// Since when the computer has another one.
    changed: Option<Duration>,
    arrived: Option<SystemTime>,
}

/// The clocks that it reads.
type Clocks = (Arc<dyn Clock + Send + Sync>, Arc<dyn Monotonic + Send + Sync>);

/// What the assistant knows. Its copies are the same.
#[derive(Clone)]
pub struct NamesAssistant {
    disk: Arc<dyn Disk>,
    interfaces: Arc<dyn Interfaces>,
    clocks: Clocks,
    known: Arc<Mutex<Known>>,
}

impl NamesAssistant {
    /// That of the state folder `disk`, on the computer that has `interfaces`.
    pub fn open(disk: Arc<dyn Disk>, interfaces: Arc<dyn Interfaces>, clocks: Clocks) -> Result<Self, DocumentError> {
        let kept: Option<Kept> = read_document(disk.as_ref(), &file()?)?;
        let known = Known {
            shown: kept.map(|kept| kept.address),
            ..Known::default()
        };
        Ok(Self {
            disk,
            interfaces,
            clocks,
            known: Arc::new(Mutex::new(known)),
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The address that the names give now (NET-2.8); `None` when the computer has none that reaches the other devices.
    pub fn address(&self) -> io::Result<Option<Ipv4Addr>> {
        own(self.interfaces.as_ref())
    }

    /// A page of steps showed `address`: it is kept, on the disk when it returns. `false`, and nothing is kept, when this
    /// computer does not have it now.
    pub fn show(&self, address: Ipv4Addr) -> Result<bool, DocumentError> {
        let now = self.address().map_err(|_| DiskError::Refused)?;
        if now != Some(address) {
            return Ok(false);
        }
        let mut known = self.known();
        if known.shown != Some(address) {
            let kept = Kept {
                version: Version,
                address,
            };
            replace_document(self.disk.as_ref(), &file()?, &kept)?;
        }
        (known.shown, known.changed) = (Some(address), None);
        Ok(true)
    }

    /// Another device reached port 80 now.
    pub fn arrive(&self) {
        let now = self.clocks.0.now();
        self.known().arrived = Some(now);
    }

    /// When another device last arrived, since this program started.
    pub fn arrived(&self) -> Option<SystemTime> {
        self.known().arrived
    }

    /// Look once: how its notice changes, while other devices use the installation. Without an address, or when nobody
    /// knows it, nothing is said.
    pub fn look(&self) -> Option<Change> {
        let solved = || Change::Solved(cause(Ipv4Addr::UNSPECIFIED));
        let address = self.address().ok()?;
        let mut known = self.known();
        let Some(shown) = known.shown else {
            return Some(solved());
        };
        match address {
            Some(address) if address != shown => {
                let now = self.clocks.1.elapsed();
                let since = *known.changed.get_or_insert(now);
                (now.saturating_sub(since) >= CHANGED).then(|| Change::Found(cause(address)))
            }
            address => {
                known.changed = None;
                address.map(|_| solved())
            }
        }
    }
}

/// The cause of the notice; what it says of the address is only to be shown.
pub(crate) fn cause(address: Ipv4Addr) -> Cause {
    Cause::NamesAddressChanged {
        address: address.to_string(),
    }
}
