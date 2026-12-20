//! The fixture releases of ENG-2.3: invented module releases under C6 1.0, built by the tests,
//! byte-identical for the same builder, and one method per way to break a rule.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_test_fixtures::{LICENSE_FILE, NOTICES_FILE, Platform, Release, ReleaseFiles, Signer};
use serde_json::{Value, json};
use std::io::Read;

fn build(release: Release) -> ReleaseFiles {
    release.build().expect("a fixture release")
}

/// Every entry of a tar archive, gzip-compressed or not: its path, mode, time and content.
fn tar_entries(bytes: &[u8], compressed: bool) -> Vec<(String, u32, u64, Vec<u8>)> {
    let reader: Box<dyn Read + '_> = if compressed {
        Box::new(flate2::read::GzDecoder::new(bytes))
    } else {
        Box::new(bytes)
    };
    let mut archive = tar::Archive::new(reader);
    let entries = archive.entries().expect("a tar archive");
    entries
        .map(|entry| {
            let mut entry = entry.expect("an entry");
            let path = String::from_utf8(entry.path_bytes().into_owned()).expect("a UTF-8 path");
            let header = entry.header().clone();
            let mut content = Vec::new();
            entry.read_to_end(&mut content).expect("its content");
            let mode = header.mode().expect("a mode");
            (path, mode, header.mtime().expect("a time"), content)
        })
        .collect()
}

fn zip_entries(bytes: &[u8]) -> Vec<(String, Option<u32>, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip archive");
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).expect("an entry");
            let mut content = Vec::new();
            file.read_to_end(&mut content).expect("its content");
            (file.name().expect("a name").into_owned(), file.unix_mode(), content)
        })
        .collect()
}

fn paths(files: &ReleaseFiles, platform: Platform) -> Vec<String> {
    let bytes = files.get(&files.archive_name(platform)).expect("the archive");
    if platform.is_windows() {
        zip_entries(bytes).into_iter().map(|(path, _, _)| path).collect()
    } else {
        tar_entries(bytes, true).into_iter().map(|(path, ..)| path).collect()
    }
}

fn sheet(files: &ReleaseFiles) -> Value {
    serde_json::from_slice(files.get(&files.sheet_name()).expect("the sheet")).expect("JSON")
}

