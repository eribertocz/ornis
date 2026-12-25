//! The user name that `ornis` makes from the name of a person (ACS-6.6): nobody writes one.

/// The most characters of the part that comes from the name.
const LONGEST: usize = 32;

/// The user name of `name` that is not in use: its letters and digits of ASCII in lower case, with `.`
/// between its words, and a number when `is_used` says that another person has it. A name in another
/// alphabet gives `person`.
pub fn user_name(name: &str, is_used: impl Fn(&str) -> bool) -> String {
    let words = name.split_whitespace().map(|word| {
        let letters = word.chars().filter_map(plain);
        letters.collect::<String>().to_ascii_lowercase()
    });
    let words: Vec<String> = words.filter(|word| !word.is_empty()).collect();
    let joined: String = words.join(".").chars().take(LONGEST).collect();
    let base = match joined.trim_matches('.') {
        "" => "person",
        base => base,
    };
    let numbered = (2_u64..).map(|number| format!("{base}.{number}"));
    let mut candidates = std::iter::once(base.to_owned()).chain(numbered);
    // The candidates never end.
    candidates.find(|candidate| !is_used(candidate)).unwrap_or_default()
}

/// `letter` without its accent, when it is a letter or a digit of ASCII then.
fn plain(letter: char) -> Option<char> {
    const ACCENTED: [(char, &str); 8] = [
        ('a', "áàâäãåÁÀÂÄÃÅ"),
        ('c', "çÇ"),
        ('e', "éèêëÉÈÊË"),
        ('i', "íìîïÍÌÎÏ"),
        ('n', "ñÑ"),
        ('o', "óòôöõøÓÒÔÖÕØ"),
        ('u', "úùûüÚÙÛÜ"),
        ('y', "ýÿÝ"),
    ];
    if letter.is_ascii_alphanumeric() {
        return Some(letter);
    }
    let found = ACCENTED.iter().find(|(_, accented)| accented.contains(letter));
    found.map(|(plain, _)| *plain)
}
