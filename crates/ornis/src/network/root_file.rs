//! The root certificate on port 80 of the name of Ceyx (NET-4.5): `/root` gives it, every other path answers
//! `404`, and no other request of HTTP is served. Whoever asks is not known: the request is small, read once
//! and within a limit, and nothing of it is kept or answered back.

use ornis_authority::{CERTIFICATE_TYPE, ROOT_PATH};
use ornis_clock::Deadline;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

/// The most bytes of a request, whose head is all of it.
pub const LONGEST_REQUEST: usize = 8 * 1024;
/// The longest time that one device may take.
const LIMIT: Duration = Duration::from_secs(5);
/// How many devices are answered at the same time.
const DEVICES: usize = 32;
/// How many connections of them one device has.
const EACH: usize = 4;
/// How often a new connection is looked for.
const PAUSE: Duration = Duration::from_millis(50);

/// An answer: its status, and the certificate when it holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The certificate; without its bytes for `HEAD`.
    Root {
        /// Whether only the head was asked.
        is_head: bool,
    },
    /// There is nothing at that path.
    NotFound,
    /// Only reading is possible.
    NotAllowed,
    /// It is no request of HTTP/1.
    Malformed,
}

/// What the request with the head `head` is answered.
pub fn reply_to(head: &[u8]) -> Reply {
    let line = head.split(|byte| *byte == b'\n').next().unwrap_or_default();
    let line = std::str::from_utf8(line.strip_suffix(b"\r").unwrap_or(line)).unwrap_or_default();
    let mut words = line.split(' ');
    let (method, target, version) = (words.next(), words.next(), words.next());
    let (Some(method), Some(target), Some("HTTP/1.1" | "HTTP/1.0"), None) = (method, target, version, words.next())
    else {
        return Reply::Malformed;
    };
    let path = target.split_once('?').map_or(target, |(path, _)| path);
    match method {
        "GET" | "HEAD" if path == ROOT_PATH => Reply::Root {
            is_head: method == "HEAD",
        },
        "GET" | "HEAD" => Reply::NotFound,
        _ => Reply::NotAllowed,
    }
}

/// The bytes of `reply`, where the certificate is `root` in DER.
fn written(reply: Reply, root: &[u8]) -> Vec<u8> {
    let reply = match reply {
        // There is no root to give yet.
        Reply::Root { .. } if root.is_empty() => Reply::NotFound,
        reply => reply,
    };
    let (status, length) = match reply {
        Reply::Root { .. } => ("200 OK", root.len()),
        Reply::NotFound => ("404 Not Found", 0),
        Reply::NotAllowed => ("405 Method Not Allowed\r\nAllow: GET, HEAD", 0),
        Reply::Malformed => ("400 Bad Request", 0),
    };
    let kind = if length == 0 { "text/plain" } else { CERTIFICATE_TYPE };
    let mut bytes = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
    )
    .into_bytes();
    if reply == (Reply::Root { is_head: false }) {
        bytes.extend_from_slice(root);
    }
    bytes
}

/// Read a request to the end of its head, with `read`; none when it is too long, or it ends before.
fn head(mut read: impl FnMut(&mut [u8]) -> io::Result<usize>) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut part = [0u8; 1024];
    while bytes.len() < LONGEST_REQUEST {
        let length = read(&mut part).ok()?;
        bytes.extend_from_slice(part.get(..length).filter(|part| !part.is_empty())?);
        if bytes.windows(4).any(|end| end == b"\r\n\r\n") {
            return Some(bytes);
        }
    }
    None
}

/// What is told when another device arrives.
type Told = Arc<dyn Fn() + Send + Sync>;

/// The root certificate that is served, in DER, and whether another device received it.
#[derive(Clone, Default)]
pub struct ServedRoot {
    root: Arc<Mutex<Vec<u8>>>,
    has_arrived: Arc<AtomicBool>,
    told: Option<Told>,
}

impl ServedRoot {
    /// None yet, and `told` is told each time that another device arrives.
    pub fn telling(told: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            told: Some(Arc::new(told)),
            ..Self::default()
        }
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

    /// Whether another device received it since the last question (INS-5.5).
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

/// The server of the root, which closes its port when it is dropped.
pub struct RootServer {
    address: SocketAddr,
    is_ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RootServer {
    /// Serve `root` at `address`.
    pub fn start(address: SocketAddr, root: ServedRoot) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let is_ended = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&is_ended);
        let accept = move || {
            let devices = Devices::default();
            while !ended.load(Ordering::Acquire) {
                let Ok((mut connection, device)) = listener.accept() else {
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
                    let end = Deadline::after(LIMIT);
                    let asked = head(|part| {
                        let left = end.remaining().ok_or(io::ErrorKind::TimedOut)?;
                        connection.set_read_timeout(Some(left))?;
                        connection.read(part)
                    });
                    if let Some(asked) = asked {
                        let _limited = connection.set_write_timeout(Some(LIMIT));
                        let (reply, certificate) = (reply_to(&asked), root.get());
                        // A device that went away needs no answer.
                        let is_sent = connection.write_all(&written(reply, &certificate)).is_ok();
                        let own = connection.local_addr();
                        let is_another = own.is_ok_and(|own| is_another(device.ip(), own.ip()));
                        if is_sent && is_another && !certificate.is_empty() && matches!(reply, Reply::Root { .. }) {
                            root.arrive();
                        }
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
    fn net_1_6_and_ins_5_5_only_a_request_from_another_address_is_a_device_that_arrived() {
        let at = |address: [u8; 4]| IpAddr::from(address);
        assert!(is_another(at([192, 168, 1, 7]), at([192, 168, 1, 2])));
        assert!(!is_another(at([192, 168, 1, 2]), at([192, 168, 1, 2])));
        assert!(!is_another(at([127, 0, 0, 1]), at([127, 0, 0, 1])));
    }

    #[test]
    fn net_4_5_a_request_that_never_ends_or_is_too_long_has_no_answer() {
        let endless = head(|part| {
            part.fill(b'a');
            Ok(part.len())
        });
        assert_eq!(endless, None);
        let mut parts = [b"GET /ro".as_slice(), b"ot HTTP/1.1\r\n\r", b"\n"].into_iter();
        let mut read = |part: &mut [u8]| {
            let next = parts.next().unwrap_or_default();
            part[..next.len()].copy_from_slice(next);
            Ok(next.len())
        };
        assert_eq!(
            head(&mut read).as_deref(),
            Some(b"GET /root HTTP/1.1\r\n\r\n".as_slice())
        );
        assert_eq!(head(&mut read), None, "it ended before its head");
    }
}
