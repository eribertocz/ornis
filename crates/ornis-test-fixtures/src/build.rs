//! How a fixture release is built: archives, bills of materials and images, then the sheet that
//! lists them, then the checksums of everything.

use crate::archive::{self, Entry, EntryKind};
use crate::bill;
use crate::checksums::{self, sha256_hex};
use crate::elf;
use crate::error::FixtureError;
use crate::files::ReleaseFiles;
use crate::image::{self, ImageContent, PROGRAM_DIRECTORY, USER};
use crate::platform::Platform;
use crate::release::{ArchiveChange, ChecksumsChange, ImageChange, Release};
use crate::sheet::{self, FileEntry, ImageEntry};
use crate::signature::{self, SignatureChange};
use crate::{LICENSE_FILE, NOTICES_FILE};
use std::collections::BTreeMap;

/// The content of an invented program: a small text, or a minimal ELF program holding that text
/// on Linux when the test asks for one.
fn program_content(release: &Release, program: &str, version: &str, platform: Platform) -> Vec<u8> {
    let text = format!("invented program {program} {version} for {}\n", platform.as_str()).into_bytes();
    if release.elf_programs && platform.is_linux() {
        elf::program(&text, platform == Platform::LinuxArm64)
    } else {
        text
    }
}

/// The entries of the archive of a platform: the programs, the licence and the notices at the
/// root, then changed as the test asked.
fn archive_entries(
    release: &Release,
    module: &str,
    version: &str,
    programs: &[String],
    platform: Platform,
) -> Vec<Entry> {
    let mut entries: Vec<Entry> = programs
        .iter()
        .map(|program| {
            let content = program_content(release, program, version, platform);
            Entry::file(platform.program_file(program), content, true)
        })
        .collect();
    entries.push(Entry::file(
        LICENSE_FILE,
        format!("Invented licence of {module}.\n"),
        false,
    ));
    entries.push(Entry::file(
        NOTICES_FILE,
        format!("Invented notices of {module}.\n"),
        false,
    ));
    let changes = release.archive_changes.iter().filter(|(of, _)| *of == platform);
    for (_, change) in changes {
        match change {
            ArchiveChange::Entry(entry) => entries.push(entry.clone()),
            ArchiveChange::WithoutFile(path) => entries.retain(|entry| entry.path != *path),
            ArchiveChange::EnclosingDirectory(directory) => {
                for entry in &mut entries {
                    entry.path = format!("{directory}/{}", entry.path);
                }
                let kind = EntryKind::Directory;
                entries.insert(
                    0,
                    Entry {
                        path: format!("{directory}/"),
                        kind,
                    },
                );
            }
        }
    }
    entries
}

fn archive_bytes(platform: Platform, entries: &[Entry]) -> Result<Vec<u8>, FixtureError> {
    if platform.is_windows() {
        archive::zip(entries)
    } else {
        archive::tar_gzip(entries)
    }
}

fn entry(name: String, role: &'static str, platform: Platform, content: &[u8]) -> FileEntry {
    FileEntry {
        name,
        role,
        platform,
        content_sha256: sha256_hex(content),
        size: content.len(),
        image: None,
    }
}

/// The content of the image of a platform: the main program of the archive and the user of the
/// sheet, then changed as the test asked.
fn image_content<'a>(release: &'a Release, platform: Platform, main: &'a str, version: &str) -> ImageContent<'a> {
    let mut content = program_content(release, main, version, platform);
    let mut user = USER.to_owned();
    let mut layers = Vec::new();
    let mut corrupt = Vec::new();
    let mut rewrites = Vec::new();
    let mut entries = Vec::new();
    let changes = release.image_changes.iter().filter(|(of, _)| *of == platform);
    for (_, change) in changes {
        match change {
            ImageChange::Program(program) => content.clone_from(program),
            ImageChange::User(changed) => user.clone_from(changed),
            ImageChange::Layer(layer) => layers.push(layer),
            ImageChange::Corrupt(part) => corrupt.push(*part),
            ImageChange::Rewrite(document, text, by) => rewrites.push((*document, text.as_str(), by.as_str())),
            ImageChange::Entry(entry) => entries.push(entry.clone()),
        }
    }
    ImageContent {
        program: main,
        content,
        user,
        layers,
        corrupt,
        rewrites,
        entries,
    }
}

