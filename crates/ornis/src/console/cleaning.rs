//! What leaves the computer in a diagnostic report (ADM-2.4): of each line, only what no person, no place and no secret is in.
//! What may be one is taken away: a report that says less is asked again, and one that says too much cannot be.

use std::net::{IpAddr, SocketAddr};

/// What stands in the place of what was taken away.
pub(crate) const REMOVED: &str = "[removed]";
/// The letters of a word that is long enough to be a secret: a code of 128 bits has 22 in base64.
const LONG: usize = 16;
/// The groups in a row that are a key as a sheet writes it.
const GROUPS: usize = 4;
/// The letters of a name that is taken away also inside of a longer word. A shorter one is in many words that are nobody's name.
const LONG_NAME: usize = 5;
/// The most letters of a line.
const LONGEST_LINE: usize = 2_000;

/// Takes away what must not leave: the words of this installation, and everything that looks like a secret or an address.
pub struct Cleaner {
    /// The names of the persons and of the installation, in lower case, the longest first.
    names: Vec<String>,
}

/// Whether `letter` may be inside of a word that is looked at whole.
fn is_of_a_word(letter: char) -> bool {
    letter.is_alphanumeric() || "-_.+/=:@%#?&~[]\\$!*,;".contains(letter)
}

fn is_edge(letter: char) -> bool {
    ".,;:!?()[]".contains(letter)
}

/// Whether `word` looks like a token, a key or an identifier of somebody: long, and not a word that a person writes.
fn is_token(word: &str) -> bool {
    let run = word.split(|letter: char| !letter.is_ascii_alphanumeric() && !"-_+=".contains(letter));
    let looks_drawn = |part: &str| {
        let has = |is: fn(&char) -> bool| part.chars().any(|letter| is(&letter));
        let has_digit = has(char::is_ascii_digit);
        let is_mixed = has(char::is_ascii_uppercase) && has(char::is_ascii_lowercase);
        let capitals = part.chars().filter(char::is_ascii_uppercase).count();
        part.len() >= LONG && (has_digit || (is_mixed && capitals > 2) || capitals == part.len())
    };
    run.into_iter().any(looks_drawn)
}

/// Whether `word` is an address of a network, with a port or without one.
fn is_address(word: &str) -> bool {
    // Of `[2001:db8::7]:443` the first bracket may be gone by now: it is an edge of the word.
    let plain = word.trim_start_matches('[').split(']').next().unwrap_or_default();
    let network = plain.split_once('/').map_or(plain, |(address, _)| address);
    let network = network.split_once('%').map_or(network, |(address, _)| address);
    network.parse::<IpAddr>().is_ok() || word.parse::<SocketAddr>().is_ok()
}

/// Whether `word` has, between other signs, what is an address of a network by itself. A path of code, as `std::io`, has none: its
/// letters go on.
fn has_address_inside(word: &str) -> bool {
    let is_of_one = |letter: char| letter.is_ascii_hexdigit() || letter == ':' || letter == '.';
    let mut pieces = word.split(|letter: char| !is_of_one(letter) && !letter.is_ascii_alphanumeric());
    pieces.any(|piece| {
        let ends = [piece, piece.trim_matches('.'), piece.trim_end_matches(':')];
        ends.into_iter().any(is_address)
    })
}

/// Whether a part of `word`, as in `peer=192.0.2.7:443`, is an address of a network.
fn has_address(word: &str) -> bool {
    let parts = || {
        word.split(['=', ',', ';', '(', ')', '@', '/'])
            .map(|part| part.trim_matches(is_edge_of_address))
    };
    is_address(word) || parts().any(is_address) || word.split_once("://").is_some_and(|(_, rest)| parts_of(rest))
}

fn parts_of(rest: &str) -> bool {
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    is_address(host)
}

fn is_edge_of_address(letter: char) -> bool {
    ".,;!?".contains(letter)
}

/// What stays of `word`, one without spaces.
fn cleaned_word(word: &str) -> String {
    let start = word.len() - word.trim_start_matches(is_edge).len();
    let end = word.trim_end_matches(is_edge).len().max(start);
    let inside = &word[start..end];
    if inside.contains('@') || has_address(inside) || has_address_inside(word) {
        return format!("{}{REMOVED}{}", &word[..start], &word[end..]);
    }
    if let Some(cut) = inside.find(['?', '#']) {
        // The query and the fragment of an address: a one-time link is in the second.
        let before = cleaned_word(&inside[..cut]);
        return format!("{}{before}{REMOVED}{}", &word[..start], &word[end..]);
    }
    if is_token(inside) {
        return format!("{}{REMOVED}{}", &word[..start], &word[end..]);
    }
    word.to_owned()
}

impl Cleaner {
    /// One that also takes away `names`, each whole and each of its words with three letters or more.
    pub fn new(names: impl IntoIterator<Item = String>) -> Self {
        let mut all: Vec<String> = Vec::new();
        for name in names {
            let name = name.trim().to_lowercase();
            let words = name.split_whitespace().filter(|word| word.chars().count() > 2);
            all.extend(words.map(str::to_owned));
            all.push(name);
        }
        all.retain(|name| !name.is_empty());
        all.sort_by_key(|name| std::cmp::Reverse(name.len()));
        all.dedup();
        Self { names: all }
    }

    /// What stays of `line`.
    pub fn clean(&self, line: &str) -> String {
        let line: String = line
            .chars()
            .map(|letter| if letter.is_control() { ' ' } else { letter })
            .take(LONGEST_LINE)
            .collect();
        let line = without_quoted(&line);
        let line = self.without_names(&line);
        let line = without_folders_of_persons(&line);
        let mut cleaned = Vec::new();
        for word in line.split(' ') {
            cleaned.push(split_words(word));
        }
        without_groups(&cleaned.join(" "))
    }

