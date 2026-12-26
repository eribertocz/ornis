//! The builder of a fixture release, and every way to break a rule of C6.

use crate::archive::Entry;
use crate::error::FixtureError;
use crate::files::ReleaseFiles;
use crate::layer::{ImageDocument, ImageLayer, ImagePart};
use crate::platform::Platform;
use crate::sheet::Example;
use crate::signature::{SignatureChange, Signer};
use crate::{LICENSE_FILE, NOTICES_FILE, build};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A change of one archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ArchiveChange {
    Entry(Entry),
    EnclosingDirectory(String),
    WithoutFile(String),
}

/// A change of one bill of materials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BillChange {
    SpecVersion(String),
    ComponentWithoutLicense,
}

/// A change of one image: the program it holds, the user it runs as or one more layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImageChange {
    Program(Vec<u8>),
    User(String),
    Layer(ImageLayer),
    Corrupt(ImagePart),
    Rewrite(ImageDocument, String, String),
    Entry(Entry),
}

/// A change of the release sheet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SheetChange {
    Set(String, Value),
    Remove(String),
    Unlisted(String),
    WrongSha256(String),
    Bytes(Vec<u8>),
}

/// A change of the checksums file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChecksumsChange {
    Wrong(String),
    UpperCase,
    Unsorted,
    WithoutLine(String),
    WithLine(String),
    Listed(String),
}

/// The builder of an invented module release, or of a release of `ornis`, that meets C6 1.0, and of every way to break it.
/// [`Release::build`] writes its files in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub(crate) example: Example,
    pub(crate) module: Option<String>,
    pub(crate) version: Option<String>,
    pub(crate) platforms: BTreeSet<Platform>,
    pub(crate) images: BTreeSet<Platform>,
    pub(crate) image_changes: Vec<(Platform, ImageChange)>,
    pub(crate) archive_changes: Vec<(Platform, ArchiveChange)>,
    pub(crate) bill_changes: Vec<(Platform, BillChange)>,
    pub(crate) sheet_changes: Vec<SheetChange>,
    pub(crate) checksums_changes: Vec<ChecksumsChange>,
    pub(crate) attached: BTreeMap<String, Vec<u8>>,
    pub(crate) removed: Vec<String>,
    pub(crate) renamed: Vec<(String, String)>,
    pub(crate) elf_programs: bool,
    pub(crate) signer: Option<Signer>,
    pub(crate) signature_changes: Vec<SignatureChange>,
}

impl Release {
    fn of(example: Example) -> Self {
        Self {
            example,
            module: None,
            version: None,
            platforms: Platform::REQUIRED.into_iter().collect(),
            images: BTreeSet::new(),
            image_changes: Vec::new(),
            archive_changes: Vec::new(),
            bill_changes: Vec::new(),
            sheet_changes: Vec::new(),
            checksums_changes: Vec::new(),
            attached: BTreeMap::new(),
            removed: Vec::new(),
            renamed: Vec::new(),
            elf_programs: false,
            signer: None,
            signature_changes: Vec::new(),
        }
    }

    /// A `tool` release, from the published example `tool.json`: Menura 1.7.0, with the
    /// archives of the four platforms C6 1.0 requires.
    pub fn tool() -> Self {
        Self::of(Example::Tool)
    }

    /// A `service` release, from the published example `service.json`: Accipiter 0.9.0, with
    /// the archives of the four platforms C6 1.0 requires and no image.
    pub fn service() -> Self {
        Self::of(Example::Service)
    }

    /// The release of `ornis` itself, from the published example `ornis.json`: `ornis` 0.1.0, a
    /// `tool` with the programs `ornis-delivery` and `ornis-sigstore`, with the archives of every
    /// platform of DLV-2.2 (DLV-14.16).
    pub fn ornis() -> Self {
        Self::of(Example::Ornis).with_platform(Platform::LinuxArm64)
    }

    /// Builds every file of the release, in memory.
    pub fn build(&self) -> Result<ReleaseFiles, FixtureError> {
        build::build(self)
    }

    /// The same release of another module everywhere: names, programs and sheet.
    pub fn with_module(mut self, module: &str) -> Self {
        self.module = Some(module.to_owned());
        self
    }

    /// Another version everywhere: names, sheet and tag.
    pub fn with_version(mut self, version: &str) -> Self {
        self.version = Some(version.to_owned());
        self
    }

