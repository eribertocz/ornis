//! The programs of a row on the disk (PRC-5.1, INS-1.2, DLV-3.5).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{Module, Version};
use ornis_module::{Hosted, Installation, Layout, Owner, provider_program};
use ornis_release_sheet::SheetReader;
use ornis_services::{DiskRows, Part, RowFiles, Rows, SystemError};
use ornis_test_fixtures::{Platform, Release, ReleaseFiles};
use std::path::{Path, PathBuf};

/// A folder of the tests, deleted when it drops.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ornis-rows-{}-{test}", std::process::id()));
        std::fs::create_dir_all(folder.join("files")).expect("a folder");
        Self(folder)
    }

    /// The part of the invented release `files` for `platform`.
    fn part(&self, files: &ReleaseFiles, platform: Platform) -> Part {
        let name = files.archive_name(platform);
        let archive = self.0.join("files").join(&name);
        std::fs::write(&archive, files.get(&name).expect("an archive")).expect("written");
        let sheet_bytes = files.get(&files.sheet_name()).expect("a sheet").to_vec();
        let reader = SheetReader::new().expect("a schema");
        Part {
            owner: Owner::Module(Module::Accipiter),
            archive,
            sheet: reader.read(&sheet_bytes).expect("valid"),
            sheet_bytes,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

fn files_of(part: &Part) -> RowFiles {
    RowFiles {
        table: b"the table".to_vec(),
        parts: vec![part.clone()],
        provider: None,
    }
}

fn row() -> Version {
    Version::parse("0.3.0").expect("a version")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("readable")
}

#[test]
fn prc_3_1_everybody_reads_the_host_of_the_console_which_goes_when_it_has_none() {
    let folder = Folder::new("console");
    let layout = Layout::linux(&folder.0);
    let rows = DiskRows::new(layout.clone());
    std::fs::create_dir_all(layout.programs_parent()).expect("a folder");
    assert_eq!(rows.publish_console(None), Ok(()));
    for host in ["tejidos-admin.local", "tejidos-admin.local", "admin.bi.example.com"] {
        assert_eq!(rows.publish_console(Some(host)), Ok(()));
        let document: serde_json::Value = serde_json::from_slice(&read(&layout.console())).expect("JSON");
        assert_eq!(document, serde_json::json!({ "version": 1, "host": host }));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = layout.console().metadata().expect("readable").permissions().mode();
            assert_eq!(mode & 0o7777, 0o644);
        }
    }
    assert_eq!(rows.publish_console(None), Ok(()));
    assert!(!layout.console().exists());
}

#[test]
fn prc_5_1_a_row_is_unpacked_whole_and_the_stable_path_leads_to_it() {
    let folder = Folder::new("whole");
    let layout = Layout::linux(&folder.0);
    let rows = DiskRows::new(layout.clone());
    for platform in [Platform::LinuxX64, Platform::WindowsX64] {
        let files = Release::service()
            .with_archive_entry(platform, "share/deep/a.txt", b"text")
            .build();
        let part = folder.part(&files.expect("built"), platform);
        // Again over what an earlier try left.
        std::fs::create_dir_all(layout.row(&row()).join("accipiter")).expect("a folder");
        std::fs::write(layout.row(&row()).join("accipiter/half"), "x").expect("written");
        rows.unpack(&row(), &files_of(&part)).expect("unpacked");
        let own = layout.row(&row()).join("accipiter");
        assert!(!own.join("half").exists());
        assert_eq!(read(&own.join("share/deep/a.txt")), b"text");
        let program = own.join(if platform.is_windows() {
            "accipiter.exe"
        } else {
            "accipiter"
        });
        assert!(program.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| path.metadata().expect("readable").permissions().mode() & 0o7777;
            assert_eq!((mode(&program), mode(&own.join("LICENSE"))), (0o755, 0o644));
            assert_eq!(mode(&own.join("share/deep")), 0o755);
        }
        assert_eq!(rows.sheets(&row()).expect("sheets"), std::slice::from_ref(&part.sheet));
    }
}

/// The program of the bundled provider is a file of its own, for everybody to run, and only when the row brings it.
#[test]
fn idp_4_2_idp_4_3_the_row_has_the_program_of_the_provider_and_its_table() {
    let folder = Folder::new("provider");
    let layout = Layout::linux(&folder.0);
    let rows = DiskRows::new(layout.clone());
    let part = folder.part(&Release::service().build().expect("built"), Platform::LinuxX64);
    let mut files = files_of(&part);
    rows.unpack(&row(), &files).expect("unpacked");
    assert!(!rows.has_provider(&row()));
    let program = folder.0.join("files/pocket-id-linux-amd64");
    std::fs::write(&program, "a program").expect("written");
    files.provider = Some(program);
    rows.unpack(&row(), &files).expect("unpacked");
    assert!(rows.has_provider(&row()));
    let installation = Installation::new(layout.clone(), vec![part.sheet], 1);
    rows.describe(&row(), &installation).expect("described");
    rows.switch(&row()).expect("switched");
    let placed = layout
        .current()
        .join("provider")
        .join(provider_program(layout.system()));
    assert_eq!(read(&placed), b"a program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            placed.metadata().expect("readable").permissions().mode() & 0o7777,
            0o755
        );
    }
    assert_eq!(rows.current_table().expect("readable"), b"the table");
}

#[test]
fn prc_5_1_the_stable_path_has_what_the_service_host_reads() {
    let folder = Folder::new("described");
    let layout = Layout::linux(&folder.0);
    let rows = DiskRows::new(layout.clone());
    let files = Release::service().build().expect("built");
    let part = folder.part(&files, Platform::LinuxX64);
    let installation = Installation::new(layout.clone(), vec![part.sheet.clone()], 1);
    rows.unpack(&row(), &files_of(&part)).expect("unpacked");
    // Twice: a switch to the row that is there changes nothing.
    for _ in 0..2 {
        rows.describe(&row(), &installation).expect("described");
        rows.switch(&row()).expect("switched");
    }
    for service in installation.services() {
        let hosted: Hosted = serde_json::from_slice(&read(&layout.hosted(&service.name))).expect("read");
        assert_eq!(hosted, service.hosted);
    }
    // Deleting follows no link: what the stable path leads to goes once.
    for _ in 0..2 {
        rows.remove_all().expect("removed");
    }
    assert!(!layout.programs().exists());
}

#[test]
fn dlv_3_5_a_link_of_an_archive_is_never_made() {
    let folder = Folder::new("link");
    let layout = Layout::linux(&folder.0);
    let rows = DiskRows::new(layout.clone());
    let files = Release::service()
        .with_archive_link(Platform::LinuxX64, "lib", "accipiter")
        .build();
    let part = folder.part(&files.expect("built"), Platform::LinuxX64);
    let refused = rows.unpack(&row(), &files_of(&part));
    assert!(matches!(refused, Err(SystemError::Failed(_, _))), "{refused:?}");
    assert!(std::fs::symlink_metadata(layout.row(&row()).join("accipiter/lib")).is_err());
    assert!(!layout.current().exists());
}
