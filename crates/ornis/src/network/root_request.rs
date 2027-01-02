//! A request to port 80 (NET-4.5), which any device of the network sends: it is small, read once and within a limit, and
//! nothing of it is kept or answered back.

use ornis_authority::ROOT_PATH;
use ornis_catalog::Language;
use std::io;

/// The path of the guide of a device.
pub const GUIDE_PATH: &str = "/guide";
/// The most bytes of a request, whose head is all of it.
pub const LONGEST_REQUEST: usize = 8 * 1024;

/// What is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The certificate; without its bytes for `HEAD`.
    Root {
        /// Whether only the head was asked.
        is_head: bool,
    },
    /// The guide that says how to install it.
    Guide {
        /// Whether only the head was asked.
        is_head: bool,
        /// The language of the browser.
        language: Language,
    },
    /// There is nothing at that path.
    NotFound,
    /// Only reading is possible.
    NotAllowed,
    /// It is no request of HTTP/1.
    Malformed,
}

/// The lines of `head`, without their ends.
fn lines(head: &[u8]) -> impl Iterator<Item = &str> {
    head.split(|byte| *byte == b'\n').map(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        std::str::from_utf8(line).unwrap_or_default()
    })
}

/// The language that the browser of `head` asks for, English when it says none that the catalog has.
fn language_of(head: &[u8]) -> Language {
    let headers = lines(head).skip(1).take_while(|line| !line.is_empty());
    let mut headers = headers.filter_map(|line| line.split_once(':'));
    let asked = headers.find(|(name, _)| name.eq_ignore_ascii_case("accept-language"));
    Language::of_browser(asked.map_or("", |(_, value)| value))
}

/// What the request with the head `head` is answered.
pub fn reply_to(head: &[u8]) -> Reply {
    let mut words = lines(head).next().unwrap_or_default().split(' ');
    let (method, target, version) = (words.next(), words.next(), words.next());
    let (Some(method), Some(target), Some("HTTP/1.1" | "HTTP/1.0"), None) = (method, target, version, words.next())
    else {
        return Reply::Malformed;
    };
    let path = target.split_once('?').map_or(target, |(path, _)| path);
    let is_head = method == "HEAD";
    match method {
        "GET" | "HEAD" if path == ROOT_PATH => Reply::Root { is_head },
        "GET" | "HEAD" if path == GUIDE_PATH => Reply::Guide {
            is_head,
            language: language_of(head),
        },
        "GET" | "HEAD" => Reply::NotFound,
        _ => Reply::NotAllowed,
    }
}

/// Read a request to the end of its head, with `read`; none when it is too long, or it ends before.
pub(super) fn head(mut read: impl FnMut(&mut [u8]) -> io::Result<usize>) -> Option<Vec<u8>> {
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