fn sha256(bytes: &[u8]) -> String {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn eng_2_3_a_tool_release_has_every_file_of_c6_1_0() {
    let files = build(Release::tool());
    assert_eq!(
        files.names(),
        [
            "menura-1.7.0-linux-x86-64.cdx.json",
            "menura-1.7.0-linux-x86-64.tar.gz",
            "menura-1.7.0-macos-arm64.cdx.json",
            "menura-1.7.0-macos-arm64.tar.gz",
            "menura-1.7.0-macos-x86-64.cdx.json",
            "menura-1.7.0-macos-x86-64.tar.gz",
            "menura-1.7.0-release.json",
            "menura-1.7.0-sha256sums.txt",
            "menura-1.7.0-windows-x86-64.cdx.json",
            "menura-1.7.0-windows-x86-64.zip",
        ]
    );
}

#[test]
fn dlv_14_16_a_release_of_ornis_has_every_file_of_c6_1_0_for_every_platform() {
    let files = build(Release::ornis());
    let names = files.names();
    assert_eq!(names.len(), 12);
    for platform in ["linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64"] {
        assert!(
            names.contains(&format!("ornis-0.1.0-{platform}.tar.gz").as_str()),
            "{platform}"
        );
    }
    assert!(names.contains(&"ornis-0.1.0-windows-x86-64.zip"));
    let sheet_of_ornis = sheet(&files);
    assert_eq!(sheet_of_ornis["module"], "ornis");
    assert_eq!(sheet_of_ornis["platforms"].as_array().map(Vec::len), Some(5));
}

#[test]
fn eng_2_3_the_same_builder_gives_byte_identical_files() {
    let release = Release::service()
        .with_image(Platform::LinuxX64)
        .with_platform(Platform::LinuxArm64);
    assert_eq!(build(release.clone()), build(release));
}

#[test]
fn eng_2_3_the_files_are_the_same_on_every_platform() {
    let files = build(Release::service().with_image(Platform::LinuxX64));
    let checksums = files.get(&files.checksums_name()).expect("the checksums");
    assert_eq!(
        sha256(checksums),
        "511aeb7d0e616befd412acb69542d84bb4c8a6208322c12776b97d8dd9673e74",
        "{}",
        String::from_utf8_lossy(checksums)
    );
}

#[test]
fn eng_2_3_archives_hold_the_programs_the_licence_and_the_notices_at_their_root() {
    let files = build(Release::tool());
    assert_eq!(
        paths(&files, Platform::LinuxX64),
        ["menura", "menura-mcp", LICENSE_FILE, NOTICES_FILE]
    );
    assert_eq!(
        paths(&files, Platform::WindowsX64),
        ["menura.exe", "menura-mcp.exe", LICENSE_FILE, NOTICES_FILE]
    );
}

#[test]
fn eng_2_3_archive_entries_have_fixed_times_and_modes() {
    let files = build(Release::tool());
    let tar = tar_entries(
        files
            .get(&files.archive_name(Platform::MacosArm64))
            .expect("the archive"),
        true,
    );
    let modes: Vec<(u32, u64)> = tar.iter().map(|(_, mode, time, _)| (*mode, *time)).collect();
    let fixed = 1_767_225_600;
    assert_eq!(modes, [(0o755, fixed), (0o755, fixed), (0o644, fixed), (0o644, fixed)]);
    let zip = zip_entries(
        files
            .get(&files.archive_name(Platform::WindowsX64))
            .expect("the archive"),
    );
    let modes: Vec<Option<u32>> = zip.iter().map(|(_, mode, _)| mode.map(|mode| mode & 0o777)).collect();
    assert_eq!(modes, [Some(0o755), Some(0o755), Some(0o644), Some(0o644)]);
}

#[test]
fn eng_2_3_the_sheet_lists_every_file_with_its_sha256_and_size() {
    let files = build(Release::service().with_image(Platform::LinuxX64));
    let sheet = sheet(&files);
    assert_eq!(sheet["version"], "0.9.0");
    assert_eq!(sheet["source"]["tag"], "v0.9.0");
    let entries = sheet["files"].as_array().expect("files");
    assert_eq!(entries.len(), 9);
    for entry in entries {
        let name = entry["name"].as_str().expect("a name");
        let content = files.get(name).expect("a listed file is present");
        assert_eq!(entry["sha256"], sha256(content), "{name}");
        assert_eq!(entry["size"], content.len(), "{name}");
    }
}

#[test]
fn eng_2_3_the_checksums_list_every_file_but_themselves() {
    let files = build(Release::tool());
    let text = String::from_utf8(files.get(&files.checksums_name()).expect("checksums").to_vec()).expect("text");
    let expected: String = files
        .iter()
        .filter(|(name, _)| *name != files.checksums_name())
        .map(|(name, content)| format!("{}  {name}\n", sha256(content)))
        .collect();
    assert_eq!(text, expected);
}

#[test]
fn eng_2_3_a_bill_of_materials_in_cyclonedx_1_5_per_archive() {
    let files = build(Release::tool());
    let bill: Value =
        serde_json::from_slice(files.get(&files.bill_name(Platform::LinuxX64)).expect("bill")).expect("JSON");
    assert_eq!(bill["bomFormat"], "CycloneDX");
    assert_eq!(bill["specVersion"], "1.5");
    let components = bill["components"].as_array().expect("components");
    assert!(
        components
            .iter()
            .all(|component| component["licenses"][0]["expression"].is_string())
    );
    let broken = build(
        Release::tool()
            .with_bill_spec_version(Platform::LinuxX64, "1.4")
            .with_bill_component_without_license(Platform::LinuxX64),
    );
    let bill: Value =
        serde_json::from_slice(broken.get(&broken.bill_name(Platform::LinuxX64)).expect("bill")).expect("JSON");
    assert_eq!(bill["specVersion"], "1.4");
    let library = bill["components"]
        .as_array()
        .and_then(|list| list.last())
        .expect("a library");
    assert_eq!(library["licenses"], Value::Null);
}

#[test]
fn eng_2_3_an_image_holds_the_program_of_the_archive() {
    let files = build(Release::service().with_image(Platform::LinuxX64));
    let layout = tar_entries(
        files.get(&files.image_name(Platform::LinuxX64)).expect("the image"),
        false,
    );
    assert_eq!(layout[0].0, "oci-layout");
    assert_eq!(layout[1].0, "index.json");
    let entry = sheet(&files)["files"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["role"] == "image").cloned())
        .expect("an image entry");
    assert_eq!(entry["program_path"], "/usr/local/bin/accipiter");
    assert_eq!(entry["user"], "65532:65532");
    let program = tar_entries(
        files.get(&files.archive_name(Platform::LinuxX64)).expect("archive"),
        true,
    )
    .into_iter()
    .find(|(path, ..)| path == "accipiter")
    .expect("the main program")
    .3;
    let layer_found = layout
        .iter()
        .filter(|(path, ..)| path.starts_with("blobs/sha256/"))
        .filter(|(_, _, _, content)| content.starts_with(&[0x1f, 0x8b]))
        .flat_map(|(_, _, _, content)| tar_entries(content, true))
        .any(|(path, _, _, content)| path == "usr/local/bin/accipiter" && content == program);
    assert!(layer_found);
}

