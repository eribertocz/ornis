//! What the tests of the program share.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test file: a failed expectation is a failed test"
)]

use ornis_practical_test::catalog::{Catalog, Language, Message};
use ornis_practical_test::output::Output;

/// The English catalog.
pub fn english() -> Catalog {
    Catalog::of(Language::English).expect("the English catalog")
}

/// An output that keeps every text, and renders them in English.
#[derive(Default)]
pub struct Recorder {
    pub messages: Vec<Message>,
}

impl Recorder {
    /// Every text, rendered in English.
    pub fn lines(&self) -> Vec<String> {
        let catalog = english();
        self.messages.iter().map(|message| catalog.render(message)).collect()
    }
}

impl Output for Recorder {
    fn line(&mut self, message: &Message) {
        self.messages.push(message.clone());
    }

    fn render(&self, message: &Message) -> String {
        english().render(message)
    }
}

/// A folder of its own for one test, removed when the test ends.
pub struct TemporaryFolder(std::path::PathBuf);

impl TemporaryFolder {
    /// A new, empty folder named after `name`.
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ornis-practical-test-{name}-{}", std::process::id()));
        let _removed = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    /// The folder.
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }

    /// Every file under the folder, with its bytes.
    pub fn files(&self) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut folders = vec![self.0.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("a readable folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let bytes = std::fs::read(&path).expect("a readable file");
                    found.push((path, bytes));
                }
            }
        }
        found.sort();
        found
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}