/// Adds the archive and the bill of materials of every platform, and every image.
fn add_platform_files(
    release: &Release,
    programs: &[String],
    files: &mut ReleaseFiles,
    entries: &mut Vec<FileEntry>,
) -> Result<(), FixtureError> {
    let (module, version) = (files.module().to_owned(), files.version().to_owned());
    for platform in release.platforms.iter().copied() {
        let archive = archive_bytes(
            platform,
            &archive_entries(release, &module, &version, programs, platform),
        )?;
        entries.push(entry(files.archive_name(platform), "archive", platform, &archive));
        files.insert(files.archive_name(platform), archive);
        let changes: Vec<_> = release
            .bill_changes
            .iter()
            .filter(|(of, _)| *of == platform)
            .map(|(_, change)| change)
            .collect();
        let bill = bill::render(&module, &version, programs, &changes);
        entries.push(entry(files.bill_name(platform), "bill_of_materials", platform, &bill));
        files.insert(files.bill_name(platform), bill);
    }
    let main = programs.first().cloned().unwrap_or_default();
    for platform in release.images.iter().copied() {
        let held = image_content(release, platform, &main, &version);
        let built = image::build(platform, &version, &held)?;
        let mut image_entry = entry(files.image_name(platform), "image", platform, &built.bytes);
        image_entry.image = Some(ImageEntry {
            digest: built.manifest_digest,
            program_path: format!("{PROGRAM_DIRECTORY}/{main}"),
            user: USER,
        });
        entries.push(image_entry);
        files.insert(files.image_name(platform), built.bytes);
    }
    Ok(())
}

/// The signature of every file built so far, when the release is signed, then changed as the
/// test asked.
fn add_signatures(release: &Release, files: &mut ReleaseFiles) {
    let Some(signer) = &release.signer else {
        return;
    };
    let version = files.version().to_owned();
    let signed: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, content)| (name.to_owned(), content.to_vec()))
        .collect();
    for (name, content) in &signed {
        let mut by = signer;
        let mut subject = (name.as_str(), content.as_slice());
        let mut present = true;
        for change in &release.signature_changes {
            match change {
                SignatureChange::Without(of) if of == name => present = false,
                SignatureChange::SignedBy(of, other) if of == name => by = other,
                SignatureChange::SubjectOf(of, other) if of == name => {
                    if let Some((other, other_content)) = signed.iter().find(|(signed, _)| signed == other) {
                        subject = (other.as_str(), other_content.as_slice());
                    }
                }
                _ => {}
            }
        }
        if present {
            let bundle = signature::bundle(by, &version, subject.0, subject.1);
            files.insert(format!("{name}.sigstore.json"), bundle);
        }
    }
}

/// Every file of the release.
pub(crate) fn build(release: &Release) -> Result<ReleaseFiles, FixtureError> {
    let example = release.example.sheet(release.module.as_deref())?;
    let module = sheet::text(&example, "module");
    let version = release
        .version
        .clone()
        .unwrap_or_else(|| sheet::text(&example, "version"));
    let programs = sheet::programs(&example);
    let mut files = ReleaseFiles::new(module, version.clone(), BTreeMap::new());
    let mut entries = Vec::new();
    add_platform_files(release, &programs, &mut files, &mut entries)?;
    let platforms: Vec<Platform> = release.platforms.iter().copied().collect();
    let sheet = sheet::render(example, &version, &platforms, &entries, &release.sheet_changes)?;
    files.insert(files.sheet_name(), sheet);
    let mut listed: BTreeMap<String, &[u8]> = files.iter().map(|(name, content)| (name.to_owned(), content)).collect();
    for (name, content) in &release.attached {
        if release
            .checksums_changes
            .contains(&ChecksumsChange::Listed(name.clone()))
        {
            listed.insert(name.clone(), content);
        }
    }
    let checksums = checksums::render(&listed, &release.checksums_changes);
    files.insert(files.checksums_name(), checksums);
    add_signatures(release, &mut files);
    for (name, content) in &release.attached {
        files.insert(name.clone(), content.clone());
    }
    for name in &release.removed {
        files.remove(name);
    }
    for (name, new_name) in &release.renamed {
        if let Some(content) = files.remove(name) {
            files.insert(new_name.clone(), content);
        }
    }
    Ok(files)
}
