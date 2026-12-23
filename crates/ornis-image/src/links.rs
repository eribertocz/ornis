//! Every link of the tree of an image, to work out where an entry lands (DLV-3.8): a container
//! engine puts an entry whose folder is a link where that link leads, read from the root of the
//! image. The links are only followed here, as text; nothing is ever created.

use crate::error::ImageError;
use crate::path::{components, go_down, join};
use ornis_archive::{ArchiveError, Limit, Limits};
use std::collections::{BTreeMap, HashMap};

/// The longest chain of links on the way of an entry.
const LONGEST_CHAIN: usize = 40;
/// The most places kept to follow a link only once while no link changes.
const KEPT_PLACES: usize = 1024;

/// Where a folder is once every link on its way is followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    /// Its path from the root of the image, without a first `/`.
    pub(crate) path: Vec<u8>,
    /// How many links lead to it.
    pub(crate) links: usize,
}

/// The links of the tree, each by its own path, whose folders are not links.
#[derive(Debug, Default)]
pub(crate) struct Links {
    /// Those of the layers below.
    below: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Those of the layer being applied, which its whiteouts do not remove.
    own: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Where each link followed leads, while no link changes.
    places: HashMap<Vec<u8>, Place>,
}

/// Whether a length passes a limit.
fn over(length: usize, limit: u64) -> bool {
    u64::try_from(length).unwrap_or(u64::MAX) > limit
}

/// Leaves a path one folder up; the root is its own folder.
fn go_up(path: &mut Vec<u8>) {
    let end = path.iter().rposition(|byte| *byte == b'/').unwrap_or_default();
    path.truncate(end);
}

/// Removes every link under a folder; tells whether there was one.
fn remove_under(links: &mut BTreeMap<Vec<u8>, Vec<u8>>, folder: &[u8]) -> bool {
    let prefix = if folder.is_empty() {
        Vec::new()
    } else {
        join(folder, b"")
    };
    let under: Vec<Vec<u8>> = links
        .range(prefix.clone()..)
        .take_while(|(path, _)| path.starts_with(&prefix))
        .map(|(path, _)| path.clone())
        .collect();
    for path in &under {
        links.remove(path);
    }
    !under.is_empty()
}

impl Links {
    /// Where the folder of this path is.
    pub(crate) fn place(&mut self, folder: &[u8]) -> Result<Place, ImageError> {
        self.follow(Vec::new(), folder, LONGEST_CHAIN)
    }

    /// Follows a path from a folder through at most `left` links.
    fn follow(&mut self, from: Vec<u8>, path: &[u8], left: usize) -> Result<Place, ImageError> {
        let absolute = path.first() == Some(&b'/');
        let mut place = Place {
            path: if absolute { Vec::new() } else { from },
            links: 0,
        };
        for component in components(path) {
            if component == b".." {
                go_up(&mut place.path);
                continue;
            }
            go_down(&mut place.path, component);
            if self.target(&place.path).is_some() {
                let led = self.follow_link(&place.path, left.saturating_sub(place.links))?;
                place.links = place.links.saturating_add(led.links);
                place.path = led.path;
            }
        }
        Ok(place)
    }

    /// Where the link at this path leads, through at most `left` links, itself included.
    fn follow_link(&mut self, link: &[u8], left: usize) -> Result<Place, ImageError> {
        let known = self.places.get(link).cloned();
        let place = match (known, left.checked_sub(1)) {
            (_, None) => return Err(ImageError::EndlessLink),
            (Some(place), Some(_)) => place,
            (None, Some(left)) => {
                let target = self.target(link).cloned().unwrap_or_default();
                let mut folder = link.to_vec();
                go_up(&mut folder);
                let mut place = self.follow(folder, &target, left)?;
                place.links = place.links.saturating_add(1);
                self.keep(link, &place);
                place
            }
        };
        if place.links > left {
            return Err(ImageError::EndlessLink);
        }
        Ok(place)
    }

    /// Keeps where a link leads, within a bounded memory.
    fn keep(&mut self, link: &[u8], place: &Place) {
        if self.places.len() >= KEPT_PLACES {
            self.places.clear();
        }
        self.places.insert(link.to_vec(), place.clone());
    }

    /// The target of the link at this path, when there is one: none has a path over the limit.
    pub(crate) fn target(&self, path: &[u8]) -> Option<&Vec<u8>> {
        if over(path.len(), Limits::DLV_14_11.path_bytes()) {
            return None;
        }
        self.own.get(path).or_else(|| self.below.get(path))
    }

    /// Puts a link at a path, in the place of what was there. The links of the whole tree stay
    /// within the limits of an archive (DLV-14.11).
    pub(crate) fn insert(&mut self, path: Vec<u8>, target: Vec<u8>) -> Result<(), ImageError> {
        self.replace(&path);
        let limits = Limits::DLV_14_11;
        let count = self.own.len().saturating_add(self.below.len()).saturating_add(1);
        if over(count, limits.entries()) {
            return Err(ArchiveError::Limit(Limit::Entries).into());
        }
        if over(path.len(), limits.path_bytes()) {
            return Err(ArchiveError::Limit(Limit::PathLength).into());
        }
        self.places.clear();
        self.own.insert(path, target);
        Ok(())
    }

    /// Puts at a path something that is neither a link nor a directory: nothing is left there.
    pub(crate) fn replace(&mut self, path: &[u8]) {
        self.replace_with_directory(path);
        let own = remove_under(&mut self.own, path);
        if remove_under(&mut self.below, path) || own {
            self.places.clear();
        }
    }

    /// Puts a directory at a path: a link that was there goes, and what is under it stays.
    pub(crate) fn replace_with_directory(&mut self, path: &[u8]) {
        if self.own.remove(path).is_some() || self.below.remove(path).is_some() {
            self.places.clear();
        }
    }

    /// Applies the whiteout of a path, to the layers below.
    pub(crate) fn white_out(&mut self, path: &[u8]) {
        if self.below.remove(path).is_some() {
            self.places.clear();
        }
        self.white_out_under(path);
    }

    /// Applies the opaque whiteout of a folder, to the layers below.
    pub(crate) fn white_out_under(&mut self, folder: &[u8]) {
        if remove_under(&mut self.below, folder) {
            self.places.clear();
        }
    }

    /// Ends the layer: from now on its links are of a layer below.
    pub(crate) fn end_layer(&mut self) {
        self.below.append(&mut self.own);
    }
}
