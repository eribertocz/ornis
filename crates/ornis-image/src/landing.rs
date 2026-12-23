//! The layers of an image applied in order, each entry where a container engine puts it
//! (DLV-3.7, DLV-3.8).

use crate::error::ImageError;
use crate::layers::{Content, LayerEntry};
use crate::links::Links;
use crate::path::{Name, ProgramPath, join, split};
use crate::tree::{LayerChange, Node, Tree};
use ornis_release_files::Sha256;

/// The image that the layers applied so far give together, as far as the program needs.
pub(crate) struct Image<'a> {
    program: &'a ProgramPath<'a>,
    tree: Tree,
    links: Links,
}

impl<'a> Image<'a> {
    /// The image of no layer.
    pub(crate) fn new(program: &'a ProgramPath<'a>) -> Self {
        Self {
            program,
            tree: Tree::new(program),
            links: Links::default(),
        }
    }

    /// Applies the next layer.
    pub(crate) fn apply(&mut self, entries: &[LayerEntry]) -> Result<(), ImageError> {
        let mut change = LayerChange::new(self.program);
        for entry in entries {
            self.put(entry, &mut change)?;
        }
        self.tree.apply(&change);
        self.links.end_layer();
        Ok(())
    }

    /// The SHA-256 of the program, when it is a regular file at its path.
    pub(crate) fn program(&self) -> Option<Sha256> {
        self.tree.program()
    }

    /// Puts an entry where it lands. One that a link leads to the program, or to a folder of its
    /// path, is refused (DLV-3.8).
    fn put(&mut self, entry: &LayerEntry, change: &mut LayerChange) -> Result<(), ImageError> {
        let Some((folder, written)) = split(&entry.path) else {
            return Ok(());
        };
        let name = Name::of(&written);
        let place = self.links.place(&folder)?;
        if let Some(meeting) = self.program.meeting(&place.path, name, &written) {
            if place.links > 0 {
                return Err(ImageError::DivertedEntry);
            }
            let node = match entry.content {
                Content::Node(node) => node,
                Content::SymbolicLink(_) | Content::HardLink(_) => Node::Other,
            };
            change.apply(meeting, node);
        }
        match name {
            Name::Opaque => self.links.white_out_under(&place.path),
            Name::Whiteout(removed) => self.links.white_out(&join(&place.path, removed)),
            Name::Put => self.put_link(join(&place.path, &written), &entry.content)?,
        }
        Ok(())
    }

    /// Keeps the links of the tree up to date with what is put at a path. A hard link to a
    /// symbolic link is that symbolic link at another path.
    fn put_link(&mut self, path: Vec<u8>, content: &Content) -> Result<(), ImageError> {
        let target = match content {
            Content::Node(Node::Directory) => {
                self.links.replace_with_directory(&path);
                return Ok(());
            }
            Content::Node(_) => None,
            Content::SymbolicLink(target) => Some(target.clone()),
            Content::HardLink(linked) => match split(linked) {
                Some((folder, name)) => {
                    let folder = self.links.place(&folder)?;
                    self.links.target(&join(&folder.path, &name)).cloned()
                }
                None => None,
            },
        };
        match target {
            Some(target) => self.links.insert(path, target),
            None => {
                self.links.replace(&path);
                Ok(())
            }
        }
    }
}
