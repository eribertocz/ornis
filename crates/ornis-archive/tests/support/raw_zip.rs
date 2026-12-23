//! A zip archive written byte for byte, so that a test departs from the form in one thing.
#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    dead_code,
    reason = "a test helper: a failed expectation is a failed test; each test file uses part of it"
)]

use flate2::Compression;
use flate2::write::DeflateEncoder;
use std::io::Write;

/// The bit of the flags that says that the sizes come after the content.
pub const SIZES_AFTER: u16 = 1 << 3;

/// An entry as a local header and the central directory write it.
#[derive(Clone, Debug)]
pub struct RawEntry {
    pub name: Vec<u8>,
    pub system: u8,
    pub flags: u16,
    pub method: u16,
    pub attributes: u32,
    /// The checksum, the compressed size and the size, in the directory and in the local header.
    pub listed: [u32; 3],
    pub local: [u32; 3],
    pub extra: Vec<u8>,
    pub local_extra: Vec<u8>,
    pub local_flags: u16,
    pub disk: u16,
    pub comment: Vec<u8>,
    /// The content as it is written, and what comes after it.
    pub data: Vec<u8>,
    pub after: Vec<u8>,
}

pub fn checksum(content: &[u8]) -> u32 {
    let mut sum = flate2::Crc::new();
    sum.update(content);
    sum.sum()
}

pub fn deflated(content: &[u8]) -> Vec<u8> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(content).expect("compressed");
    encoder.finish().expect("a deflated stream")
}

/// An extra field.
pub fn field(kind: u16, content: &[u8]) -> Vec<u8> {
    let length = u16::try_from(content.len()).expect("a short field");
    [&kind.to_le_bytes(), &length.to_le_bytes(), content].concat()
}

/// Values of 8 bytes, one after the other.
pub fn long(values: &[u64]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// Values of 4 bytes, one after the other.
pub fn short(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

impl RawEntry {
    /// An entry made by Unix, a regular file unless its name ends in `/`, with this content.
    pub fn stored(name: &str, content: &[u8]) -> Self {
        let mode: u32 = if name.ends_with('/') { 0o040_755 } else { 0o100_644 };
        let size = u32::try_from(content.len()).expect("a short content");
        let sizes = [checksum(content), size, size];
        Self {
            name: name.as_bytes().to_vec(),
            system: 3,
            flags: 0,
            method: 0,
            attributes: mode << 16,
            listed: sizes,
            local: sizes,
            extra: Vec::new(),
            local_extra: Vec::new(),
            local_flags: 0,
            disk: 0,
            comment: Vec::new(),
            data: content.to_vec(),
            after: Vec::new(),
        }
    }

    /// The same, deflated.
    pub fn deflated(name: &str, content: &[u8]) -> Self {
        let mut entry = Self::stored(name, content);
        entry.data = deflated(content);
        let size = u32::try_from(entry.data.len()).expect("a short content");
        entry.method = 8;
        entry.listed[1] = size;
        entry.local[1] = size;
        entry
    }

    /// A deflated entry whose sizes come after its content, with nothing in its local header.
    pub fn with_sizes_after(name: &str, content: &[u8]) -> Self {
        let mut entry = Self::deflated(name, content);
        entry.flags = SIZES_AFTER;
        entry.local_flags = SIZES_AFTER;
        entry.local = [0; 3];
        entry.after = [&b"PK\x07\x08"[..], &short(&entry.listed)].concat();
        entry
    }

    /// The entry changed by a test.
    pub fn but(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }

    fn local_header(&self) -> Vec<u8> {
        let mut header = b"PK\x03\x04\x14\0".to_vec();
        header.extend(self.local_flags.to_le_bytes());
        header.extend(self.method.to_le_bytes());
        header.extend([0, 0, 0x21, 0]);
        header.extend(short(&self.local));
        header.extend((self.name.len() as u16).to_le_bytes());
        header.extend((self.local_extra.len() as u16).to_le_bytes());
        [&header[..], &self.name, &self.local_extra].concat()
    }

    fn central_header(&self, start: u32) -> Vec<u8> {
        let mut header = b"PK\x01\x02\x14".to_vec();
        header.extend([self.system, 0x14, 0]);
        header.extend(self.flags.to_le_bytes());
        header.extend(self.method.to_le_bytes());
        header.extend([0, 0, 0x21, 0]);
        header.extend(short(&self.listed));
        for length in [self.name.len(), self.extra.len(), self.comment.len()] {
            header.extend((length as u16).to_le_bytes());
        }
        header.extend(self.disk.to_le_bytes());
        header.extend([0, 0]);
        header.extend(short(&[self.attributes, start]));
        [&header[..], &self.name, &self.extra, &self.comment].concat()
    }
}

/// The parts of an archive: its entries, its central directory and its end record.
#[derive(Clone, Debug)]
pub struct RawZip {
    pub entries: Vec<u8>,
    pub directory: Vec<u8>,
    /// The number of this disk and of that of the directory, the entries on it and all of them.
    pub counts: [u16; 4],
    /// The size and the start of the directory, when they are not the right ones.
    pub size: Option<u32>,
    pub start: Option<u32>,
    /// What is between the directory and the end record.
    pub before_end: Vec<u8>,
}

impl RawZip {
    pub fn of(entries: &[RawEntry]) -> Self {
        let mut zip = Self {
            entries: Vec::new(),
            directory: Vec::new(),
            counts: [0, 0, entries.len() as u16, entries.len() as u16],
            size: None,
            start: None,
            before_end: Vec::new(),
        };
        for entry in entries {
            let start = zip.entries.len() as u32;
            zip.directory.extend(entry.central_header(start));
            zip.entries.extend(entry.local_header());
            zip.entries.extend_from_slice(&entry.data);
            zip.entries.extend_from_slice(&entry.after);
        }
        zip
    }

    /// The archive changed by a test.
    pub fn but(mut self, change: impl FnOnce(&mut Self)) -> Self {
        change(&mut self);
        self
    }

    /// The archive with the Zip64 records, changed by a test, and every field of its end record
    /// marked. The fields of the record: two disks, two counts, the size and the start; those of
    /// the locator: its disk and the position of the record.
    pub fn with_zip64(mut self, change: impl FnOnce(&mut [u32; 2], &mut [u64; 4], &mut (u32, u64))) -> Self {
        let count = u64::from(self.counts[3]);
        let (size, start) = (self.directory.len() as u64, self.entries.len() as u64);
        let mut disks = [0, 0];
        let mut values = [count, count, size, start];
        let mut locator = (0, start + size);
        change(&mut disks, &mut values, &mut locator);
        let mut records = b"PK\x06\x06".to_vec();
        records.extend(44_u64.to_le_bytes());
        records.extend([0x2d, 3, 0x2d, 0]);
        records.extend(short(&disks));
        records.extend(long(&values));
        records.extend(b"PK\x06\x07");
        records.extend(locator.0.to_le_bytes());
        records.extend(locator.1.to_le_bytes());
        records.extend(1_u32.to_le_bytes());
        self.before_end = records;
        self.counts = [0, 0, u16::MAX, u16::MAX];
        self.size = Some(u32::MAX);
        self.start = Some(u32::MAX);
        self
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut end = b"PK\x05\x06".to_vec();
        end.extend(self.counts.iter().flat_map(|count| count.to_le_bytes()));
        end.extend(self.size.unwrap_or(self.directory.len() as u32).to_le_bytes());
        end.extend(self.start.unwrap_or(self.entries.len() as u32).to_le_bytes());
        end.extend([0, 0]);
        [&self.entries[..], &self.directory, &self.before_end, &end].concat()
    }
}
