//! Avahi, the system responder of Linux, over D-Bus (NET-2.1, TEC-1).

use crate::{Operation, RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName};
use ornis_clock::Deadline;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::runtime::Runtime;
use zbus::{Connection, Message, OwnedObjectPath};

/// The bus name of Avahi.
const DESTINATION: &str = "org.freedesktop.Avahi";
/// The interface of the server object, at `/`.
const SERVER: &str = "org.freedesktop.Avahi.Server";
/// The interface of an entry group.
const ENTRY_GROUP: &str = "org.freedesktop.Avahi.EntryGroup";
/// Every interface (`AVAHI_IF_UNSPEC`) and every protocol (`AVAHI_PROTO_UNSPEC`).
const UNSPECIFIED: i32 = -1;
/// `AVAHI_PUBLISH_NO_REVERSE`: no reverse record, so that the five names share one address.
const NO_REVERSE: u32 = 16;
/// The states of an entry group: established, collision and failure.
const ESTABLISHED: i32 = 2;
/// A collision: another device answers the name.
const COLLISION: i32 = 3;
/// A failure of the group.
const FAILURE: i32 = 4;
/// How long a registration waits for Avahi to probe the name (RFC 6762).
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// How long Avahi, or the system bus, may take for one call. One that takes longer hangs, and is as one that is not
/// there.
const LIMIT: Duration = Duration::from_secs(5);
/// How often the state of a group is read while it probes.
const STATE_INTERVAL: Duration = Duration::from_millis(100);

/// Avahi, reached over the system bus.
pub struct AvahiResponder {
    bus: Arc<Bus>,
    /// The adapter where the names are published.
    interface: i32,
}

/// The connection to the system bus and the runtime it runs on.
struct Bus {
    runtime: Runtime,
    connection: Connection,
    /// Whether a call took longer than [`LIMIT`]: nothing more is asked of it, so that a hang costs its time once.
    hangs: AtomicBool,
}

/// A failure of Avahi.
const fn error(operation: Operation) -> ResponderError {
    ResponderError::new(ResponderKind::Avahi, operation)
}

impl AvahiResponder {
    /// Connect to Avahi, if it runs and publishes names: `None` when the system bus or Avahi is absent, and when its
    /// settings refuse every name, as `disable-publishing=yes` does (NET-2.1).
    pub fn connect() -> Option<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        let connecting = async { tokio::time::timeout(LIMIT, Connection::system()).await };
        let connection = runtime.block_on(connecting).ok()?.ok()?;
        let bus = Bus {
            runtime,
            connection,
            hangs: AtomicBool::new(false),
        };
        bus.publishes().then_some(())?;
        Some(Self {
            bus: Arc::new(bus),
            interface: UNSPECIFIED,
        })
    }

    /// The same, for the adapter number `index` alone (NET-2.8).
    pub fn on(self, index: u32) -> Self {
        Self {
            interface: i32::try_from(index).unwrap_or(UNSPECIFIED),
            ..self
        }
    }
}

/// The failure of a call that took too long.
fn late() -> zbus::Error {
    zbus::Error::from(std::io::Error::from(ErrorKind::TimedOut))
}

impl Bus {
    /// Whether Avahi accepts a record of another program. The one that is asked is never committed: it does not reach
    /// the network.
    fn publishes(&self) -> bool {
        let made = self.call("/", SERVER, "EntryGroupNew", &());
        let Ok(group) = made.and_then(|reply| reply.body().deserialize::<OwnedObjectPath>()) else {
            return false;
        };
        let local = Ipv4Addr::LOCALHOST.to_string();
        let body = (UNSPECIFIED, UNSPECIFIED, NO_REVERSE, "ornis-asks.local", local);
        let accepted = self.call(group.as_str(), ENTRY_GROUP, "AddAddress", &body);
        let _freed = self.call(group.as_str(), ENTRY_GROUP, "Free", &());
        accepted.is_ok()
    }

    /// Call `method` of `interface` on the object `path` of Avahi.
    fn call<B>(&self, path: &str, interface: &str, method: &str, body: &B) -> zbus::Result<Message>
    where
        B: serde::Serialize + zbus::DynamicType,
    {
        if self.hangs.load(Ordering::Acquire) {
            return Err(late());
        }
        let calling = self
            .connection
            .call_method(Some(DESTINATION), path, Some(interface), method, body);
        // A timer can only be made inside the runtime.
        let answer = self
            .runtime
            .block_on(async { tokio::time::timeout(LIMIT, calling).await });
        answer.unwrap_or_else(|_| {
            self.hangs.store(true, Ordering::Release);
            Err(late())
        })
    }

    /// The state of the entry group at `path`, once it is no longer probing, or `None` when
    /// the probe takes longer than [`PROBE_TIMEOUT`].
    fn settled_state(&self, path: &str) -> zbus::Result<Option<i32>> {
        let deadline = Deadline::after(PROBE_TIMEOUT);
        while deadline.remaining().is_some() {
            let state: i32 = self.call(path, ENTRY_GROUP, "GetState", &())?.body().deserialize()?;
            if matches!(state, ESTABLISHED | COLLISION | FAILURE) {
                return Ok(Some(state));
            }
            // A timer can only be made inside the runtime.
            self.runtime
                .block_on(async { tokio::time::sleep(STATE_INTERVAL).await });
        }
        Ok(None)
    }
}

impl Responder for AvahiResponder {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Avahi
    }

    fn answering_address(&self, name: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        let body = (self.interface, UNSPECIFIED, name.host(), UNSPECIFIED, 0_u32);
        let Ok(reply) = self.bus.call("/", SERVER, "ResolveHostName", &body) else {
            return Ok(None);
        };
        let (_, _, _, _, address, _): (i32, i32, String, i32, String, u32) =
            reply.body().deserialize().map_err(|_| error(Operation::Query))?;
        address.parse().map(Some).map_err(|_| error(Operation::Query))
    }

    fn register(&self, name: &ServiceName, addresses: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        let failed = || RegisterFailure::Responder(error(Operation::Register));
        let group: OwnedObjectPath = self
            .bus
            .call("/", SERVER, "EntryGroupNew", &())
            .and_then(|reply| reply.body().deserialize())
            .map_err(|_| failed())?;
        let registration = AvahiRegistration {
            bus: Arc::clone(&self.bus),
            group: group.as_str().to_owned(),
        };
        for address in addresses {
            let body = (
                self.interface,
                UNSPECIFIED,
                NO_REVERSE,
                name.host(),
                address.to_string(),
            );
            self.bus
                .call(&registration.group, ENTRY_GROUP, "AddAddress", &body)
                .map_err(|_| failed())?;
        }
        self.bus
            .call(&registration.group, ENTRY_GROUP, "Commit", &())
            .map_err(|_| failed())?;
        match self.bus.settled_state(&registration.group) {
            Ok(Some(ESTABLISHED)) => Ok(Box::new(registration)),
            Ok(Some(COLLISION)) => Err(RegisterFailure::Conflict),
            _ => Err(failed()),
        }
    }
}

/// A name kept by Avahi: an entry group, freed when dropped.
struct AvahiRegistration {
    bus: Arc<Bus>,
    group: String,
}

impl Registration for AvahiRegistration {}

impl Drop for AvahiRegistration {
    fn drop(&mut self) {
        let _freed = self.bus.call(&self.group, ENTRY_GROUP, "Free", &());
    }
}
