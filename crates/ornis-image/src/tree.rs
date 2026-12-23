//! The part of the tree of an image that leads to its program (DLV-3.7): what each folder of the
//! path of the program, and the program itself, is once every layer is applied in order. No link
//! is followed: a path through a link is another path.

use ornis_release_files::Sha256;

/// The prefix of a whiteout file of the OCI layer format.
const WHITEOUT: &str = ".wh.";
/// The name of the opaque whiteout of a directory.
const OPAQUE: &str = ".wh..wh..opq";

/// What a layer, or the tree, holds at one part of the path of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    /// A directory.
    Directory,
    /// A regular file, with its SHA-256 when it is the program.
    File(Option<Sha256>),
    /// A link, a device or anything else.
    Other,
}

/// Whether a part is there and is not a directory.
fn is_not_directory(part: Option<Node>) -> bool {
    part.is_some_and(|node| node != Node::Directory)
}

/// How the path of an entry meets the path of the program.
enum Meeting {
    /// The entry is the part of the path with this index.
    Part(usize),
    /// The entry removes, from the layers below, the part with this index and what is under it.
    Whiteout(usize),
    /// The entry is under the program, which is therefore a directory.
    UnderProgram,
}

/// The components of the path of an entry of a layer. Only `/` separates them, as in the
/// container; empty and `.` components are left out.
fn components(path: &str) -> impl Iterator<Item = &str> {
    path.split('/')
        .filter(|component| !component.is_empty() && *component != ".")
}

/// The path of the program: its folders, then its name.
pub(crate) struct ProgramPath<'a> {
    parts: Vec<&'a str>,
}

impl<'a> ProgramPath<'a> {
    /// The parts of an absolute path such as `/usr/local/bin/accipiter`.
    pub(crate) fn new(path: &'a str) -> Self {
        Self {
            parts: path.trim_start_matches('/').split('/').collect(),
        }
    }

    fn meeting(&self, entry_path: &str) -> Option<Meeting> {
        let mut same = 0;
        let mut entry = components(entry_path).peekable();
        while entry
            .peek()
            .is_some_and(|component| self.parts.get(same) == Some(component))
        {
            entry.next();
            same += 1;
        }
        match (entry.next(), entry.next()) {
            (None, _) => same.checked_sub(1).map(Meeting::Part),
            (Some(OPAQUE), None) if same < self.parts.len() => Some(Meeting::Whiteout(same)),
            (Some(name), None) if self.is_whiteout_of(name, same) => Some(Meeting::Whiteout(same)),
            _ if same == self.parts.len() => Some(Meeting::UnderProgram),
            _ => None,
        }
    }

    fn is_whiteout_of(&self, name: &str, index: usize) -> bool {
        name.strip_prefix(WHITEOUT)
            .is_some_and(|removed| self.parts.get(index) == Some(&removed))
    }
}

/// What one layer does to the parts of the path of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayerChange {
    /// What the layer holds at each part.
    parts: Vec<Option<Node>>,
    /// The first part whose content in the layers below the layer hides.
    hidden_from: usize,
}

impl LayerChange {
    /// A layer that does nothing to the path.
    pub(crate) fn new(path: &ProgramPath<'_>) -> Self {
        Self {
            parts: vec![None; path.parts.len()],
            hidden_from: path.parts.len(),
        }
    }

    /// Applies the next entry of the layer. `node` tells what the entry is; it is called only
    /// for an entry at a part of the path, and told whether that part is the program.
    pub(crate) fn apply<E>(
        &mut self,
        path: &ProgramPath<'_>,
        entry_path: &str,
        node: impl FnOnce(bool) -> Result<Node, E>,
    ) -> Result<(), E> {
        let program = self.parts.len().saturating_sub(1);
        match path.meeting(entry_path) {
            Some(Meeting::Part(index)) => self.place(index, node(index == program)?),
            Some(Meeting::Whiteout(index)) => self.hidden_from = self.hidden_from.min(index),
            Some(Meeting::UnderProgram) => self.place(program, Node::Directory),
            None => {}
        }
        Ok(())
    }

    /// Puts a node at a part. A node that is not a directory leaves nothing under it, neither of
    /// this layer nor of those below; a directory that takes the place of one starts empty.
    fn place(&mut self, index: usize, node: Node) {
        let Some(part) = self.parts.get_mut(index) else { return };
        let emptied = node != Node::Directory || is_not_directory(*part);
        *part = Some(node);
        if emptied {
            self.parts.iter_mut().skip(index + 1).for_each(|part| *part = None);
            self.hidden_from = self.hidden_from.min(index + 1);
        }
    }
}

/// The parts of the path of the program in the tree that the layers applied so far give together.
#[derive(Clone, Debug)]
pub(crate) struct Tree {
    parts: Vec<Option<Node>>,
}

impl Tree {
    /// The tree of no layer.
    pub(crate) fn new(path: &ProgramPath<'_>) -> Self {
        Self {
            parts: vec![None; path.parts.len()],
        }
    }

    /// Applies the next layer. Its whiteouts hide only the layers below, whatever their place
    /// among its entries. A directory in the place of a link or a file starts empty.
    pub(crate) fn apply(&mut self, layer: &LayerChange) {
        let mut hidden_from = layer.hidden_from;
        for (index, (part, change)) in self.parts.iter_mut().zip(&layer.parts).enumerate() {
            if index >= hidden_from {
                *part = None;
            }
            if change.is_some() {
                if is_not_directory(*part) {
                    hidden_from = hidden_from.min(index + 1);
                }
                *part = *change;
            }
        }
    }

    /// The SHA-256 of the program, when it is a regular file and no part of its path is a link or
    /// anything else that is not a directory. A folder that no layer has an entry for is one.
    pub(crate) fn program(&self) -> Option<Sha256> {
        let (program, folders) = self.parts.split_last()?;
        let reachable = !folders.iter().copied().any(is_not_directory);
        match program {
            Some(Node::File(digest)) if reachable => *digest,
            _ => None,
        }
    }
}
