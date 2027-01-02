//! What a person compares or points a camera at, as the document writes it.

use ornis_console::Refusal;
use qrcode::{Color, QrCode};

/// The digits of a fingerprint in each group.
const PAIR: usize = 2;

/// The QR code of `text`, without its margin: one row of `1`, dark, and `0` for each of its rows. It is made for one answer, and
/// kept nowhere (ACS-6.2).
pub(super) fn code(text: &str) -> Result<Vec<String>, Refusal> {
    let code = QrCode::new(text.as_bytes()).map_err(|_| Refusal::failed())?;
    let row = |row: &[Color]| {
        row.iter()
            .map(|one| if *one == Color::Dark { '1' } else { '0' })
            .collect()
    };
    Ok(code.to_colors().chunks(code.width()).map(row).collect())
}

/// The digest `digits`, in hexadecimal digits alone, as pairs of capitals separated by colons (NET-2.4).
pub(super) fn colons(digits: &str) -> String {
    let digits = digits.to_ascii_uppercase();
    let pairs = digits.as_bytes().chunks(PAIR).map(String::from_utf8_lossy);
    pairs.collect::<Vec<_>>().join(":")
}

/// The same digest as a program writes it.
pub(super) fn digits(colons: &str) -> String {
    colons.replace(':', "").to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{code, colons, digits};

    #[test]
    fn net_2_4_a_code_is_a_square_with_its_three_corners_and_without_a_margin() {
        let rows = code("http://tejidos.local/root").unwrap_or_default();
        assert!((21..=177).contains(&rows.len()) && rows.iter().all(|row| row.len() == rows.len()));
        let (first, last) = (
            rows.first().cloned().unwrap_or_default(),
            rows.last().cloned().unwrap_or_default(),
        );
        assert!(first.starts_with("11111110") && first.ends_with("01111111") && last.starts_with("11111110"));
    }

    #[test]
    fn net_2_4_a_fingerprint_is_pairs_of_capitals() {
        assert_eq!(colons("ab01ff"), "AB:01:FF");
        assert_eq!(digits("AB:01:FF"), "ab01ff");
    }
}
