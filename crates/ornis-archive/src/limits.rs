//! The limits of an archive (DLV-14.11).

/// One limit of DLV-14.11.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limit {
    /// The total uncompressed size of the entries.
    TotalSize,
    /// The number of entries.
    Entries,
    /// The length of the path of an entry, in bytes.
    PathLength,
    /// The length of the target of a link, in bytes, or of the extended headers of an entry of a
    /// tar archive, which hold its long path and its long target.
    LinkLength,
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
    compression_ratio: u64,
}

impl Limits {
    /// The limits of DLV-14.11: 4 GiB uncompressed, 100 000 entries, a path of 1 024 bytes, a link
    /// target of 4 096 bytes and a compression ratio of 200 to 1.
    pub const DLV_14_11: Self = Self {
        total_size: 4 * 1024 * 1024 * 1024,
        entries: 100_000,
        path_bytes: 1024,
        link_bytes: 4096,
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

    /// The largest ratio of uncompressed to compressed bytes.
    pub const fn compression_ratio(self) -> u64 {
        self.compression_ratio
    }
}

/// What the reader has accepted so far, checked against the limits before each entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tally {
    limits: Limits,
    entries: u64,
    total_size: u64,
}

impl Tally {
    pub(crate) const fn new(limits: Limits) -> Self {
        Self {
            limits,
            entries: 0,
            total_size: 0,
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
        self.total_size = self.total_size.saturating_add(size);
        if self.total_size > self.limits.total_size {
            return Err(Limit::TotalSize);
        }
        Ok(())
    }

    /// Refuses a link whose target passes the limit.
    pub(crate) fn admit_link(&self, target: &[u8]) -> Result<(), Limit> {
        if u64::try_from(target.len()).unwrap_or(u64::MAX) > self.limits.link_bytes {
            Err(Limit::LinkLength)
        } else {
            Ok(())
        }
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

    pub(crate) const fn limits(&self) -> Limits {
        self.limits
    }
}
