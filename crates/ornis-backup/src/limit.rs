//! How much a manifest may hold (BKP-2.10). The writer counts it exactly before it takes each file. Who only finds files
//! counts the least that each would take: what passes the limit so passes it in every manifest.

use serde::Serialize;

/// The most bytes of a manifest: that of some 600 000 files with short names.
pub const MANIFEST_LIMIT: u64 = 64 << 20;
/// What an entry takes besides its path, at the least: the names of its members, its checksum and its comma.
const LEAST_OF_A_FILE: u64 = 98;
/// What a part takes besides its name, at the least.
const LEAST_OF_A_PART: u64 = 48;

/// The room that is left in a manifest.
#[derive(Clone, Copy, Debug)]
pub struct ManifestRoom(u64);

impl Default for ManifestRoom {
    fn default() -> Self {
        Self(MANIFEST_LIMIT)
    }
}

impl ManifestRoom {
    fn take(&mut self, bytes: u64) -> bool {
        let left = self.0.checked_sub(bytes);
        self.0 = left.unwrap_or_default();
        left.is_some()
    }

    /// Take the room of a file or of an empty folder with this `path`, whatever is in it. Whether there was any.
    pub fn take_path(&mut self, path: &str) -> bool {
        self.take(LEAST_OF_A_FILE + path.len() as u64)
    }

    /// The same of a part with this `name`.
    pub(crate) fn take_part(&mut self, name: &str) -> bool {
        self.take(LEAST_OF_A_PART + name.len() as u64)
    }

    /// Take exactly what `value` takes, with its comma.
    pub(crate) fn take_exactly(&mut self, value: &impl Serialize) -> bool {
        let mut counted = Counted(1);
        serde_json::to_writer(&mut counted, value).is_ok() && self.take(counted.0)
    }
}

/// How many bytes were written, which go nowhere.
struct Counted(u64);

impl std::io::Write for Counted {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{FileEntry, Method, Part};
    use ornis_findings::Version;
    use ornis_release_files::Sha256;

    /// What `take` takes of the whole room.
    fn taken(take: impl FnOnce(&mut ManifestRoom) -> bool) -> u64 {
        let mut room = ManifestRoom::default();
        assert!(take(&mut room));
        MANIFEST_LIMIT - room.0
    }

    #[test]
    fn bkp_2_10_the_least_of_a_file_and_of_a_part_is_never_more_than_what_they_take() {
        let file = FileEntry {
            path: "a".into(),
            bytes: 0,
            sha256: Sha256::of(&[]),
        };
        let exact = taken(|room| room.take_exactly(&file));
        assert_eq!(exact, serde_json::to_vec(&file).map_or(0, |json| json.len() as u64 + 1));
        assert_eq!(taken(|room| room.take_path("a")), exact);
        let part = Version::parse("1.0.0").map(|version| Part {
            name: "a".into(),
            version,
            method: Method::None,
            files: Vec::new(),
        });
        assert!(
            part.is_some_and(|part| { taken(|room| room.take_part("a")) <= taken(|room| room.take_exactly(&part)) })
        );
        let mut room = ManifestRoom(98);
        assert!(
            !room.take_path("a") && !room.take_path(""),
            "a room that was passed is over"
        );
    }
}
