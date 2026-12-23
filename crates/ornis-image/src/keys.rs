//! The keys of the documents of an image: each one given once in its object, and none that
//! differs only in letter case from one that the format defines there, because some readers take
//! the one for the other (DLV-3.8).

use crate::error::ImageError;
use serde_json::Value;
use std::collections::BTreeSet;

/// The byte order mark of UTF-8.
const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

/// What the format defines at one place of a document.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    /// A value of any form; its keys are of the author of the image, or of no format known here.
    Free,
    /// An object with these keys.
    Object(&'static [(&'static str, Shape)]),
    /// A list of values of one shape.
    List(&'static Shape),
}

use Shape::{Free, List, Object};

const PLATFORM: Shape = Object(&[
    ("architecture", Free),
    ("os", Free),
    ("os.version", Free),
    ("os.features", Free),
    ("variant", Free),
]);

const DESCRIPTOR: Shape = Object(&[
    ("mediaType", Free),
    ("digest", Free),
    ("size", Free),
    ("urls", Free),
    ("annotations", Free),
    ("data", Free),
    ("artifactType", Free),
    ("platform", PLATFORM),
]);

/// The index of an image layout.
pub(crate) const INDEX: Shape = Object(&[
    ("schemaVersion", Free),
    ("mediaType", Free),
    ("artifactType", Free),
    ("manifests", List(&DESCRIPTOR)),
    ("subject", DESCRIPTOR),
    ("annotations", Free),
]);

/// The manifest of an image.
pub(crate) const MANIFEST: Shape = Object(&[
    ("schemaVersion", Free),
    ("mediaType", Free),
    ("artifactType", Free),
    ("config", DESCRIPTOR),
    ("layers", List(&DESCRIPTOR)),
    ("subject", DESCRIPTOR),
    ("annotations", Free),
]);

const HEALTH_CHECK: Shape = Object(&[
    ("Test", Free),
    ("Interval", Free),
    ("Timeout", Free),
    ("StartPeriod", Free),
    ("StartInterval", Free),
    ("Retries", Free),
]);

const RUN: Shape = Object(&[
    ("User", Free),
    ("ExposedPorts", Free),
    ("Env", Free),
    ("Entrypoint", Free),
    ("Cmd", Free),
    ("Volumes", Free),
    ("WorkingDir", Free),
    ("Labels", Free),
    ("StopSignal", Free),
    ("ArgsEscaped", Free),
    ("Memory", Free),
    ("MemorySwap", Free),
    ("CpuShares", Free),
    ("Healthcheck", HEALTH_CHECK),
]);

const HISTORY: Shape = Object(&[
    ("created", Free),
    ("author", Free),
    ("created_by", Free),
    ("comment", Free),
    ("empty_layer", Free),
]);

/// The configuration of an image.
pub(crate) const CONFIGURATION: Shape = Object(&[
    ("created", Free),
    ("author", Free),
    ("architecture", Free),
    ("os", Free),
    ("os.version", Free),
    ("os.features", Free),
    ("variant", Free),
    ("config", RUN),
    ("rootfs", Object(&[("type", Free), ("diff_ids", Free)])),
    ("history", List(&HISTORY)),
]);

/// Checks the form of a document and every key of it, in this shape.
pub(crate) fn check(document: &[u8], shape: Shape) -> Result<(), ImageError> {
    if document.starts_with(BYTE_ORDER_MARK) {
        return Err(ImageError::Document);
    }
    // The reader below follows the form of a document that is known to be JSON.
    let mut values = serde_json::Deserializer::from_slice(document).into_iter::<Value>();
    match values.next() {
        Some(Ok(_)) => {}
        Some(Err(_)) | None => return Err(ImageError::Invalid),
    }
    let after = document.get(values.byte_offset()..).unwrap_or_default();
    if after.iter().any(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r')) {
        return Err(ImageError::Document);
    }
    Reader { rest: document }.value(shape)
}

/// The text without the difference between upper and lower case.
fn folded(text: &str) -> String {
    text.chars()
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}

/// What the format defines for a key; an error for one that only looks like a key it defines.
fn shape_of(defined: &'static [(&'static str, Shape)], key: &str) -> Result<Shape, ImageError> {
    if let Some((_, shape)) = defined.iter().find(|(name, _)| *name == key) {
        return Ok(*shape);
    }
    let folded_key = folded(key);
    if defined.iter().any(|(name, _)| folded(name) == folded_key) {
        return Err(ImageError::AmbiguousKey);
    }
    Ok(Free)
}

/// A reader of the keys of a JSON text.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// The next byte that is not a space.
    fn peek(&mut self) -> Option<u8> {
        self.rest = self.rest.trim_ascii_start();
        self.rest.first().copied()
    }

    /// Takes this many bytes.
    fn take(&mut self, length: usize) -> &'a [u8] {
        let (taken, rest) = self.rest.split_at(length.min(self.rest.len()));
        self.rest = rest;
        taken
    }

    /// Takes the next byte when it is this one.
    fn takes(&mut self, byte: u8) -> bool {
        let is_next = self.peek() == Some(byte);
        if is_next {
            self.take(1);
        }
        is_next
    }

    /// Takes a string, with its quotes.
    fn string(&mut self) -> &'a [u8] {
        let mut escaped = true;
        let end = self.rest.iter().position(|byte| {
            let ends = *byte == b'"' && !escaped;
            escaped = *byte == b'\\' && !escaped;
            ends
        });
        self.take(end.map_or(self.rest.len(), |end| end.saturating_add(1)))
    }

    fn value(&mut self, shape: Shape) -> Result<(), ImageError> {
        match self.peek() {
            Some(b'{') => self.object(shape),
            Some(b'[') => self.list(shape),
            Some(b'"') => {
                self.string();
                Ok(())
            }
            _ => {
                let ends = |byte: &u8| matches!(byte, b',' | b']' | b'}');
                let end = self.rest.iter().position(ends).unwrap_or(self.rest.len());
                self.take(end);
                Ok(())
            }
        }
    }

    fn list(&mut self, shape: Shape) -> Result<(), ImageError> {
        let shape = if let List(shape) = shape { *shape } else { Free };
        self.take(1);
        while !self.takes(b']') {
            self.value(shape)?;
            self.takes(b',');
        }
        Ok(())
    }

    fn object(&mut self, shape: Shape) -> Result<(), ImageError> {
        let defined = if let Object(defined) = shape { defined } else { &[] };
        let mut seen = BTreeSet::new();
        self.take(1);
        while !self.takes(b'}') {
            self.peek();
            let key: String = serde_json::from_slice(self.string()).map_err(|_| ImageError::Invalid)?;
            let shape = shape_of(defined, &key)?;
            if !seen.insert(key) {
                return Err(ImageError::AmbiguousKey);
            }
            self.takes(b':');
            self.value(shape)?;
            self.takes(b',');
        }
        Ok(())
    }
}