    /// `line` without the names.
    fn without_names(&self, line: &str) -> String {
        let mut line = line.to_owned();
        for name in &self.names {
            let mut from = 0;
            while let Some((start, end)) = find_word(&line, name, from) {
                line.replace_range(start..end, REMOVED);
                from = start + REMOVED.len();
            }
        }
        line
    }
}

/// Where `name`, in lower case, is a whole word of `line`, or a part of one when it is long, from the byte `from` on, whatever the size of its letters.
fn find_word(line: &str, name: &str, from: usize) -> Option<(usize, usize)> {
    let rest = line.get(from..)?;
    let is_long = name.chars().count() >= LONG_NAME;
    let mut before: Option<char> = line.get(..from).and_then(|before| before.chars().last());
    for (place, letter) in rest.char_indices() {
        let is_start = is_long || before.is_none_or(|before| !before.is_alphanumeric());
        before = Some(letter);
        if !is_start {
            continue;
        }
        let mut wanted = name.chars();
        let mut end = place;
        for (within, letter) in rest[place..].char_indices() {
            if wanted.as_str().is_empty() {
                break;
            }
            if !letter.to_lowercase().all(|letter| wanted.next() == Some(letter)) {
                end = place;
                break;
            }
            end = place + within + letter.len_utf8();
        }
        let is_whole = is_long || !rest[end..].chars().next().is_some_and(char::is_alphanumeric);
        if end > place && wanted.as_str().is_empty() && is_whole {
            return Some((from + place, from + end));
        }
    }
    None
}

/// `line` without what is between double quotes: what a program quotes is a value.
fn without_quoted(line: &str) -> String {
    let parts: Vec<&str> = line.split('"').collect();
    let is_closed = parts.len() % 2 == 1;
    let last = parts.len() - 1;
    let keep = |(place, part): (usize, &&str)| {
        // One that is never closed goes to the end of the line.
        let is_inside = place % 2 == 1 || (!is_closed && place == last);
        if is_inside {
            REMOVED.to_owned()
        } else {
            (*part).to_owned()
        }
    };
    parts.iter().enumerate().map(keep).collect()
}

/// `line` without the name of the folder of a person of this computer.
fn without_folders_of_persons(line: &str) -> String {
    let mut line = line.to_owned();
    for home in ["/home/", "/Users/", "\\Users\\"] {
        let mut from = 0;
        while let Some(found) = line.get(from..).and_then(|rest| rest.find(home)) {
            let start = from + found + home.len();
            let end = line[start..].find(['/', '\\']).map_or(line.len(), |end| start + end);
            line.replace_range(start..end, REMOVED);
            from = start + REMOVED.len();
        }
    }
    line
}

/// `text` without what may not stay of each of its words, what separates them kept.
fn split_words(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut word = String::new();
    for letter in text.chars() {
        if is_of_a_word(letter) {
            word.push(letter);
        } else {
            cleaned.push_str(&cleaned_word(&std::mem::take(&mut word)));
            cleaned.push(letter);
        }
    }
    cleaned.push_str(&cleaned_word(&word));
    cleaned
}

/// `line` without the groups of four capitals or digits in a row, as those of a recovery key on its sheet.
fn without_groups(line: &str) -> String {
    let is_group = |word: &str| {
        word.len() == 4
            && word
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    };
    let mut kept: Vec<&str> = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    for word in line.split(' ').chain([""]) {
        if is_group(word) {
            run.push(word);
            continue;
        }
        if run.len() >= GROUPS {
            kept.push(REMOVED);
            run.clear();
        }
        kept.append(&mut run);
        kept.push(word);
    }
    kept.pop();
    kept.join(" ")
}

#[cfg(test)]
mod tests {
    use super::Cleaner;

    #[test]
    fn adm_2_4_what_a_report_may_say_stays() {
        let cleaner = Cleaner::new(["Ana Paz".to_owned()]);
        for line in [
            "the task ended: finished",
            "step copy of the task: apply",
            "the service ornis-accipiter-backup is held and did not start",
            "GET /readyz 200 in 12 ms",
            "configuration/ceyx/ceyx.toml: 3 keys, 0 problems",
            "2026-12-26T07:30:00Z analysis began (paz)",
            "std::io::Error at ornis::backup::copy, 12:30",
        ] {
            let expected = line.replace("(paz)", "([removed])");
            assert_eq!(cleaner.clean(line), expected);
        }
    }

    #[test]
    fn adm_2_4_the_names_of_persons_go_in_any_size_and_only_whole() {
        let cleaner = Cleaner::new(["Íñigo de Ñandú".to_owned(), "ana".to_owned()]);
        assert_eq!(
            cleaner.clean("ÍÑIGO DE ÑANDÚ and ñandú, ANA: analysis"),
            "[removed] and [removed], [removed]: analysis"
        );
    }

    /// What the fuzz target found: an address beside other signs, and a name inside a longer word.
    #[test]
    fn adm_2_4_an_address_and_a_long_name_go_wherever_they_are() {
        let cleaner = Cleaner::new(["tejidos".to_owned()]);
        for line in [
            "401:db8::",
            "x[80::\u{fffd}1%",
            "keytejidosAA0",
            "[2001:db8::7]:8443",
            "(192.0.2.7)",
        ] {
            let cleaned = cleaner.clean(line);
            assert!(
                cleaned.contains("[removed]")
                    && !cleaned.contains("0:")
                    && !cleaned.contains("401")
                    && !cleaned.contains("tejidos"),
                "{cleaned}"
            );
            assert!(!cleaned.contains("192."), "{cleaned}");
        }
    }
}
