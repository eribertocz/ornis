//! Safe reading of the archives of a release (DLV-3.5, DLV-14.4), with the test cases 6 and 7 of
//! `spec/delivery/contract.md` and the test case 5 of `spec/delivery/check.md`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

mod support;

use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, layout_findings, read_tar_gzip, read_zip};
use ornis_findings::{Code, ReleaseFileName, Rule};
use ornis_test_fixtures::{LICENSE_FILE, NOTICES_FILE, Platform, Release};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use support::{Format, list};

fn archive(release: Release, platform: Platform) -> (Format, Vec<u8>) {
    let files = release.build().expect("a fixture release");
    let bytes = files.get(&files.archive_name(platform)).expect("the archive").to_vec();
    let format = if platform.is_windows() {
        Format::Zip
    } else {
        Format::TarGzip
    };
    (format, bytes)
}

fn unsafe_path(result: Result<Vec<Entry>, ArchiveError>) -> String {
    match result {
        Err(ArchiveError::Unsafe(path)) => path,
        other => panic!("not refused as unsafe: {other:?}"),
    }
}

fn name(text: &str) -> ReleaseFileName {
    ReleaseFileName::new(text).expect("a name")
}

#[test]
fn dlv_3_5_the_archives_of_a_fixture_release_are_safe_and_at_their_root() {
    let platforms = [Platform::LinuxX64, Platform::MacosArm64, Platform::WindowsX64];
    for platform in platforms {
        let (format, bytes) = archive(Release::service(), platform);
        let entries = list(format, &bytes).expect("a safe archive");
        let paths: Vec<String> = entries.iter().map(Entry::normalized_path).collect();
        assert!(paths.iter().any(|path| path == LICENSE_FILE), "{paths:?}");
        assert!(paths.iter().any(|path| path == NOTICES_FILE), "{paths:?}");
        assert!(layout_findings(&name("accipiter.tar.gz"), &entries).is_empty());
    }
}

#[test]
fn dlv_3_5_case_7_an_entry_dot_dot_etc_passwd_is_unsafe() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let release = Release::tool().with_archive_entry(platform, "../etc/passwd", b"invented");
        let (format, bytes) = archive(release, platform);
        assert_eq!(unsafe_path(list(format, &bytes)), "../etc/passwd");
    }
}

#[test]
fn dlv_3_5_case_7_a_link_to_usr_bin_is_unsafe() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let release = Release::tool().with_archive_link(platform, "tools", "/usr/bin");
        let (format, bytes) = archive(release, platform);
        assert_eq!(unsafe_path(list(format, &bytes)), "tools");
    }
}

#[test]
fn dlv_3_5_an_absolute_path_is_unsafe() {
    for path in ["/etc/x", "\\etc\\x", "C:/x"] {
        let release = Release::tool().with_archive_entry(Platform::WindowsX64, path, b"invented");
        let (format, bytes) = archive(release, Platform::WindowsX64);
        assert_eq!(unsafe_path(list(format, &bytes)), path);
    }
    let bytes = support::gzip(&support::tar_of_header("/etc/x"));
    assert_eq!(unsafe_path(list(Format::TarGzip, &bytes)), "/etc/x");
}

#[test]
fn dlv_3_5_a_dot_dot_inside_a_path_is_unsafe_even_with_backslashes() {
    for path in ["bin/../../x", "bin/..\\..\\x", "bin/../x"] {
        let release = Release::tool().with_archive_entry(Platform::LinuxX64, path, b"invented");
        let (format, bytes) = archive(release, Platform::LinuxX64);
        assert_eq!(unsafe_path(list(format, &bytes)), path);
    }
}

#[test]
fn dlv_3_5_a_link_outside_the_archive_is_unsafe_and_one_inside_is_not() {
    let outside = Release::tool().with_archive_link(Platform::LinuxX64, "share/doc", "../../x");
    let (format, bytes) = archive(outside, Platform::LinuxX64);
    assert_eq!(unsafe_path(list(format, &bytes)), "share/doc");
    let inside = Release::tool().with_archive_link(Platform::LinuxX64, "share/doc", "../LICENSE");
    let (format, bytes) = archive(inside, Platform::LinuxX64);
    let entries = list(format, &bytes).expect("a link inside the archive");
    let link = entries
        .iter()
        .find(|entry| entry.path() == "share/doc")
        .expect("the link");
    assert_eq!(link.kind(), &EntryKind::SymbolicLink("../LICENSE".to_owned()));
}

