//! The ways to break the sheet, the checksums file and the set of files of a fixture release.

use crate::archive::{Entry, EntryKind};
use crate::layer::{ImageDocument, ImageLayer, ImagePart};
use crate::platform::Platform;
use crate::release::{ChecksumsChange, ImageChange, Release, SheetChange};
use serde_json::Value;

impl Release {
    /// The sheet with a value set at a JSON Pointer: a member added or replaced, an element
    /// replaced, or added at the end with `-`. `/homepage` adds a field C6 does not define.
    pub fn with_sheet_value(mut self, pointer: &str, value: Value) -> Self {
        self.sheet_changes.push(SheetChange::Set(pointer.to_owned(), value));
        self
    }

    /// The sheet without the value at a JSON Pointer, such as `/stop_seconds`.
    pub fn without_sheet_value(mut self, pointer: &str) -> Self {
        self.sheet_changes.push(SheetChange::Remove(pointer.to_owned()));
        self
    }

    /// The sheet without the entry of a file in `files`.
    pub fn without_sheet_entry(mut self, name: &str) -> Self {
        self.sheet_changes.push(SheetChange::Unlisted(name.to_owned()));
        self
    }

    /// The entry of a file in `files` with a SHA-256 other than the file's.
    pub fn with_wrong_sheet_sha256(mut self, name: &str) -> Self {
        self.sheet_changes.push(SheetChange::WrongSha256(name.to_owned()));
        self
    }

    /// The sheet replaced by these bytes, for a sheet that is not JSON or has a byte order mark.
    /// The checksums list these bytes.
    pub fn with_sheet_bytes(mut self, bytes: &[u8]) -> Self {
        self.sheet_changes.push(SheetChange::Bytes(bytes.to_vec()));
        self
    }

    /// The checksums line of a file with a SHA-256 other than the file's.
    pub fn with_wrong_checksum(mut self, name: &str) -> Self {
        self.checksums_changes.push(ChecksumsChange::Wrong(name.to_owned()));
        self
    }

    /// The checksums with upper-case hexadecimal digits.
    pub fn with_checksums_upper_case(mut self) -> Self {
        self.checksums_changes.push(ChecksumsChange::UpperCase);
        self
    }

    /// The checksums lines in reverse byte order of the names.
    pub fn with_checksums_unsorted(mut self) -> Self {
        self.checksums_changes.push(ChecksumsChange::Unsorted);
        self
    }

    /// The checksums without the line of a file.
    pub fn without_checksums_line(mut self, name: &str) -> Self {
        self.checksums_changes
            .push(ChecksumsChange::WithoutLine(name.to_owned()));
        self
    }

    /// The checksums with a line for a name, whatever files the release has, with an invented
    /// SHA-256.
    pub fn with_checksums_line(mut self, name: &str) -> Self {
        self.checksums_changes.push(ChecksumsChange::WithLine(name.to_owned()));
        self
    }

    /// One more attached file of DLV-3.4, not listed anywhere unless asked.
    pub fn with_attached_file(mut self, name: &str, content: &[u8]) -> Self {
        self.attached.insert(name.to_owned(), content.to_vec());
        self
    }

    /// An attached file listed in the checksums with its SHA-256.
    pub fn with_attached_file_in_checksums(mut self, name: &str) -> Self {
        self.checksums_changes.push(ChecksumsChange::Listed(name.to_owned()));
        self
    }

    /// The release without one of its files, after everything else is built: the sheet and the
    /// checksums still list it.
    pub fn without_file(mut self, name: &str) -> Self {
        self.removed.push(name.to_owned());
        self
    }

    /// One of the files under another name, after everything else is built: the sheet and the
    /// checksums still give the first name.
    pub fn with_file_renamed(mut self, name: &str, new_name: &str) -> Self {
        self.renamed.push((name.to_owned(), new_name.to_owned()));
        self
    }

    /// The image of a platform holding these bytes as its main program, instead of the program
    /// of the archive; the sheet still gives the same `program_path`.
    pub fn with_image_program(mut self, platform: Platform, content: &[u8]) -> Self {
        self.image_changes
            .push((platform, ImageChange::Program(content.to_vec())));
        self
    }

    /// The image of a platform running as this user, such as `0:0` or `1000:1000`, while the
    /// sheet still gives `65532:65532`; an empty user is the default of the image, root.
    pub fn with_image_user(mut self, platform: Platform, user: &str) -> Self {
        self.image_changes.push((platform, ImageChange::User(user.to_owned())));
        self
    }

    /// The image of a platform with one byte changed in one part, after what covers that part is
    /// written; the sheet and the checksums list the image as it is.
    pub fn with_image_part_changed(mut self, platform: Platform, part: ImagePart) -> Self {
        self.image_changes.push((platform, ImageChange::Corrupt(part)));
        self
    }

    /// The image of a platform with a text of one of its documents replaced by another, before
    /// the digest of the document is written.
    pub fn with_image_document_text(
        mut self,
        platform: Platform,
        document: ImageDocument,
        text: &str,
        by: &str,
    ) -> Self {
        let change = ImageChange::Rewrite(document, text.to_owned(), by.to_owned());
        self.image_changes.push((platform, change));
        self
    }

    /// The image of a platform with one more file at the end of its archive.
    pub fn with_image_file(mut self, platform: Platform, path: &str, content: &[u8]) -> Self {
        let entry = Entry::file(path, content, false);
        self.image_changes.push((platform, ImageChange::Entry(entry)));
        self
    }

    /// The image of a platform with one more folder at the end of its archive.
    pub fn with_image_folder(mut self, platform: Platform, path: &str) -> Self {
        let entry = Entry {
            path: path.to_owned(),
            kind: EntryKind::Directory,
        };
        self.image_changes.push((platform, ImageChange::Entry(entry)));
        self
    }

    /// The image of a platform with one more layer above those it has: the first layer holds
    /// the main program.
    pub fn with_image_layer(mut self, platform: Platform, layer: ImageLayer) -> Self {
        self.image_changes.push((platform, ImageChange::Layer(layer)));
        self
    }
}
