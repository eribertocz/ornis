//! The symbolic links of the tree of an image that are in place, so that an entry whose path
//! passes through one is refused, wherever it leads (DLV-3.8). No link is followed.

use std::collections::BTreeSet;
use std::ops::Bound;

/// Paths from the root of the image, without a first `/`.
type Paths = BTreeSet<Vec<u8>>;

/// What an entry leaves at its path, as far as the links need.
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

/// The links in place, and the files of the layer being applied.
#[derive(Debug, Default)]
pub(crate) struct Links {
    /// The links of the layers below.
    below: Paths,
    /// Those of the layer being applied, which its whiteouts do not remove.
    own: Paths,
    /// The regular files of the layer being applied, to which a hard link may lead.
    files: Paths,
}

/// How many bytes two paths share from their start.
fn shared(left: &[u8], right: &[u8]) -> usize {
    left.iter().zip(right).take_while(|(left, right)| left == right).count()
}

/// Whether one of the paths is this folder, or one that leads to it.
///
/// The last path not after the folder is looked at. If it does not lead to the folder, one that
/// does is a shorter start of both, so the search goes on with what they share.
fn leads_to(paths: &Paths, folder: &[u8]) -> bool {
    let mut end = folder.len();
    while let Some(start) = folder.get(..end).filter(|start| !start.is_empty()) {
        let before = (Bound::Unbounded, Bound::Included(start));
        let Some(path) = paths.range::<[u8], _>(before).next_back() else {
            return false;
        };
        let shared = shared(path, folder);
        if shared == path.len() && matches!(folder.get(shared), None | Some(b'/')) {
            return true;
        }
        end = shared.min(path.len().saturating_sub(1)).min(end.saturating_sub(1));
    }
    false
}

/// Removes every path under a folder.
fn remove_under(paths: &mut Paths, folder: &[u8]) {
    let mut prefix = folder.to_vec();
    if !prefix.is_empty() {
        prefix.push(b'/');
    }
    let under: Vec<Vec<u8>> = paths
        .range::<[u8], _>((Bound::Included(prefix.as_slice()), Bound::Unbounded))
        .take_while(|path| path.starts_with(&prefix))
        .cloned()
        .collect();
    for path in under {
        paths.remove(&path);
    }
}

impl Links {
    /// Whether a path in this folder passes through a link.
    pub(crate) fn are_on_the_way(&self, folder: &[u8]) -> bool {
        leads_to(&self.below, folder) || leads_to(&self.own, folder)
    }

    /// Whether the layer being applied holds a regular file at this path.
    pub(crate) fn has_file(&self, path: &[u8]) -> bool {
        self.files.contains(path)
    }

    /// Applies an entry at its path: a link that was there is no longer in place.
    pub(crate) fn put(&mut self, path: Vec<u8>, left: Left) {
        self.below.remove(&path);
        self.own.remove(&path);
        self.files.remove(&path);
        if left != Left::Directory {
            remove_under(&mut self.files, &path);
        }
        match left {
            Left::Link => self.own.insert(path),
            Left::File => self.files.insert(path),
            Left::Directory | Left::Device => false,
        };
    }

    /// Applies the whiteout of a path, to the layers below.
    pub(crate) fn white_out(&mut self, path: &[u8]) {
        self.below.remove(path);
        remove_under(&mut self.below, path);
    }

    /// Applies the opaque whiteout of a folder, to the layers below.
    pub(crate) fn white_out_under(&mut self, folder: &[u8]) {
        remove_under(&mut self.below, folder);
    }

    /// Ends the layer: from now on its links are of a layer below.
    pub(crate) fn end_layer(&mut self) {
        self.below.append(&mut self.own);
        self.files.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Paths, leads_to};

    #[test]
    fn dlv_3_8_a_link_leads_to_a_folder_only_by_whole_names() {
        let paths = |given: &[&str]| -> Paths { given.iter().map(|path| path.as_bytes().to_vec()).collect() };
        let links = paths(&["a", "a-b", "a/b.c", "opt/x", "usr/lib", "usr/lib-x/y", "z"]);
        for folder in ["a", "a/z/y", "opt/x/y/z", "usr/lib", "usr/lib/x", "z/a"] {
            assert!(leads_to(&links, folder.as_bytes()), "{folder}");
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
            "zz",
        ] {
            assert!(!leads_to(&links, folder.as_bytes()), "{folder}");
        }
        assert!(!leads_to(&Paths::new(), b"a"));
        let behind = paths(&["usr", "usr/aa/b", "usr/ab"]);
        assert!(leads_to(&behind, b"usr/b/c"));
    }
}
