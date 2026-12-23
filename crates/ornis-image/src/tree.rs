//! The part of the tree of an image that leads to its program (DLV-3.7): what each folder of the
//! path of the program, and the program itself, is once every layer is applied in order.

use crate::path::{Meeting, ProgramPath};
use ornis_release_files::Sha256;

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

/// What one layer does to the parts of the path of the program.
#[derive(Debug)]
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
            parts: vec![None; path.len()],
            hidden_from: path.len(),
        }
    }

    /// Applies the next entry of the layer, a node that meets the path of the program so.
    pub(crate) fn apply(&mut self, meeting: Meeting, node: Node) {
        match meeting {
            Meeting::Part(index) => self.place(index, node),
            Meeting::Whiteout(index) => self.hidden_from = self.hidden_from.min(index),
            Meeting::UnderProgram => self.place(self.parts.len().saturating_sub(1), Node::Directory),
        }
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
            parts: vec![None; path.len()],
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
