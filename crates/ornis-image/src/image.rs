//! The layers of an image applied in order (DLV-3.7), each entry only when it can be read in one
//! way (DLV-3.8).

use crate::error::ImageError;
use crate::links::{Left, Links};
use crate::path::{Name, ProgramPath, components, join, split};
use crate::tree::{LayerChange, Node, Tree};
use ornis_archive::{Entry, EntryKind};
use ornis_release_files::Sha256;
use std::io::Read;

/// The image that the layers applied so far give together, as far as the program needs.
pub(crate) struct Image<'a> {
    program: &'a ProgramPath<'a>,
    tree: Tree,
    links: Links,
    /// What the layer being applied does to the path of the program.
    change: LayerChange,
}

impl<'a> Image<'a> {
    /// The image of no layer.
    pub(crate) fn new(program: &'a ProgramPath<'a>) -> Self {
        Self {
            program,
            tree: Tree::new(program),
            links: Links::new(),
            change: LayerChange::new(program),
        }
    }

    /// Applies the next entry of the layer.
    pub(crate) fn put(&mut self, entry: &Entry, content: &mut dyn Read) -> Result<(), ImageError> {
        let Some((folder, written)) = split(entry.path_bytes()) else {
            return Ok(());
        };
        if self.links.are_on_the_way(&folder) {
            return Err(ImageError::ThroughLink);
        }
        let left = self.left_by(entry)?;
        let name = Name::of(&written).ok_or(ImageError::Whiteout)?;
        let is_empty_file = matches!(entry.kind(), EntryKind::File) && entry.size() == 0;
        if name != Name::Put && !is_empty_file {
            return Err(ImageError::Whiteout);
        }
        if let Some(meeting) = self.program.meeting(&folder, name, &written) {
            let node = match entry.kind() {
                EntryKind::File => Node::File(self.digest(entry, content)?),
                EntryKind::Directory => Node::Directory,
                EntryKind::SymbolicLink(_) | EntryKind::HardLink(_) | EntryKind::Other => Node::Other,
            };
            self.change.apply(meeting, node);
        }
        match name {
            Name::Opaque => self.links.white_out_under(&folder),
            Name::Whiteout(removed) => self.links.white_out(&join(&folder, removed)),
            Name::Put => self.links.put(&join(&folder, &written), left),
        }
        Ok(())
    }

    /// Ends the layer: its whiteouts hide only the layers below.
    pub(crate) fn end_layer(&mut self) -> Result<(), ImageError> {
        let change = std::mem::replace(&mut self.change, LayerChange::new(self.program));
        self.tree.apply(&change);
        self.links.end_layer()
    }

    /// The SHA-256 of the program, when it is a regular file at its path.
    pub(crate) fn program(&self) -> Option<Sha256> {
        self.tree.program()
    }

    /// The SHA-256 of a file, when it is the program.
    fn digest(&self, entry: &Entry, content: &mut dyn Read) -> Result<Option<Sha256>, ImageError> {
        if !self.program.is(entry.path_bytes()) {
            return Ok(None);
        }
        let digest = Sha256::of_reader(content).map_err(ornis_archive::ArchiveError::from)?;
        Ok(Some(digest))
    }

    /// What an entry leaves at its path. A hard link is refused unless it leads, through no
    /// symbolic link, to a regular file that the same layer already holds.
    fn left_by(&self, entry: &Entry) -> Result<Left, ImageError> {
        match entry.kind() {
            EntryKind::File => Ok(Left::File),
            EntryKind::Directory => Ok(Left::Directory),
            EntryKind::SymbolicLink(_) => Ok(Left::Link),
            EntryKind::Other => Ok(Left::Device),
            EntryKind::HardLink(_) => {
                let target = entry.target_bytes().unwrap_or_default();
                let leads_up = components(target).any(|component| component == b"..");
                let (folder, name) = split(target).ok_or(ImageError::HardLink)?;
                if leads_up || !self.links.leads_to_file(&folder, &join(&folder, &name)) {
                    return Err(ImageError::HardLink);
                }
                Ok(Left::File)
            }
        }
    }
}
