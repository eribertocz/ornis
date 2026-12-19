//! A writer of indented JSON text for the report: two spaces per level, `": "` after a key,
//! non-ASCII characters as they are, and one final newline. It cannot fail, so the report has
//! no error to give.

/// The state of one open object or array: whether it already holds an element.
struct Level {
    has_elements: bool,
}

/// Builds the JSON text of the report, one call per key, value and container.
pub(crate) struct JsonWriter {
    text: String,
    levels: Vec<Level>,
    after_key: bool,
}

impl JsonWriter {
    /// An empty text.
    pub(crate) fn new() -> Self {
        Self {
            text: String::new(),
            levels: Vec::new(),
            after_key: false,
        }
    }

    /// Opens an object.
    pub(crate) fn begin_object(&mut self) {
        self.begin_value();
        self.text.push('{');
        self.levels.push(Level { has_elements: false });
    }

    /// Closes the open object.
    pub(crate) fn end_object(&mut self) {
        self.end_container('}');
    }

    /// Opens an array.
    pub(crate) fn begin_array(&mut self) {
        self.begin_value();
        self.text.push('[');
        self.levels.push(Level { has_elements: false });
    }

    /// Closes the open array.
    pub(crate) fn end_array(&mut self) {
        self.end_container(']');
    }

    /// Writes the key of the next value of the open object.
    pub(crate) fn key(&mut self, key: &str) {
        self.begin_value();
        push_string(&mut self.text, key);
        self.text.push_str(": ");
        self.after_key = true;
    }

    /// Writes a string value.
    pub(crate) fn string(&mut self, value: &str) {
        self.begin_value();
        push_string(&mut self.text, value);
    }

    /// Writes a string value, or `null` when there is none.
    pub(crate) fn optional_string(&mut self, value: Option<&str>) {
        match value {
            Some(value) => self.string(value),
            None => {
                self.begin_value();
                self.text.push_str("null");
            }
        }
    }

    /// The text, with its final newline.
    pub(crate) fn finish(mut self) -> String {
        self.text.push('\n');
        self.text
    }

    fn begin_value(&mut self) {
        if self.after_key {
            self.after_key = false;
            return;
        }
        let depth = self.levels.len();
        if let Some(level) = self.levels.last_mut() {
            if level.has_elements {
                self.text.push(',');
            }
            level.has_elements = true;
            push_line(&mut self.text, depth);
        }
    }

    fn end_container(&mut self, closing: char) {
        if let Some(level) = self.levels.pop()
            && level.has_elements
        {
            push_line(&mut self.text, self.levels.len());
        }
        self.text.push(closing);
    }
}

fn push_line(text: &mut String, depth: usize) {
    text.push('\n');
    for _ in 0..depth {
        text.push_str("  ");
    }
}

/// A JSON string: `"` and `\` escaped, control characters as `\b`, `\f`, `\n`, `\r`, `\t` or
/// `\u00XX` with lowercase hexadecimal digits, every other character as it is.
fn push_string(text: &mut String, value: &str) {
    text.push('"');
    for character in value.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\u{8}' => text.push_str("\\b"),
            '\u{c}' => text.push_str("\\f"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                text.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => text.push(other),
        }
    }
    text.push('"');
}
