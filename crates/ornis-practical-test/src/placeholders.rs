//! The `{name}` placeholders of the catalog and of the pinned file.

/// `text` with every placeholder `{name}` for which `value` gives a value filled; any other
/// brace is kept. A value is never read for placeholders itself.
pub fn fill(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after
            .find('}')
            .and_then(|end| value(&after[..end]).map(|found| (found, end)))
        {
            Some((found, end)) => {
                filled.push_str(&found);
                rest = &after[end + 1..];
            }
            None => {
                filled.push('{');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}
