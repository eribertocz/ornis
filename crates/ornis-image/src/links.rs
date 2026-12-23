//! What the layers of an image leave at each path, as far as the links need (DLV-3.8): which
//! symbolic links are in place, so that an entry whose path passes through one is refused; which
//! regular files the layer being applied holds, for its hard links; and what its whiteouts hide
//! or come after.
//! No link is followed.

use crate::error::ImageError;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hasher};

/// What an entry leaves at its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// A symbolic link.
    Link,
    /// A regular file, or a hard link to one.
    File,
    /// A folder.
    Directory,
    /// A device.
    Device,
}

/// What is known of one path, from the root of the image and without a first `/`. A moment is
/// the count of the entries applied before it, over every layer.
#[derive(Debug)]
struct Place {
    path: Box<[u8]>,
    /// What the last entry of this path left, and when.
    left: Option<(u64, Left)>,
    /// Up to when a whiteout removed what was at this path and under it.
    removed: u64,
    /// Up to when an opaque whiteout removed what was under this path.
    emptied: u64,
    /// The last moment when an entry that is not a folder was put here: nothing stayed under it.
    covered: u64,
    /// When the first entry of the last layer that says something of this path came.
    first: u64,
    /// When the last opaque whiteout of this path came.
    opaque: u64,
}

/// The paths of the image, found by a number computed from their start to each `/`: looking at
/// every folder of a path reads the path once.
#[derive(Debug)]
pub(crate) struct Links {
    places: BTreeMap<u64, Vec<Place>>,
    /// The moment now, and the one when the layer started.
    now: u64,
    layer: u64,
}

/// What the folders of a path say of what is at its end.
#[derive(Clone, Copy, Debug, Default)]
struct Way {
    /// Whether one of them is a symbolic link in place.
    has_link: bool,
    /// The last moment when a folder of the path was covered.
    covered: u64,
}

/// Each start of a path that is a whole one, with its number: the root, every folder and the
/// path itself.
fn starts(path: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    let mut hasher = DefaultHasher::new();
    let mut end = 0;
    let root = (hasher.finish(), path.get(..0).unwrap_or_default());
    let components = path
        .split(|byte| *byte == b'/')
        .filter(|component| !component.is_empty());
    let folders = components.map(move |component| {
        hasher.write(component);
        hasher.write_u8(b'/');
        end += component.len();
        let start = path.get(..end).unwrap_or(path);
        end += 1;
        (hasher.finish(), start)
    });
    std::iter::once(root).chain(folders)
}

impl Links {
    fn place(&self, (number, path): (u64, &[u8])) -> Option<&Place> {
        self.places.get(&number)?.iter().find(|place| *place.path == *path)
    }

    /// The place of a path, made when nothing is known of it.
    fn place_of(&mut self, path: &[u8]) -> Option<&mut Place> {
        let (number, _) = starts(path).last()?;
        let places = self.places.entry(number).or_default();
        let known = places.iter().position(|place| *place.path == *path);
        if known.is_none() {
            places.reserve_exact(1);
            places.push(Place {
                path: path.into(),
                left: None,
                removed: 0,
                emptied: 0,
                covered: 0,
                first: 0,
                opaque: 0,
            });
        }
        match known {
            Some(index) => places.get_mut(index),
            None => places.last_mut(),
        }
    }

    /// Changes the place of a path as the next entry says, `now` being its moment.
    fn change(&mut self, path: &[u8], change: impl FnOnce(&mut Place, u64)) {
        let (now, layer) = (self.now, self.layer);
        if let Some(place) = self.place_of(path) {
            if place.first < layer {
                place.first = now;
            }
            change(place, now);
        }
        self.now = now.saturating_add(1);
    }

    /// Looks at every folder of a path in this one, the folder itself included.
    fn way(&self, folder: &[u8]) -> Way {
        let mut way = Way::default();
        let mut removed = 0;
        for place in starts(folder).filter_map(|start| self.place(start)) {
            removed = removed.max(place.removed);
            way.has_link |= matches!(place.left, Some((when, Left::Link)) if when >= removed);
            way.covered = way.covered.max(place.covered);
            removed = removed.max(place.emptied);
        }
        way
    }

    /// Whether a path in this folder passes through a link that is in place.
    pub(crate) fn are_on_the_way(&self, folder: &[u8]) -> bool {
        self.way(folder).has_link
    }

