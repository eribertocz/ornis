//! The limits of an archive (DLV-14.11).

use crate::headers::HeaderKind;

/// One limit of DLV-14.11.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limit {
    /// The total uncompressed size of the entries.
    TotalSize,
    /// The number of entries.
    Entries,
    /// The length of the path of an entry, in bytes.
    PathLength,
    /// The length of the target of a link, in bytes.
    LinkLength,
    /// The length of an extended header of a tar archive, in bytes.
    ExtendedHeader,
    /// The number of layers of an image.
    Layers,
    /// The number of gzip members of all the layers of an image.
    GzipMembers,
    /// The size of the index, a manifest or a configuration of an image.
    Document,
    /// The ratio of uncompressed to compressed bytes.
    CompressionRatio,
}

/// The limits an archive is read within.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Limits {
    total_size: u64,
    entries: u64,
    path_bytes: u64,
    link_bytes: u64,
    extended_bytes: u64,
    layers: usize,
    gzip_members: u64,
    compression_ratio: u64,
}

impl Limits {
    /// The limits of DLV-14.11: 4 GiB uncompressed, 100 000 entries, a path of 1 024 bytes, a link
    /// target of 4 096 bytes, an extended header of 1 MiB, 127 layers, 100 000 gzip members and a
    /// compression ratio of 200 to 1.
    pub const DLV_14_11: Self = Self {
        total_size: 4 * 1024 * 1024 * 1024,
        entries: 100_000,
        path_bytes: 1024,
        link_bytes: 4096,
        extended_bytes: 1024 * 1024,
        layers: 127,
        gzip_members: 100_000,
        compression_ratio: 200,
    };

    /// The largest total uncompressed size, in bytes.
    pub const fn total_size(self) -> u64 {
        self.total_size
    }

    /// The largest number of entries.
    pub const fn entries(self) -> u64 {
        self.entries
    }

    /// The longest path of an entry, in bytes.
    pub const fn path_bytes(self) -> u64 {
        self.path_bytes
    }

    /// The longest target of a link, in bytes.
    pub const fn link_bytes(self) -> u64 {
        self.link_bytes
    }

    /// The longest extended header of a tar archive, in bytes.
    pub const fn extended_bytes(self) -> u64 {
        self.extended_bytes
    }

    /// The largest number of layers of an image.
    pub const fn layers(self) -> usize {
        self.layers
    }

    /// The largest number of gzip members of all the layers of an image.
    pub const fn gzip_members(self) -> u64 {
        self.gzip_members
    }

    /// The largest ratio of uncompressed to compressed bytes.
    pub const fn compression_ratio(self) -> u64 {
        self.compression_ratio
    }
}

/// What the reader has accepted so far of an archive, or of all the layers of an image, checked
/// against the limits before each entry.
#[derive(Clone, Debug)]
pub struct Tally {
    limits: Limits,
    entries: u64,
    total_size: u64,
    gzip_members: u64,
}

impl Tally {
    /// Nothing accepted yet, within these limits.
    pub const fn new(limits: Limits) -> Self {
        Self {
            limits,
            entries: 0,
            total_size: 0,
            gzip_members: 0,
        }
    }

    /// Counts one more entry of this path and size, or refuses it when it passes a limit.
    pub(crate) fn admit(&mut self, path: &[u8], size: u64) -> Result<(), Limit> {
        self.entries = self.entries.saturating_add(1);
        if self.entries > self.limits.entries {
            return Err(Limit::Entries);
        }
        if u64::try_from(path.len()).unwrap_or(u64::MAX) > self.limits.path_bytes {
            return Err(Limit::PathLength);
        }
        self.admit_size(size)
    }

    /// Counts bytes that are not the content of an entry, or refuses them.
    pub(crate) fn admit_size(&mut self, size: u64) -> Result<(), Limit> {
        self.total_size = self.total_size.saturating_add(size);
        if self.total_size > self.limits.total_size {
            return Err(Limit::TotalSize);
        }
        Ok(())
    }

    /// Counts an extended header of this kind and size, or refuses it by its declared length.
    pub(crate) fn admit_extended(&mut self, kind: HeaderKind, size: u64) -> Result<(), Limit> {
        // The text of a GNU extended header ends with a zero byte.
        let (longest, limit) = match kind {
            HeaderKind::LongPath => (self.limits.path_bytes.saturating_add(1), Limit::PathLength),
            HeaderKind::LongTarget => (self.limits.link_bytes.saturating_add(1), Limit::LinkLength),
            _ => (self.limits.extended_bytes, Limit::ExtendedHeader),
        };
        if size > longest {
            return Err(limit);
        }
        self.admit_size(size)
    }

    /// How many gzip members the layers that follow may still have.
    pub(crate) fn gzip_members_left(&self) -> u64 {
        self.limits.gzip_members.saturating_sub(self.gzip_members)
    }

    /// Counts the gzip members of a layer that was read within those left.
    pub(crate) fn add_gzip_members(&mut self, count: u64) {
        self.gzip_members = self.gzip_members.saturating_add(count);
    }

    /// Refuses an archive that declares more entries than the limit, before any is read.
    pub(crate) fn admit_count(&self, count: u64) -> Result<(), Limit> {
        if count > self.limits.entries {
            Err(Limit::Entries)
        } else {
            Ok(())
        }
    }

    /// Refuses an entry whose uncompressed size passes the ratio to its compressed size.
    pub(crate) fn admit_ratio(&self, uncompressed: u64, compressed: u64) -> Result<(), Limit> {
        if uncompressed > compressed.saturating_mul(self.limits.compression_ratio) {
            Err(Limit::CompressionRatio)
        } else {
            Ok(())
        }
    }

    /// The limits it counts within.
    pub const fn limits(&self) -> Limits {
        self.limits
    }
}
