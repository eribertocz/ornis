//! A letter as it travels (RFC 5322, RFC 2045, RFC 2047): five headers and a text in base64, so that nothing in a name,
//! a subject or a text can begin a header or end the message.

use ornis_clock::instant;
use ornis_notices::Letter;
use std::time::SystemTime;

/// The letters of base64 (RFC 4648).
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// The most characters of a line of base64 (RFC 2045, 6.8).
const LINE: usize = 76;
/// The most bytes of one encoded word: with what goes around, less than the 75 characters of RFC 2047.
const WORD: usize = 42;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let number = (0..3).fold(0, |number, place| {
            number << 8 | u32::from(group.get(place).copied().unwrap_or(0))
        });
        for place in 0..4 {
            let index = (number >> (18 - 6 * place)) as usize & 63;
            text.push(if place <= group.len() {
                char::from(ALPHABET[index])
            } else {
                '='
            });
        }
    }
    text
}

/// `text` as encoded words of a header, each with whole characters.
fn words(text: &str) -> String {
    let mut words = vec![String::new()];
    for letter in text.chars() {
        let is_full = words.last().is_some_and(|word| word.len() + letter.len_utf8() > WORD);
        if is_full {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push(letter);
        }
    }
    let words = words
        .iter()
        .map(|word| format!("=?utf-8?B?{}?=", base64(word.as_bytes())));
    words.collect::<Vec<_>>().join("\r\n ")
}

/// `now` as a mail writes it: `25 Dec 2026 10:00:00 +0000`.
fn date(now: SystemTime) -> String {
    let written = instant::written(now);
    let (day, time) = written.split_once('T').unwrap_or_default();
    let mut parts = day.split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    let month = month.and_then(|month| MONTHS.get(month.parse::<usize>().ok()?.checked_sub(1)?));
    let time = time.get(..8).unwrap_or_default();
    format!(
        "{} {} {} {time} +0000",
        day.unwrap_or_default(),
        month.unwrap_or(&"Jan"),
        year.unwrap_or_default()
    )
}

/// The bytes of `letter` from the address `from` to the address `to`, written at `now`.
pub(crate) fn formatted(from: &str, to: &str, letter: &Letter, now: SystemTime) -> Vec<u8> {
    let body = base64(letter.text.as_bytes());
    let lines: Vec<&str> = (0..body.len())
        .step_by(LINE)
        .filter_map(|start| body.get(start..body.len().min(start + LINE)))
        .collect();
    let (subject, date, lines) = (words(&letter.subject), date(now), lines.join("\r\n"));
    let text = format!(
        "Date: {date}\r\nFrom: <{from}>\r\nTo: <{to}>\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{lines}\r\n"
    );
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn acs_6_2_base64_is_that_of_rfc_4648() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
    }

    #[test]
    fn acs_6_2_no_line_of_a_letter_is_long_nor_of_another_header() {
        let letter = Letter {
            subject: "Invitaci\u{f3}n \u{1f511}\r\nBcc: other@example.com ".repeat(20),
            text: "L\u{ed}nea.\r\n.\r\n".repeat(200),
        };
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let written = formatted("a@example.com", "b@example.com", &letter, now);
        let text = String::from_utf8(written).expect("only ASCII");
        assert!(text.is_ascii() && text.split("\r\n").all(|line| line.len() <= 78 && line != "."));
        let (head, _) = text.split_once("\r\n\r\n").expect("a head and a text");
        let names: Vec<&str> = head
            .split("\r\n")
            .filter(|line| !line.starts_with(' '))
            .filter_map(|line| line.split(':').next())
            .collect();
        let expected = [
            "Date",
            "From",
            "To",
            "Subject",
            "MIME-Version",
            "Content-Type",
            "Content-Transfer-Encoding",
        ];
        assert_eq!(names, expected);
        assert!(head.starts_with("Date: 15 Jan 2027 08:00:00 +0000\r\n"), "{head}");
    }
}
