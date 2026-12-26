//! The names that travel (BKP-2.7): a path that cannot exist on every platform makes the backup fail, and a restore
//! refuses it too.

use crate::BackupError;
use std::collections::HashSet;

/// The most bytes of one component of a path.
pub const COMPONENT_LIMIT: usize = 255;
/// The most bytes of a whole path.
pub const PATH_LIMIT: usize = 4096;

/// The names that Windows keeps for its devices, with any ending; `COM` and `LPT` are followed by a digit.
const DEVICES: [&str; 6] = ["AUX", "CON", "CONIN$", "CONOUT$", "NUL", "PRN"];
/// The digits after `COM` and `LPT`: Windows takes the superscripts for digits.
const DEVICE_DIGITS: &str = "123456789¹²³";

/// Whether Windows takes `component` for a device.
fn is_a_device(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or_default().trim_end_matches(' ');
    let stem = stem.to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|device| {
        let mut rest = stem.strip_prefix(device).unwrap_or_default().chars();
        rest.next().is_some_and(|digit| DEVICE_DIGITS.contains(digit)) && rest.next().is_none()
    });
    numbered || DEVICES.contains(&stem.as_str())
}

/// Whether `component` may be a name on every platform.
fn travels(component: &str) -> bool {
    let is_closed = |letter: char| letter.is_control() || r#"\:<>"|?*/"#.contains(letter);
    !component.is_empty()
        && component.len() <= COMPONENT_LIMIT
        && !component.ends_with(['.', ' '])
        && !component.contains(is_closed)
        && !is_a_device(component)
}

/// `component` as a platform that does not tell the case compares it: letter by letter, as NTFS does.
fn compared(component: &str) -> String {
    let upper = |letter: char| {
        let mut upper = letter.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(one), None) => one,
            _ => letter,
        }
    };
    component.chars().map(upper).collect()
}

/// One folder of the path that was given last.
#[derive(Debug, Default)]
struct Level {
    /// The names in it so far, as they are compared.
    known: HashSet<String>,
    /// The last of them, as it was written.
    last: String,
}

/// The names of one part, given one path after the other in the order of the backup, where everything of a folder comes
/// together: only the names of the folders of the last path are kept.
#[derive(Debug, Default)]
pub struct Names {
    levels: Vec<Level>,
}

impl Names {
    /// Take `path`, relative and with `/`: every component of it travels, and none differs from another of the same
    /// folder only in case.
    pub fn add(&mut self, path: &str) -> Result<(), BackupError> {
        let refused = || BackupError::Name(path.to_owned());
        if path.len() > PATH_LIMIT || !path.split('/').all(travels) {
            return Err(refused());
        }
        for (depth, component) in path.split('/').enumerate() {
            if self.levels.get(depth).is_some_and(|level| level.last == component) {
                continue;
            }
            // What was below is of another folder.
            self.levels.truncate(depth + 1);
            if self.levels.len() == depth {
                self.levels.push(Level::default());
            }
            let level = self.levels.last_mut().ok_or_else(refused)?;
            if !level.known.insert(compared(component)) {
                return Err(refused());
            }
            component.clone_into(&mut level.last);
        }
        Ok(())
    }
}