#[test]
fn eng_2_3_an_image_with_another_program_or_another_user() {
    let release = Release::service()
        .with_image(Platform::LinuxX64)
        .with_image_program(Platform::LinuxX64, b"another program\n")
        .with_image_user(Platform::LinuxX64, "0:0");
    let files = build(release);
    let layout = tar_entries(
        files.get(&files.image_name(Platform::LinuxX64)).expect("the image"),
        false,
    );
    let blobs: Vec<&Vec<u8>> = layout
        .iter()
        .filter(|(path, ..)| path.starts_with("blobs/sha256/"))
        .map(|(_, _, _, content)| content)
        .collect();
    let program = blobs
        .iter()
        .filter(|content| content.starts_with(&[0x1f, 0x8b]))
        .flat_map(|content| tar_entries(content, true))
        .find(|(path, ..)| path == "usr/local/bin/accipiter")
        .expect("the program")
        .3;
    assert_eq!(program, b"another program\n");
    let users: Vec<Value> = blobs
        .iter()
        .filter_map(|content| serde_json::from_slice::<Value>(content).ok())
        .filter_map(|document| document.get("config").and_then(|config| config.get("User")).cloned())
        .collect();
    assert_eq!(users, [json!("0:0")]);
    let entry = sheet(&files)["files"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["role"] == "image").cloned())
        .expect("an image entry");
    assert_eq!(entry["user"], "65532:65532");
}

#[test]
fn eng_2_3_a_missing_and_an_extra_platform() {
    let files = build(
        Release::tool()
            .without_platform(Platform::WindowsX64)
            .with_platform(Platform::LinuxArm64),
    );
    assert!(files.get(&files.archive_name(Platform::WindowsX64)).is_none());
    assert!(files.get(&files.archive_name(Platform::LinuxArm64)).is_some());
    assert_eq!(
        sheet(&files)["platforms"],
        json!(["linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64"])
    );
}

#[test]
fn eng_2_3_unsafe_and_enclosed_archive_entries() {
    let files = build(
        Release::tool()
            .with_archive_entry(Platform::LinuxX64, "../x", b"x")
            .with_archive_link(Platform::MacosX64, "bin", "/usr/bin")
            .with_enclosing_directory(Platform::MacosArm64, "menura-1.7.0/")
            .with_archive_entry(Platform::WindowsX64, "../x", b"x"),
    );
    assert!(paths(&files, Platform::LinuxX64).contains(&"../x".to_owned()));
    assert!(paths(&files, Platform::WindowsX64).contains(&"../x".to_owned()));
    assert!(paths(&files, Platform::MacosX64).contains(&"bin".to_owned()));
    let enclosed = paths(&files, Platform::MacosArm64);
    assert_eq!(enclosed[0], "menura-1.7.0/");
    assert!(enclosed.iter().all(|path| path.starts_with("menura-1.7.0/")));
}

