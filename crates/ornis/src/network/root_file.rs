//! Port 80 of the name of Ceyx (NET-4.5): `/root` gives the root certificate and `/guide` the page that says how to install
//! it, every other path answers `404`, and no other request of HTTP is served. Whoever asks is not known: each connection
//! has its limits.

use crate::network::guide::Guide;
use crate::network::root_request::head;
pub use crate::network::root_request::{GUIDE_PATH, LONGEST_REQUEST, Reply, reply_to};
use ornis_authority::CERTIFICATE_TYPE;
use ornis_clock::Deadline;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

/// The longest time that one device may take to ask, and then to receive the whole answer.
const LIMIT: Duration = Duration::from_secs(5);
/// How many devices are answered at the same time.
const DEVICES: usize = 32;
/// How many connections of them one device has.
const EACH: usize = 4;
/// How often a new connection is looked for.
const PAUSE: Duration = Duration::from_millis(50);

/// What is answered: a status, a type, the headers of its own, and a body whose bytes `HEAD` does not receive.
struct Written<'a> {
    status: &'static str,
    kind: &'static str,
    headers: &'a str,
    body: &'a [u8],
    is_head: bool,
}

impl Written<'_> {
    /// An answer without a body.
    const fn empty(status: &'static str) -> Self {
        Self {
            status,
            kind: "text/plain",
            headers: "",
            body: &[],
            is_head: false,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let Self {
            status,
            kind,
            headers,
            body,
            is_head,
        } = self;
        let mut bytes = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{headers}Cache-Control: no-store\r\n\
             X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        if !is_head {
            bytes.extend_from_slice(body);
        }
        bytes
    }
}

/// The bytes of `reply`, where the certificate is `root` in DER, and whether a device receives one of the two files with them. There is none
/// of them while there is no root.
fn written(reply: Reply, root: &[u8], guide: Option<&Guide>) -> (Vec<u8>, bool) {
    let found = match reply {
        Reply::Root { is_head } => Some(Written {
            status: "200 OK",
            kind: CERTIFICATE_TYPE,
            headers: "",
            body: root,
            is_head,
        }),
        Reply::Guide { is_head, language } => guide.map(|guide| Written {
            status: "200 OK",
            kind: "text/html; charset=utf-8",
            headers: guide.headers(),
            body: guide.page(language),
            is_head,
        }),
        Reply::NotAllowed => {
            return (
                Written::empty("405 Method Not Allowed\r\nAllow: GET, HEAD").bytes(),
                false,
            );
        }
        Reply::Malformed => return (Written::empty("400 Bad Request").bytes(), false),
        Reply::NotFound => None,
    };
    let found = found.filter(|_| !root.is_empty());
    let is_file = found.as_ref().is_some_and(|found| !found.is_head);
    (found.unwrap_or(Written::empty("404 Not Found")).bytes(), is_file)
}

/// Give all of `answer` to `write`, which takes a part of it in the time that is left until `end`: a device that reads slowly
/// holds its place no longer than that.
fn give(answer: &[u8], end: &Deadline, mut write: impl FnMut(&[u8], Duration) -> io::Result<usize>) -> io::Result<()> {
    let mut rest = answer;
    while !rest.is_empty() {
        let left = end.remaining().ok_or(io::ErrorKind::TimedOut)?;
        let taken = write(rest, left)?;
        rest = rest
            .get(taken..)
            .filter(|_| taken > 0)
            .ok_or(io::ErrorKind::WriteZero)?;
    }
    Ok(())
}

/// What is told when another device arrives.
type Told = Arc<dyn Fn() + Send + Sync>;

/// The root certificate that is served, in DER, its guide, and whether another device received one of them.
#[derive(Clone, Default)]
pub struct ServedRoot {
    root: Arc<Mutex<Vec<u8>>>,
    has_arrived: Arc<AtomicBool>,
    told: Option<Told>,
    guide: Option<Arc<Guide>>,
}

impl ServedRoot {
    /// The same, where `told` is told each time that another device arrives.
    #[must_use]
    pub fn telling(mut self, told: impl Fn() + Send + Sync + 'static) -> Self {
        self.told = Some(Arc::new(told));
        self
    }

    /// The same, with its guide.
    #[must_use]
    pub fn guided_by(mut self, guide: Arc<Guide>) -> Self {
        self.guide = Some(guide);
        self
    }

    /// Another device arrived.
    fn arrive(&self) {
        self.has_arrived.store(true, Ordering::SeqCst);
        if let Some(told) = &self.told {
            told();
        }
    }

    /// Serve `der` from now on.
    pub fn set(&self, der: &[u8]) {
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = der.to_vec();
    }

    fn get(&self) -> Vec<u8> {
        self.root.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether another device received one of both since the last question (INS-5.5).
    pub fn has_arrived(&self) -> bool {
        self.has_arrived.swap(false, Ordering::SeqCst)
    }
}

/// Whether a connection from `device` to the address `own` of this computer comes from another one: a computer that asks
/// for its own address does it from that same address.
fn is_another(device: IpAddr, own: IpAddr) -> bool {
    !device.is_loopback() && device != own
}

/// The devices that are answered now, each once for each connection.
#[derive(Clone, Default)]
struct Devices(Arc<Mutex<Vec<IpAddr>>>);

impl Devices {
    fn list(&self) -> MutexGuard<'_, Vec<IpAddr>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for the device at `address`, while there is one: a device that takes many leaves places to the others.
    fn place(&self, address: IpAddr) -> Option<Place> {
        let mut list = self.list();
        let of_device = list.iter().filter(|other| **other == address).count();
        (list.len() < DEVICES && of_device < EACH).then(|| {
            list.push(address);
            Place {
                devices: self.clone(),
                address,
            }
        })
    }
}

/// The place of a connection, free again when it is dropped, also when nothing could answer it.
struct Place {
    devices: Devices,
    address: IpAddr,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut list = self.devices.list();
        if let Some(place) = list.iter().position(|address| *address == self.address) {
            list.swap_remove(place);
        }
    }
}