    /// The programs of the Linux archives, and of the images, as minimal ELF programs that need
    /// no version of the GNU C library, as a statically linked program (DLV-2.3).
    pub fn with_elf_programs(mut self) -> Self {
        self.elf_programs = true;
        self
    }

    /// A signature `<file>.sigstore.json` for every file of DLV-3.2 and DLV-3.3, the sheet and
    /// the checksums included, made by this identity (DLV-4.2).
    pub fn signed_by(mut self, signer: Signer) -> Self {
        self.signer = Some(signer);
        self
    }

    /// No signature for one file of a signed release.
    pub fn without_signature(mut self, name: &str) -> Self {
        self.signature_changes.push(SignatureChange::Without(name.to_owned()));
        self
    }

    /// The signature of one file of a signed release made by another identity.
    pub fn with_signature_signed_by(mut self, name: &str, signer: Signer) -> Self {
        self.signature_changes
            .push(SignatureChange::SignedBy(name.to_owned(), signer));
        self
    }

    /// The signature of one file of a signed release stating another file as its subject.
    pub fn with_signature_subject_of(mut self, name: &str, other: &str) -> Self {
        self.signature_changes
            .push(SignatureChange::SubjectOf(name.to_owned(), other.to_owned()));
        self
    }

    /// An archive and a bill of materials for one more platform.
    pub fn with_platform(mut self, platform: Platform) -> Self {
        self.platforms.insert(platform);
        self
    }

    /// No archive, no bill of materials and no image for a platform, in the files and the sheet.
    pub fn without_platform(mut self, platform: Platform) -> Self {
        self.platforms.remove(&platform);
        self.images.remove(&platform);
        self
    }

    /// The OCI image layout archive of a Linux platform, listed in the sheet and the checksums.
    pub fn with_image(mut self, platform: Platform) -> Self {
        self.images.insert(platform);
        self
    }

    /// One more regular file in the archive of a platform, at a path written as given, `../x`
    /// or `/etc/x` included.
    pub fn with_archive_entry(self, platform: Platform, path: &str, content: &[u8]) -> Self {
        self.with_archive_change(platform, ArchiveChange::Entry(Entry::file(path, content, false)))
    }

    /// A symbolic link in the archive of a platform, for example to `/usr/bin`.
    pub fn with_archive_link(self, platform: Platform, path: &str, target: &str) -> Self {
        let kind = crate::archive::EntryKind::Link {
            target: target.to_owned(),
        };
        let entry = Entry {
            path: path.to_owned(),
            kind,
        };
        self.with_archive_change(platform, ArchiveChange::Entry(entry))
    }

    /// Every file of the archive of a platform inside one enclosing directory, such as
    /// `ceyx-0.2.0/`.
    pub fn with_enclosing_directory(self, platform: Platform, directory: &str) -> Self {
        let change = ArchiveChange::EnclosingDirectory(directory.trim_end_matches('/').to_owned());
        self.with_archive_change(platform, change)
    }

    /// The archive of a platform without one of its files, by its path in the archive.
    pub fn without_archive_file(self, platform: Platform, path: &str) -> Self {
        self.with_archive_change(platform, ArchiveChange::WithoutFile(path.to_owned()))
    }

    /// The archive of a platform without the licence of the module.
    pub fn without_license(self, platform: Platform) -> Self {
        self.without_archive_file(platform, LICENSE_FILE)
    }

    /// The archive of a platform without the notices of the third-party components.
    pub fn without_notices(self, platform: Platform) -> Self {
        self.without_archive_file(platform, NOTICES_FILE)
    }

    /// The archive of a platform without a program of the sheet, named without `.exe`.
    pub fn without_program(self, platform: Platform, program: &str) -> Self {
        let file = platform.program_file(program);
        self.without_archive_file(platform, &file)
    }

    fn with_archive_change(mut self, platform: Platform, change: ArchiveChange) -> Self {
        self.archive_changes.push((platform, change));
        self
    }

    /// The bill of materials of a platform declaring another CycloneDX version, such as `1.4`.
    pub fn with_bill_spec_version(mut self, platform: Platform, spec_version: &str) -> Self {
        let change = BillChange::SpecVersion(spec_version.to_owned());
        self.bill_changes.push((platform, change));
        self
    }

    /// The bill of materials of a platform with a component without a licence: the invented
    /// library `invented-library`.
    pub fn with_bill_component_without_license(mut self, platform: Platform) -> Self {
        self.bill_changes.push((platform, BillChange::ComponentWithoutLicense));
        self
    }
}