#[test]
fn dlv_3_5_case_6_an_enclosing_directory_is_a_layout_finding() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let release = Release::service().with_enclosing_directory(platform, "ceyx-0.2.0/");
        let (format, bytes) = archive(release, platform);
        let entries = list(format, &bytes).expect("a safe archive");
        let findings = layout_findings(&name("ceyx-0.2.0-linux-x86-64.tar.gz"), &entries);
        assert_eq!(findings.len(), 1);
        let finding = findings.first().expect("one finding");
        assert_eq!(finding.code(), Code::ArchiveLayout);
        assert_eq!(finding.rule(), Rule::DLV_3_5);
        assert_eq!(finding.file(), "ceyx-0.2.0-linux-x86-64.tar.gz");
    }
}

#[test]
fn dlv_3_5_entries_written_with_a_dot_prefix_are_at_the_root() {
    let bytes = support::gzip(&support::tar_of(&[
        ("./LICENSE", b"l"),
        ("./NOTICES", b"n"),
        ("./bin/x", b"x"),
    ]));
    let entries = list(Format::TarGzip, &bytes).expect("a safe archive");
    assert!(layout_findings(&name("x.tar.gz"), &entries).is_empty());
}

#[test]
fn dlv_3_5_an_unsafe_entry_is_never_given_to_the_visitor() {
    let release = Release::tool().with_archive_entry(Platform::LinuxX64, "../x", b"invented");
    let (_, bytes) = archive(release, Platform::LinuxX64);
    let mut visited = Vec::new();
    let mut visit = |entry: &Entry, _: &mut dyn Read| {
        visited.push(entry.path().to_owned());
        Ok(())
    };
    let result = read_tar_gzip(bytes.as_slice(), Limits::DLV_14_11, &mut visit);
    assert!(matches!(result, Err(ArchiveError::Unsafe(_))));
    assert!(!visited.iter().any(|path| path.contains("..")), "{visited:?}");
}

#[test]
fn dlv_3_5_an_unsafe_entry_is_an_unsafe_finding() {
    let error = ArchiveError::Unsafe("../x".to_owned());
    let finding = error
        .finding(&name("menura-1.7.0-linux-x86-64.tar.gz"))
        .expect("a finding");
    assert_eq!(finding.code(), Code::ArchiveUnsafe);
    assert_eq!(finding.rule(), Rule::DLV_3_5);
    assert_eq!(finding.file(), "menura-1.7.0-linux-x86-64.tar.gz");
}

#[test]
fn dlv_14_4_every_entry_is_given_with_its_content_without_extraction() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let (_, bytes) = archive(Release::tool(), platform);
        let mut contents = Vec::new();
        let mut visit = |entry: &Entry, content: &mut dyn Read| {
            let mut text = String::new();
            content.read_to_string(&mut text)?;
            contents.push((entry.normalized_path(), text));
            Ok(())
        };
        if platform.is_windows() {
            read_zip(Cursor::new(&bytes), Limits::DLV_14_11, &mut visit).expect("read");
        } else {
            read_tar_gzip(bytes.as_slice(), Limits::DLV_14_11, &mut visit).expect("read");
        }
        let license = contents
            .iter()
            .find(|(path, _)| path == LICENSE_FILE)
            .expect("the licence");
        assert_eq!(license.1, "Invented licence of menura.\n");
    }
}

fn scratch_directory() -> PathBuf {
    let directory = std::env::temp_dir().join(format!("ornis-archive-{}", std::process::id()));
    let inner = directory.join("check");
    std::fs::create_dir_all(&inner).expect("a scratch directory");
    inner
}

fn listing(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .expect("a directory")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn dlv_14_4_case_5_a_dot_dot_x_entry_is_reported_and_nothing_is_written() {
    let release = Release::tool().with_archive_entry(Platform::LinuxX64, "../x", b"invented");
    let (_, bytes) = archive(release, Platform::LinuxX64);
    let directory = scratch_directory();
    let file = directory.join("menura-1.7.0-linux-x86-64.tar.gz");
    std::fs::write(&file, &bytes).expect("the archive is written by the test");
    let parent = directory.parent().expect("a parent").to_path_buf();
    let (before, before_parent) = (listing(&directory), listing(&parent));
    let opened = std::fs::File::open(&file).expect("the archive opens");
    let result = read_tar_gzip(opened, Limits::DLV_14_11, &mut ornis_archive::list_only);
    let finding = result
        .expect_err("refused")
        .finding(&name("menura-1.7.0-linux-x86-64.tar.gz"));
    assert_eq!(finding.map(|finding| finding.code()), Some(Code::ArchiveUnsafe));
    assert_eq!(listing(&directory), before);
    assert_eq!(listing(&parent), before_parent);
    assert!(!parent.join("x").exists());
    std::fs::remove_dir_all(parent).expect("the scratch directory is removed");
}

#[test]
fn dlv_14_4_the_reader_has_no_access_to_the_file_system() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(sources).expect("the sources") {
        let path = entry.expect("a source").path();
        let text = std::fs::read_to_string(&path).expect("a source file");
        for forbidden in ["std::fs", "File::", "OpenOptions", "std::path", "create_dir", "unpack"] {
            assert!(!text.contains(forbidden), "{} uses {forbidden}", path.display());
        }
    }
}

