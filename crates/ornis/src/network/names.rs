//! The names on the network while other devices use the installation (NET-2.8): a thread of its own looks at
//! the adapters of the computer every few seconds, and the rest of `ornis` reads how the names are.

use ornis_clock::Monotonic;
use ornis_names::{Interfaces, Publication, Publisher, own_address, public_address};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often the address of the computer is looked at.
pub const LOOK: Duration = Duration::from_secs(5);
/// How often the network is asked for the names, as another device would.
const CHECK: Duration = Duration::from_secs(60);
/// A look that comes this late says that the computer slept.
const SLEPT: Duration = Duration::from_secs(15);

/// The address that the names give, on the computer that has `interfaces` (NET-2.8); `None` when it has none that reaches
/// the other devices.
pub fn own(interfaces: &dyn Interfaces) -> std::io::Result<Option<Ipv4Addr>> {
    Ok(own_address(&interfaces.list()?).map(|own| own.address))
}

/// How the names and the addresses of the computer are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    /// How the names are published.
    pub publication: Publication,
    /// A public address of IPv6 of the computer (NET-5.1).
    pub public: Option<Ipv6Addr>,
}

/// The looks of the thread, one after the other.
pub struct Follower {
    interfaces: Arc<dyn Interfaces>,
    publisher: Publisher,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    looked: Option<Duration>,
    checked: Duration,
    names: Names,
}

impl Follower {
    /// Follow `interfaces` with the names of `publisher`.
    pub fn new(
        interfaces: Arc<dyn Interfaces>,
        publisher: Publisher,
        monotonic: Arc<dyn Monotonic + Send + Sync>,
    ) -> Self {
        Self {
            interfaces,
            publisher,
            checked: monotonic.elapsed(),
            monotonic,
            looked: None,
            names: Names::default(),
        }
    }

    /// Look once: the names are published again when the address changed or the computer woke up.
    pub fn look(&mut self) -> &Names {
        // Adapters that cannot be read say nothing: the names stay.
        if let Ok(interfaces) = self.interfaces.list() {
            let now = self.monotonic.elapsed();
            let slept = self.looked.is_some_and(|looked| now.saturating_sub(looked) >= SLEPT);
            self.names.public = public_address(&interfaces);
            if !slept && now.saturating_sub(self.checked) >= CHECK {
                self.publisher.check(now);
                self.checked = self.monotonic.elapsed();
            }
            self.publisher
                .follow(own_address(&interfaces), slept, self.monotonic.elapsed());
            self.names.publication = self.publisher.publication().clone();
            // Without the time that publishing took.
            self.looked = Some(self.monotonic.elapsed());
        }
        &self.names
    }
}

/// The thread, which ends, and removes the names from the network, when this is dropped.
pub struct NamesThread {
    names: Arc<Mutex<Names>>,
    end: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

fn go_on(mut follower: Follower, names: &Mutex<Names>, end: &Receiver<()>) {
    loop {
        let found = follower.look().clone();
        *names.lock().unwrap_or_else(PoisonError::into_inner) = found;
        if end.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

impl NamesThread {
    /// Start it.
    pub fn start(follower: Follower) -> std::io::Result<Self> {
        let names = Arc::new(Mutex::new(Names::default()));
        let (end, ended) = channel();
        let of_thread = Arc::clone(&names);
        let thread = std::thread::Builder::new()
            .name("names".to_owned())
            .spawn(move || go_on(follower, &of_thread, &ended))?;
        Ok(Self {
            names,
            end: Some(end),
            thread: Some(thread),
        })
    }

    /// How the names are now.
    pub fn names(&self) -> Names {
        self.names.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for NamesThread {
    fn drop(&mut self) {
        drop(self.end.take());
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}
