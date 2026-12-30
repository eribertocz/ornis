//! What is read of a request: where its head ends, and whether it asks for the head alone.

/// The most bytes of the head of a request.
pub const LONGEST_HEAD: usize = 8 * 1024;

/// What a request asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The page: whatever the method, the path and everything else say.
    Page,
    /// Its head alone: an answer to `HEAD` has no body.
    Head,
}

/// The end of a head.
const END: &[u8] = b"\r\n\r\n";
/// The one method whose answer is another.
const HEAD: &[u8] = b"HEAD ";

/// The reading of one head. It keeps the first bytes, which say the method, and how much of the end it has seen: never the
/// rest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reading {
    length: usize,
    start: [u8; HEAD.len()],
    seen: usize,
}

impl Reading {
    /// Read `bytes`, that came after those of before: what is asked, once the head ended or is too long.
    pub fn read(&mut self, bytes: &[u8]) -> Option<Asked> {
        for byte in bytes {
            if let Some(place) = self.start.get_mut(self.length) {
                *place = *byte;
            }
            self.length += 1;
            self.seen = match END.get(self.seen) {
                Some(next) if next == byte => self.seen + 1,
                // The first byte of the end may come again.
                _ => usize::from(Some(byte) == END.first()),
            };
            if self.seen == END.len() || self.length == LONGEST_HEAD {
                return Some(if self.start == HEAD { Asked::Head } else { Asked::Page });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is asked by `head`, whose bytes come one by one, and how many were read.
    fn asked(head: &[u8]) -> Option<(Asked, usize)> {
        let mut reading = Reading::default();
        let mut bytes = head.iter().enumerate();
        bytes.find_map(|(position, byte)| Some((reading.read(&[*byte])?, position + 1)))
    }

    #[test]
    fn net_4_7_every_head_asks_for_the_page_and_only_its_end_is_looked_for() {
        for head in [
            "GET / HTTP/1.1\r\nHost: tejidos.local\r\n\r\n",
            "POST /../../etc/passwd HTTP/9\r\n\r\n",
            "\r\n\r\n",
            "HEADER / HTTP/1.1\r\n\r\n",
            "x\r\r\n\r\n",
        ] {
            assert_eq!(asked(head.as_bytes()), Some((Asked::Page, head.len())), "{head:?}");
            let mut whole = Reading::default();
            assert_eq!(whole.read(head.as_bytes()), Some(Asked::Page));
        }
        let head = "HEAD /x HTTP/1.1\r\n\r\n";
        assert_eq!(asked(head.as_bytes()), Some((Asked::Head, head.len())));
    }

    #[test]
    fn net_4_7_a_head_without_an_end_is_read_to_its_limit_and_no_more() {
        assert_eq!(asked(&[b'a'; LONGEST_HEAD - 1]), None);
        assert_eq!(asked(&[b'a'; 3 * LONGEST_HEAD]), Some((Asked::Page, LONGEST_HEAD)));
        assert_eq!(asked(b"GET / HTTP/1.1\r\n\n\r\n"), None);
    }
}
