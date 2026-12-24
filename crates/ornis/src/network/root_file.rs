//! The root certificate on port 80 of the name of Ceyx (NET-4.5): `/root` gives it, every other path answers
//! `404`, and no other request of HTTP is served. Whoever asks is not known: the request is small, read once
//! and within a limit, and nothing of it is kept or answered back.

use ornis_authority::{CERTIFICATE_TYPE, ROOT_PATH};
use ornis_clock::Deadline;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The most bytes of a request, whose head is all of it.
pub const LONGEST_REQUEST: usize = 8 * 1024;
/// The longest time that one device may take.
const LIMIT: Duration = Duration::from_secs(5);
/// How many devices are answered at the same time.
const DEVICES: usize = 32;
/// The wait after a connection that the system could not give.
const PAUSE: Duration = Duration::from_millis(200);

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

/// The root certificate that is served, in DER.
#[derive(Clone, Debug, Default)]
pub struct ServedRoot(Arc<Mutex<Vec<u8>>>);

impl ServedRoot {
    /// Serve `der` from now on.
    pub fn set(&self, der: &[u8]) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = der.to_vec();
    }

    fn get(&self) -> Vec<u8> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Serve `root` at `address`, until the program ends. The address that was taken.
pub fn serve(address: SocketAddr, root: ServedRoot) -> io::Result<SocketAddr> {
    let listener = TcpListener::bind(address)?;
    let taken = listener.local_addr()?;
    let answer = move || {
        let devices = Arc::new(AtomicUsize::new(0));
        loop {
            let Ok((mut connection, _)) = listener.accept() else {
                std::thread::sleep(PAUSE);
                continue;
            };
            if devices.fetch_add(1, Ordering::AcqRel) >= DEVICES {
                devices.fetch_sub(1, Ordering::AcqRel);
                continue;
            }
            let (devices, root) = (Arc::clone(&devices), root.clone());
            std::thread::spawn(move || {
                let end = Deadline::after(LIMIT);
                let asked = head(|part| {
                    let left = end.remaining().ok_or(io::ErrorKind::TimedOut)?;
                    connection.set_read_timeout(Some(left))?;
                    connection.read(part)
                });
                if let Some(asked) = asked {
                    let _limited = connection.set_write_timeout(Some(LIMIT));
                    // A device that went away needs no answer.
                    let _sent = connection.write_all(&written(reply_to(&asked), &root.get()));
                }
                devices.fetch_sub(1, Ordering::AcqRel);
            });
        }
    };
    std::thread::Builder::new().name("root".to_owned()).spawn(answer)?;
    Ok(taken)
}

#[cfg(test)]
mod tests {
    use super::*;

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