fn layout_codes(format: Format, bytes: &[u8]) -> Vec<Code> {
    let entries = list(format, bytes).expect("a safe archive");
    layout_findings(&name("ceyx-0.2.0-linux-x86-64.tar.gz"), &entries)
        .iter()
        .map(|finding| finding.code())
        .collect()
}

#[test]
fn dlv_3_5_case_16_an_archive_with_license_and_without_notices_is_a_layout_finding() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let (format, bytes) = archive(Release::service().without_notices(platform), platform);
        assert_eq!(layout_codes(format, &bytes), vec![Code::ArchiveLayout]);
    }
}

#[test]
fn dlv_3_5_an_archive_without_license_is_a_layout_finding() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let (format, bytes) = archive(Release::service().without_license(platform), platform);
        assert_eq!(layout_codes(format, &bytes), vec![Code::ArchiveLayout]);
    }
}

#[test]
fn dlv_3_5_case_17_license_txt_instead_of_license_is_a_layout_finding() {
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let release = Release::service().without_license(platform).with_archive_entry(
            platform,
            "LICENSE.txt",
            b"invented licence",
        );
        let (format, bytes) = archive(release, platform);
        assert_eq!(layout_codes(format, &bytes), vec![Code::ArchiveLayout]);
    }
}

#[test]
fn dlv_3_5_the_license_and_the_notices_have_exactly_these_names_at_the_root() {
    let cases: [&[(&str, &[u8])]; 4] = [
        &[("license", b"l"), ("NOTICES", b"n")],
        &[("LICENSE", b"l"), ("NOTICES.md", b"n")],
        &[("doc/LICENSE", b"l"), ("NOTICES", b"n")],
        &[("LICENSE", b"l"), ("doc/NOTICES", b"n")],
    ];
    for files in cases {
        let bytes = support::gzip(&support::tar_of(files));
        assert_eq!(
            layout_codes(Format::TarGzip, &bytes),
            vec![Code::ArchiveLayout],
            "{files:?}"
        );
        let bytes = support::zip_of(files);
        assert_eq!(
            layout_codes(Format::Zip, &bytes),
            vec![Code::ArchiveLayout],
            "{files:?}"
        );
    }
}

#[test]
fn dlv_3_5_a_license_that_is_a_link_is_not_the_regular_file_license() {
    let mut builder = tar::Builder::new(Vec::new());
    let mut notices = support::header("NOTICES", 1);
    notices.set_cksum();
    builder.append(&notices, &b"n"[..]).expect("an entry");
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_path("LICENSE").expect("a path");
    link.set_link_name("NOTICES").expect("a target");
    link.set_size(0);
    link.set_cksum();
    builder.append(&link, std::io::empty()).expect("an entry");
    let bytes = support::gzip(&builder.into_inner().expect("a tar"));
    assert_eq!(layout_codes(Format::TarGzip, &bytes), vec![Code::ArchiveLayout]);
}

#[test]
fn dlv_3_5_other_license_files_besides_license_and_notices_are_allowed() {
    let files: &[(&str, &[u8])] = &[
        ("LICENSE", b"l"),
        ("NOTICES", b"n"),
        ("LICENSE-APACHE", b"a"),
        ("licenses/LICENSE.txt", b"t"),
    ];
    assert!(layout_codes(Format::TarGzip, &support::gzip(&support::tar_of(files))).is_empty());
    assert!(layout_codes(Format::Zip, &support::zip_of(files)).is_empty());
}

#[test]
fn dlv_3_5_an_enclosing_directory_is_one_layout_finding_per_archive() {
    let release = Release::service().with_enclosing_directory(Platform::LinuxX64, "ceyx-0.2.0/");
    let (format, bytes) = archive(release, Platform::LinuxX64);
    assert_eq!(layout_codes(format, &bytes), vec![Code::ArchiveLayout]);
}