#[test]
fn eng_2_3_an_archive_without_a_program_the_licence_or_the_notices() {
    let files = build(
        Release::tool()
            .without_program(Platform::WindowsX64, "menura-mcp")
            .without_license(Platform::LinuxX64)
            .without_notices(Platform::MacosX64),
    );
    assert_eq!(
        paths(&files, Platform::WindowsX64),
        ["menura.exe", LICENSE_FILE, NOTICES_FILE]
    );
    assert!(!paths(&files, Platform::LinuxX64).contains(&LICENSE_FILE.to_owned()));
    assert!(!paths(&files, Platform::MacosX64).contains(&NOTICES_FILE.to_owned()));
}

#[test]
fn eng_2_3_changes_of_the_sheet() {
    let files = build(
        Release::service()
            .with_sheet_value("/homepage", json!("https://example.com"))
            .without_sheet_value("/stop_seconds")
            .without_sheet_entry("accipiter-0.9.0-linux-x86-64.cdx.json")
            .with_wrong_sheet_sha256("accipiter-0.9.0-linux-x86-64.tar.gz"),
    );
    let sheet = sheet(&files);
    assert_eq!(sheet["homepage"], "https://example.com");
    assert_eq!(sheet["stop_seconds"], Value::Null);
    let entries = sheet["files"].as_array().expect("files");
    assert_eq!(entries.len(), 7);
    let archive = entries
        .iter()
        .find(|entry| entry["name"] == "accipiter-0.9.0-linux-x86-64.tar.gz");
    assert_eq!(archive.expect("the archive")["sha256"], "0".repeat(64));
    assert!(
        Release::tool()
            .with_sheet_value("/no/such/place", json!(1))
            .build()
            .is_err()
    );
    let raw = build(Release::tool().with_sheet_bytes(b"\xef\xbb\xbf{}"));
    assert_eq!(raw.get(&raw.sheet_name()), Some(&b"\xef\xbb\xbf{}"[..]));
}

#[test]
fn eng_2_3_changes_of_the_checksums() {
    let files = build(Release::tool().with_checksums_upper_case().with_checksums_unsorted());
    let text = String::from_utf8(files.get(&files.checksums_name()).expect("checksums").to_vec()).expect("text");
    let names: Vec<&str> = text.lines().filter_map(|line| line.split("  ").nth(1)).collect();
    assert!(names.windows(2).all(|pair| pair[0] > pair[1]));
    assert!(
        text.lines()
            .all(|line| !line[..64].bytes().any(|byte| byte.is_ascii_lowercase()))
    );
    let wrong = build(Release::tool().with_wrong_checksum("menura-1.7.0-release.json"));
    let line = String::from_utf8(wrong.get(&wrong.checksums_name()).expect("checksums").to_vec()).expect("text");
    let sheet_digest = sha256(wrong.get(&wrong.sheet_name()).expect("sheet"));
    assert!(!line.contains(&sheet_digest));
}

#[test]
fn eng_2_3_attached_removed_and_renamed_files() {
    let files = build(
        Release::tool()
            .with_attached_file("menura-1.7.0-openapi.yaml", b"openapi: 3.1.0\n")
            .with_attached_file_in_checksums("menura-1.7.0-openapi.yaml")
            .without_file("menura-1.7.0-macos-arm64.cdx.json")
            .with_file_renamed(
                "menura-1.7.0-linux-x86-64.tar.gz",
                "mergus-0.8.0-x86_64-unknown-linux-musl.tar.gz",
            ),
    );
    assert_eq!(files.get("menura-1.7.0-openapi.yaml"), Some(&b"openapi: 3.1.0\n"[..]));
    assert!(files.get("menura-1.7.0-macos-arm64.cdx.json").is_none());
    assert!(files.get("mergus-0.8.0-x86_64-unknown-linux-musl.tar.gz").is_some());
    let checksums = String::from_utf8(files.get(&files.checksums_name()).expect("checksums").to_vec()).expect("text");
    assert!(checksums.contains("  menura-1.7.0-openapi.yaml\n"));
    assert!(checksums.contains("  menura-1.7.0-macos-arm64.cdx.json\n"));
}

