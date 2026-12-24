//! A certificate inside a text where others are too.

const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const END: &str = "-----END CERTIFICATE-----";

/// The bytes of the certificate `pem` in base 64, without its first and its last line nor any space.
pub(crate) fn body(pem: &str) -> String {
    let lines = pem.lines().filter(|line| !line.starts_with("-----"));
    lines
        .flat_map(str::chars)
        .filter(|letter| !letter.is_whitespace())
        .collect()
}

/// The first certificate of `text` that has the bytes `body`: where it begins and ends.
fn find(text: &str, body: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(begin) = text.get(from..)?.find(BEGIN).map(|begin| from + begin) {
        let end = begin + text.get(begin..)?.find(END)? + END.len();
        if self::body(text.get(begin..end)?) == body {
            return Some((begin, end));
        }
        from = end;
    }
    None
}

/// Whether `text` has the certificate `pem`.
pub(crate) fn has(text: &str, pem: &str) -> bool {
    let body = body(pem);
    !body.is_empty() && find(text, &body).is_some()
}

/// `text` without the certificate `pem`, however often it is there; `None` when it is not.
pub(crate) fn without(text: &str, pem: &str) -> Option<String> {
    let body = body(pem);
    let mut left = text.to_owned();
    while let Some((begin, end)) = find(&left, &body) {
        let end = end + left.get(end..)?.strip_prefix('\n').map_or(0, |_| 1);
        left.replace_range(begin..end, "");
    }
    (left != text).then_some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_5_8_a_certificate_is_found_and_removed_among_others_however_it_is_written() {
        let of = |body: &str| format!("{BEGIN}\n{body}\n{END}\n");
        let (own, other) = (of("QUJD\nREVG"), of("R0hJ"));
        let text = format!("# mine\n{other}{}{other}", of("QUJDREVG").replace('\n', "\r\n"));
        assert!(has(&text, &own) && !has(&other, &own) && !has(&own, "") && !has("", &own));
        let left = without(&text, &own).unwrap_or_default();
        assert!(left.starts_with(&format!("# mine\n{other}")) && left.ends_with(&other) && !has(&left, &own));
        assert_eq!(without(&other, &own), None);
        assert_eq!(without(&format!("{BEGIN}\nQUJD"), &own), None, "one that does not end");
    }
}