/// Take a request from `read` and give its answer, from `root`, to `write`, each with the time that is left for it; whether one of
/// the two files was given whole.
fn answer_to(
    root: &ServedRoot,
    mut read: impl FnMut(&mut [u8], Duration) -> io::Result<usize>,
    write: impl FnMut(&[u8], Duration) -> io::Result<usize>,
) -> bool {
    let end = Deadline::after(LIMIT);
    let asked = head(|part| read(part, end.remaining().ok_or(io::ErrorKind::TimedOut)?));
    let Some(asked) = asked else { return false };
    let (answer, is_file) = written(reply_to(&asked), &root.get(), root.guide.as_deref());
    // A device that went away needs no answer.
    give(&answer, &Deadline::after(LIMIT), write).is_ok() && is_file
}

/// The server of both files, which closes its port when it is dropped.
pub struct RootServer {
    address: SocketAddr,
    is_ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RootServer {
    /// Serve `root`, with its guide, at `address`.
    pub fn start(address: SocketAddr, root: ServedRoot) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let is_ended = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&is_ended);
        let accept = move || {
            let devices = Devices::default();
            while !ended.load(Ordering::Acquire) {
                let Ok((connection, device)) = listener.accept() else {
                    std::thread::sleep(PAUSE);
                    continue;
                };
                // On some systems it is as the listener is.
                let is_waiting = connection.set_nonblocking(false).is_ok();
                let Some(place) = devices.place(device.ip()).filter(|_| is_waiting) else {
                    continue;
                };
                let root = root.clone();
                // A thread that the system does not give closes the connection and frees its place.
                let _started = Builder::new().name("root-answer".to_owned()).spawn(move || {
                    let read = |part: &mut [u8], left| {
                        connection.set_read_timeout(Some(left))?;
                        (&connection).read(part)
                    };
                    let write = |part: &[u8], left| {
                        connection.set_write_timeout(Some(left))?;
                        (&connection).write(part)
                    };
                    let own = connection.local_addr();
                    let is_given = answer_to(&root, read, write);
                    if is_given && own.is_ok_and(|own| is_another(device.ip(), own.ip())) {
                        root.arrive();
                    }
                    drop(place);
                });
            }
        };
        let thread = Some(Builder::new().name("root".to_owned()).spawn(accept)?);
        Ok(Self {
            address,
            is_ended,
            thread,
        })
    }

    /// The address that was taken.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for RootServer {
    fn drop(&mut self) {
        self.is_ended.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_4_5_a_device_that_takes_many_places_leaves_the_others_theirs() {
        let devices = Devices::default();
        let at = |last: u8| IpAddr::from([192, 168, 1, last]);
        let mut held: Vec<Place> = (0..EACH).filter_map(|_| devices.place(at(1))).collect();
        assert!(held.len() == EACH && devices.place(at(1)).is_none());
        held.extend((2..=u8::MAX).filter_map(|last| devices.place(at(last))));
        assert_eq!(held.len(), DEVICES);
        drop(held);
        assert!(devices.list().is_empty() && devices.place(at(1)).is_some());
    }

    #[test]
    fn net_4_5_a_device_that_reads_slowly_has_one_limit_for_the_whole_answer() {
        let answer = vec![b'a'; 10_000];
        let (mut given, mut lefts) = (Vec::new(), Vec::new());
        let whole = give(&answer, &Deadline::after(LIMIT), |part, _| {
            let taken = part.len().min(3_000);
            given.extend_from_slice(&part[..taken]);
            Ok(taken)
        });
        assert!(whole.is_ok() && given == answer);
        // One byte each time, always inside the limit of one write.
        let slow = give(&answer, &Deadline::after(Duration::from_millis(50)), |_, left| {
            lefts.push(left);
            std::thread::sleep(Duration::from_millis(5));
            Ok(1)
        });
        assert_eq!(slow.map_err(|error| error.kind()), Err(io::ErrorKind::TimedOut));
        assert!(
            lefts.len() <= 11 && lefts.is_sorted_by(|one, next| one >= next),
            "{lefts:?}"
        );
        let gone = give(&answer, &Deadline::after(LIMIT), |_, _| Ok(0));
        assert_eq!(gone.map_err(|error| error.kind()), Err(io::ErrorKind::WriteZero));
    }

    #[test]
    fn net_1_6_and_ins_5_5_only_a_request_from_another_address_is_a_device_that_arrived() {
        let at = |address: [u8; 4]| IpAddr::from(address);
        assert!(is_another(at([192, 168, 1, 7]), at([192, 168, 1, 2])));
        assert!(!is_another(at([192, 168, 1, 2]), at([192, 168, 1, 2])));
        assert!(!is_another(at([127, 0, 0, 1]), at([127, 0, 0, 1])));
    }
}
