//! The paths of the entries of a layer, and how they meet the path of the program (DLV-3.7).

/// The prefix of a whiteout file of the OCI layer format.
const WHITEOUT: &[u8] = b".wh.";
/// The name of the opaque whiteout of a directory.
const OPAQUE: &[u8] = b".wh..wh..opq";

/// What the name of an entry says it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Name<'a> {
    /// It is put at its path.
    Put,
    /// It removes this name of its folder from the layers below.
    Whiteout(&'a [u8]),
    /// It removes the content of its folder from the layers below.
    Opaque,
}

impl<'a> Name<'a> {
    /// What a name says; `None` for a whiteout that hides nothing that can be named, or another
    /// whiteout (DLV-3.8).
    pub(crate) fn of(name: &'a [u8]) -> Option<Self> {
        if name == OPAQUE {
            return Some(Self::Opaque);
        }
        let Some(removed) = name.strip_prefix(WHITEOUT) else {
            return Some(Self::Put);
        };
        let is_name = !matches!(removed, b"" | b"." | b"..") && !removed.starts_with(WHITEOUT);
        is_name.then_some(Self::Whiteout(removed))
    }
}

/// How the path of an entry meets the path of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meeting {
    /// The entry is the part of the path with this index.
    Part(usize),
    /// The entry removes, from the layers below, the part with this index and what is under it.
    Whiteout(usize),
    /// The entry is under the program, which is therefore a directory.
    UnderProgram,
}

/// The components of a path of a layer. Only `/` separates them, as in the container; empty and
/// `.` components are left out.
pub(crate) fn components(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    path.split(|byte| *byte == b'/')
        .filter(|component| !component.is_empty() && *component != b".")
}

/// The path of a name in a folder.
pub(crate) fn join(folder: &[u8], name: &[u8]) -> Vec<u8> {
    let mut path = folder.to_vec();
    if !path.is_empty() {
        path.push(b'/');
    }
    path.extend_from_slice(name);
    path
}

/// The path written with only its components, and split into its folder and its name; `None` for
/// the root.
pub(crate) fn split(path: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut parts: Vec<&[u8]> = components(path).collect();
    let name = parts.pop()?;
    Some((parts.join(&b'/'), name.to_vec()))
}

/// The path of the program: its folders, then its name.
pub(crate) struct ProgramPath<'a> {
    parts: Vec<&'a [u8]>,
}

impl<'a> ProgramPath<'a> {
    /// The parts of an absolute path such as `/usr/local/bin/accipiter`.
    pub(crate) fn new(path: &'a str) -> Self {
        let path = path.trim_start_matches('/').as_bytes();
        Self {
            parts: path.split(|byte| *byte == b'/').collect(),
        }
    }

    /// How many parts the path has.
    pub(crate) fn len(&self) -> usize {
        self.parts.len()
    }

    /// Whether this is the path of the program.
    pub(crate) fn is(&self, path: &[u8]) -> bool {
        components(path).eq(self.parts.iter().copied())
    }

    /// How an entry of this folder and this name meets the path.
    pub(crate) fn meeting(&self, folder: &[u8], name: Name<'_>, written: &[u8]) -> Option<Meeting> {
        let same = components(folder)
            .zip(&self.parts)
            .take_while(|(entry, part)| entry == *part)
            .count();
        if same < components(folder).count() {
            return (same == self.parts.len()).then_some(Meeting::UnderProgram);
        }
        let next = self.parts.get(same);
        match name {
            _ if next.is_none() => Some(Meeting::UnderProgram),
            Name::Opaque => Some(Meeting::Whiteout(same)),
            Name::Whiteout(removed) => (next == Some(&removed)).then_some(Meeting::Whiteout(same)),
            Name::Put => (next == Some(&written)).then_some(Meeting::Part(same)),
        }
    }
}