#[test]
fn eng_2_3_another_version_everywhere() {
    let files = build(Release::tool().with_version("1.8.0-rc.1"));
    assert_eq!(files.sheet_name(), "menura-1.8.0-rc.1-release.json");
    assert_eq!(sheet(&files)["source"]["tag"], "v1.8.0-rc.1");
}

#[test]
fn eng_2_3_files_are_written_into_a_directory_the_test_gives() {
    let directory = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("eng_2_3_written");
    std::fs::create_dir_all(&directory).expect("a directory");
    let files = build(Release::tool());
    files.write_to(&directory).expect("written");
    for (name, content) in files.iter() {
        assert_eq!(std::fs::read(directory.join(name)).expect("a written file"), content);
    }
}

fn signer() -> Signer {
    Signer::new(
        "https://github.com/invented-owner/accipiter",
        ".github/workflows/release.yml",
        1_000_001,
        1_000_000,
    )
}

fn bundle(files: &ReleaseFiles, name: &str) -> Value {
    let bundle = files.get(&format!("{name}.sigstore.json")).expect("the signature");
    serde_json::from_slice::<Value>(bundle).expect("JSON")["invented_test_bundle"].clone()
}

#[test]
fn eng_2_3_a_signed_release_has_a_signature_for_every_file() {
    let files = build(Release::service().with_image(Platform::LinuxX64).signed_by(signer()));
    let signed: Vec<&str> = files
        .names()
        .into_iter()
        .filter(|name| !name.ends_with(".sigstore.json"))
        .collect();
    assert_eq!(signed.len(), 11);
    for name in signed {
        let bundle = bundle(&files, name);
        assert_eq!(bundle["subject"]["name"], name);
        assert_eq!(bundle["subject"]["sha256"], sha256(files.get(name).expect("the file")));
        assert_eq!(
            bundle["signer"]["subject"],
            "https://github.com/invented-owner/accipiter/.github/workflows/release.yml@refs/tags/v0.9.0"
        );
        assert_eq!(bundle["signer"]["repository_identifier"], "1000001");
        assert_eq!(bundle["signer"]["owner_identifier"], "1000000");
    }
    assert!(
        build(Release::service())
            .names()
            .iter()
            .all(|name| !name.ends_with(".sigstore.json"))
    );
}

#[test]
fn eng_2_3_changes_of_the_signatures() {
    let files = build(Release::tool().signed_by(signer()));
    let archive = files.archive_name(Platform::LinuxX64);
    let bill = files.bill_name(Platform::LinuxX64);
    let other = signer().with_reference("refs/heads/main").with_repository_identifier(7);
    let changed = build(
        Release::tool()
            .signed_by(signer())
            .without_signature(&files.sheet_name())
            .with_signature_signed_by(&bill, other)
            .with_signature_subject_of(&archive, &bill),
    );
    assert!(changed.get(&format!("{}.sigstore.json", files.sheet_name())).is_none());
    let by_other = bundle(&changed, &bill);
    assert_eq!(
        by_other["signer"]["subject"],
        "https://github.com/invented-owner/accipiter/.github/workflows/release.yml@refs/heads/main"
    );
    assert_eq!(by_other["signer"]["repository_identifier"], "7");
    assert_eq!(bundle(&changed, &archive)["subject"]["name"], bill.as_str());
}

#[test]
fn eng_2_3_elf_programs_on_linux_only() {
    let files = build(Release::tool().with_elf_programs());
    let linux = tar_entries(files.get(&files.archive_name(Platform::LinuxX64)).expect("linux"), true);
    let program = linux.iter().find(|entry| entry.0 == "menura").expect("the program");
    assert!(program.3.starts_with(b"\x7fELF"));
    let macos = tar_entries(
        files.get(&files.archive_name(Platform::MacosArm64)).expect("macos"),
        true,
    );
    let program = macos.iter().find(|entry| entry.0 == "menura").expect("the program");
    assert!(program.3.starts_with(b"invented program"));
    assert_ne!(build(Release::tool()), files);
}
