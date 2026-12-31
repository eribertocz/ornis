//! The server: a fixed number of connections, each with a limit of time for everything that it does.
//!
//! It takes connections and never opens one, so it names no library of the network but the listener of the standard one.

use crate::page::{Page, answer};
use crate::request::{Asked, Reading};
use ornis_clock::Deadline;
use rustls::server::NoServerSessionStorage;
use rustls::{ServerConfig, ServerConnection, Stream};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::Builder;
use std::time::Duration;

/// How many connections are attended at the same time.
pub const PLACES: usize = 64;
/// How many of them one device has.
pub const EACH: usize = 8;
/// The longest time that a connection may take, its handshake included.
pub const LIMIT: Duration = Duration::from_secs(5);
/// How long the program rests when the system gives no connection.
const REST: Duration = Duration::from_millis(50);
/// The bytes that are read at once.
const PART: usize = 1024;
/// The most bytes that are read and forgotten after the answer, so that who still sends receives it whole.
const FORGOTTEN: usize = 64 * 1024;

/// Why the page cannot be served.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServeError {
    /// The certificate or its key cannot be read, or one is not of the other.
    Certificate,
}

impl fmt::Display for ServeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Certificate => formatter.write_str("the certificate or its key cannot be used"),
        }
    }
}

impl std::error::Error for ServeError {}

/// The certificate and the key of these files. No session is resumed, so nothing of a device is remembered.
pub fn tls_of(certificate: &Path, key: &Path) -> Result<Arc<ServerConfig>, ServeError> {
    let failed = |_| ServeError::Certificate;
    let chain = CertificateDer::pem_file_iter(certificate).map_err(failed)?;
    let chain = chain.collect::<Result<Vec<_>, _>>().map_err(failed)?;
    let key = PrivateKeyDer::from_pem_file(key).map_err(failed)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(|tls| tls.with_no_client_auth().with_single_cert(chain, key));
    let mut tls = tls.map_err(|_| ServeError::Certificate)?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    tls.session_storage = Arc::new(NoServerSessionStorage {});
    tls.send_tls13_tickets = 0;
    Ok(Arc::new(tls))
}

/// The devices that are attended now, each once for each connection.
#[derive(Clone, Default)]
struct Devices(Arc<Mutex<Vec<IpAddr>>>);

/// The place of a connection, free again when it is dropped, also when nothing could attend it.
struct Place(Devices, IpAddr);

impl Devices {
    fn list(&self) -> MutexGuard<'_, Vec<IpAddr>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for the device at `address`, while there is one: a device that takes many leaves places to the others.
    fn place(&self, address: IpAddr) -> Option<Place> {
        let mut list = self.list();
        let of_device = list.iter().filter(|other| **other == address).count();
        if list.len() >= PLACES || of_device >= EACH {
            return None;
        }
        list.push(address);
        Some(Place(self.clone(), address))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut list = self.0.list();
        if let Some(place) = list.iter().position(|address| *address == self.1) {
            list.swap_remove(place);
        }
    }
}

/// The two ways of one connection, whose every wait ends with its time.
struct Timed<R, W> {
    read: R,
    write: W,
}

impl<R: FnMut(&mut [u8]) -> io::Result<usize>, W> Read for Timed<R, W> {
    fn read(&mut self, part: &mut [u8]) -> io::Result<usize> {
        (self.read)(part)
    }
}

impl<R, W: FnMut(&[u8]) -> io::Result<usize>> Write for Timed<R, W> {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        (self.write)(part)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Read one head from `stream`; none when who asks left before its end.
fn asked(stream: &mut impl Read) -> io::Result<Option<Asked>> {
    let (mut reading, mut part) = (Reading::default(), [0; PART]);
    loop {
        let length = stream.read(&mut part)?;
        let read = part.get(..length).unwrap_or_default();
        if read.is_empty() {
            return Ok(None);
        }
        if let Some(asked) = reading.read(read) {
            return Ok(Some(asked));
        }
    }
}

/// Do the handshake over `connection`, read one head and give `page`. What fails is only this connection.
fn attend(connection: &mut (impl Read + Write), tls: Arc<ServerConfig>, page: &Page) -> io::Result<()> {
    let mut session = ServerConnection::new(tls).map_err(io::Error::other)?;
    let Some(asked) = asked(&mut Stream::new(&mut session, connection))? else {
        return Ok(());
    };
    Stream::new(&mut session, connection).write_all(answer(page, asked))?;
    session.send_close_notify();
    while session.wants_write() {
        session.write_tls(connection)?;
    }
    // A close with something unread would take the answer away from who still sends.
    let (mut left, mut part) = (FORGOTTEN, [0; PART]);
    while left > 0 {
        match connection.read(&mut part)? {
            0 => break,
            length => left = left.saturating_sub(length),
        }
    }
    Ok(())
}

/// Give `page` to every connection of `listener`, for as long as the program lives.
pub fn serve(listener: &TcpListener, tls: &Arc<ServerConfig>, page: Page) {
    let (devices, page) = (Devices::default(), Arc::new(page));
    loop {
        let Ok((connection, device)) = listener.accept() else {
            std::thread::sleep(REST);
            continue;
        };
        // Without a place it is closed at once.
        let Some(place) = devices.place(device.ip()) else {
            continue;
        };
        let (tls, page) = (tls.clone(), page.clone());
        // A thread that the system does not give closes the connection and frees its place.
        let _started = Builder::new().name("answer".to_owned()).spawn(move || {
            let end = Deadline::after(LIMIT);
            let left = || end.remaining().ok_or(io::Error::from(io::ErrorKind::TimedOut));
            let read = |part: &mut [u8]| {
                connection.set_read_timeout(Some(left()?))?;
                (&connection).read(part)
            };
            let write = |part: &[u8]| {
                connection.set_write_timeout(Some(left()?))?;
                (&connection).write(part)
            };
            let _ended = attend(&mut Timed { read, write }, tls, &page);
            drop(place);
        });
    }
}