    /// Whether the layer being applied holds a regular file at this name of this folder, and no
    /// link is on the way to it.
    pub(crate) fn leads_to_file(&self, folder: &[u8], path: &[u8]) -> bool {
        let way = self.way(folder);
        let place = starts(path).last().and_then(|start| self.place(start));
        let since = way.covered.max(self.layer);
        !way.has_link && place.is_some_and(|place| matches!(place.left, Some((when, Left::File)) if when >= since))
    }

    /// Applies an entry at its path: a link that was there is no longer in place.
    pub(crate) fn put(&mut self, path: &[u8], left: Left) {
        self.change(path, |place, now| {
            place.left = Some((now, left));
            if left != Left::Directory {
                place.covered = now;
            }
        });
    }

    /// Applies the whiteout of a path, to the layers below.
    pub(crate) fn white_out(&mut self, path: &[u8]) {
        let layer = self.layer;
        self.change(path, |place, _| place.removed = layer);
    }

    /// Applies the opaque whiteout of a folder, to the layers below.
    pub(crate) fn white_out_under(&mut self, folder: &[u8]) {
        let layer = self.layer;
        self.change(folder, |place, now| {
            place.emptied = layer;
            place.opaque = now;
        });
    }
}

impl Links {
    /// The paths of no layer, before the first one.
    pub(crate) fn new() -> Self {
        Self {
            places: BTreeMap::new(),
            now: 1,
            layer: 1,
        }
    }

    /// Ends the layer: from now on what it left is of a layer below. A whiteout that hides what
    /// its own layer holds is refused, for readers do not agree on which of the two stays; so is an
    /// opaque one that comes after an entry under its folder.
    pub(crate) fn end_layer(&mut self) -> Result<(), ImageError> {
        if self.has_whiteout_of_its_own() {
            return Err(ImageError::Whiteout);
        }
        self.now = self.now.saturating_add(1);
        self.layer = self.now;
        Ok(())
    }

    /// Whether the layer holds something, a whiteout included, at a path that one of its
    /// whiteouts hides or under it, or before an opaque whiteout under its folder.
    fn has_whiteout_of_its_own(&self) -> bool {
        let places = || self.places.values().flatten();
        let holds =
            |place: &Place| place.emptied == self.layer || place.left.is_some_and(|(when, _)| when >= self.layer);
        let hides = |place: &Place| place.removed == self.layer;
        let empties = |place: &Place| place.emptied == self.layer;
        if !places().any(|place| hides(place) || empties(place)) {
            return false;
        }
        let mut held: Vec<(&[u8], u64)> = places()
            .filter(|place| holds(place) || hides(place))
            .map(|place| (&*place.path, place.first))
            .collect();
        held.sort_unstable();
        let hides_one = places().filter(|place| hides(place)).any(|place| {
            let is_held = under(&held, &place.path).next().is_some();
            holds(place) || is_held
        });
        let comes_late = |place: &Place| under(&held, &place.path).any(|first| first < place.opaque);
        hides_one || places().filter(|place| empties(place)).any(comes_late)
    }
}

/// When the first entry came of each path under a folder, among these paths in their order.
fn under<'a>(held: &'a [(&'a [u8], u64)], folder: &[u8]) -> impl Iterator<Item = u64> + use<'a> {
    let start = if folder.is_empty() {
        Vec::new()
    } else {
        [folder, b"/"].concat()
    };
    let next = held.partition_point(|(path, _)| *path < start.as_slice());
    held.get(next..)
        .unwrap_or_default()
        .iter()
        .take_while(move |(path, _)| path.starts_with(&start))
        .filter(|(path, _)| !path.is_empty())
        .map(|(_, first)| *first)
}

#[cfg(test)]
mod tests {
    use super::{Left, Links};

    #[test]
    fn dlv_3_8_a_link_is_on_the_way_only_by_whole_names() {
        let mut links = Links::new();
        for link in ["a", "a-b", "opt/x", "usr/lib", "usr/lib-x/y"] {
            links.put(link.as_bytes(), Left::Link);
        }
        for folder in ["a", "a/z/y", "opt/x/y/z", "usr/lib", "usr/lib/x"] {
            assert!(links.are_on_the_way(folder.as_bytes()), "{folder}");
        }
        for folder in [
            "",
            "ab",
            "a-bc",
            "b",
            "opt",
            "opt/xy",
            "usr",
            "usr/li",
            "usr/lib-x",
            "usr/libx/y",
        ] {
            assert!(!links.are_on_the_way(folder.as_bytes()), "{folder}");
        }
    }
}
