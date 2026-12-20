//! The platforms of DLV-2.2, the file names of DLV-3.1 to DLV-3.4 and the program names of
//! DLV-3.6, with the test cases 1 to 5b of `spec/delivery/contract.md`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` and `panic!` outside tests"
)]

use ornis_findings::{Code, Deliverer, DeliveryContract, Module, Rule, Version};
use ornis_release_files::{
    Classified, FileKind, ImagePlatform, NamedFile, Platform, ProgramName, Requirement, classify,
    missing_platform_findings,
};

fn version(text: &str) -> Version {
    Version::parse(text).expect("a valid version")
}

fn named(name: &str) -> NamedFile {
    match classify(name) {
        Ok(Classified::Release(file)) => file,
        other => panic!("{name} is not a release file: {other:?}"),
    }
}

fn archives_of(platforms: &[Platform]) -> Vec<NamedFile> {
    platforms
        .iter()
        .map(|platform| {
            NamedFile::new(
                Deliverer::Module(Module::Ceyx),
                version("0.2.0"),
                FileKind::Archive(*platform),
            )
        })
        .collect()
}

#[test]
fn dlv_2_2_the_platforms_of_c6_1_0_and_their_requirement() {
    let required: Vec<&str> = Platform::required(DeliveryContract::V1_0)
        .map(Platform::as_str)
        .collect();
    assert_eq!(
        required,
        ["linux-x86-64", "macos-x86-64", "macos-arm64", "windows-x86-64"]
    );
    assert_eq!(
        Platform::LinuxArm64.requirement(DeliveryContract::V1_0),
        Requirement::Recommended
    );
    for platform in Platform::ALL {
        assert_eq!(Platform::parse(platform.as_str()), Some(platform));
    }
    assert_eq!(Platform::parse("freebsd-x86-64"), None);
}

#[test]
fn dlv_2_1_case_1_the_four_required_platforms_meet_dlv_2() {
    let files = archives_of(&[
        Platform::LinuxX64,
        Platform::MacosX64,
        Platform::MacosArm64,
        Platform::WindowsX64,
    ]);
    assert_eq!(
        missing_platform_findings(
            DeliveryContract::V1_0,
            Deliverer::Module(Module::Ceyx),
            &version("0.2.0"),
            &files
        ),
        []
    );
}

#[test]
fn dlv_2_1_case_2_a_missing_windows_archive_names_the_platform() {
    let files = archives_of(&[Platform::LinuxX64, Platform::MacosX64, Platform::MacosArm64]);
    let findings = missing_platform_findings(
        DeliveryContract::V1_0,
        Deliverer::Module(Module::Ceyx),
        &version("0.2.0"),
        &files,
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code(), Code::MissingPlatform);
    assert_eq!(findings[0].rule(), Rule::DLV_2_1);
    assert_eq!(findings[0].file(), "ceyx-0.2.0-windows-x86-64.zip");
}

#[test]
fn dlv_2_1_case_3_an_extra_linux_arm64_archive_is_accepted() {
    let files = archives_of(&Platform::ALL);
    assert_eq!(
        missing_platform_findings(
            DeliveryContract::V1_0,
            Deliverer::Module(Module::Ceyx),
            &version("0.2.0"),
            &files
        ),
        []
    );
}

#[test]
fn dlv_2_1_a_bill_of_materials_is_not_an_archive() {
    let mut files = archives_of(&[Platform::LinuxX64, Platform::MacosX64, Platform::MacosArm64]);
    files.push(NamedFile::new(
        Deliverer::Module(Module::Ceyx),
        version("0.2.0"),
        FileKind::BillOfMaterials(Platform::WindowsX64),
    ));
    let findings = missing_platform_findings(
        DeliveryContract::V1_0,
        Deliverer::Module(Module::Ceyx),
        &version("0.2.0"),
        &files,
    );
    assert_eq!(findings.len(), 1);
}

#[test]
fn dlv_3_1_version_platform_and_module_of_a_name() {
    let file = named("menura-1.7.0-rc.1+build.5-linux-arm64.tar.gz");
    assert_eq!(file.module(), Deliverer::Module(Module::Menura));
    assert_eq!(file.version().as_str(), "1.7.0-rc.1+build.5");
    assert_eq!(file.kind(), FileKind::Archive(Platform::LinuxArm64));
    for invalid in [
        "menura-v1.7.0-linux-arm64.tar.gz",
        "menura-1.7-linux-arm64.tar.gz",
        "menura-01.7.0-linux-arm64.tar.gz",
        "Menura-1.7.0-linux-arm64.tar.gz",
        "otus-1.7.0-linux-arm64.tar.gz",
    ] {
        assert!(classify(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn dlv_3_2_every_name_of_the_table() {
    let cases = [
        ("ceyx-0.2.0-linux-x86-64.tar.gz", FileKind::Archive(Platform::LinuxX64)),
        ("ceyx-0.2.0-macos-arm64.tar.gz", FileKind::Archive(Platform::MacosArm64)),
        ("ceyx-0.2.0-windows-x86-64.zip", FileKind::Archive(Platform::WindowsX64)),
        (
            "ceyx-0.2.0-windows-x86-64.cdx.json",
            FileKind::BillOfMaterials(Platform::WindowsX64),
        ),
        ("ceyx-0.2.0-release.json", FileKind::ReleaseSheet),
        ("ceyx-0.2.0-sha256sums.txt", FileKind::Checksums),
    ];
    for (name, kind) in cases {
        let file = named(name);
        assert_eq!(file.kind(), kind, "{name}");
        assert_eq!(file.name(), name);
    }
}

#[test]
fn dlv_3_2_an_archive_in_the_format_of_another_system_is_refused() {
    for invalid in ["ceyx-0.2.0-windows-x86-64.tar.gz", "ceyx-0.2.0-linux-x86-64.zip"] {
        assert!(classify(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn dlv_3_2_a_signature_names_its_file() {
    match classify("ceyx-0.2.0-release.json.sigstore.json") {
        Ok(Classified::Signature(file)) => assert_eq!(file.kind(), FileKind::ReleaseSheet),
        other => panic!("not a signature: {other:?}"),
    }
}

#[test]
fn dlv_3_2_case_4_an_archive_named_by_a_target_triple() {
    let error = classify("mergus-0.8.0-x86_64-unknown-linux-musl.tar.gz").expect_err("not a name of DLV-3");
    let finding = error.finding();
    assert_eq!(finding.code(), Code::FileName);
    assert_eq!(finding.file(), "mergus-0.8.0-x86_64-unknown-linux-musl.tar.gz");
}

#[test]
fn dlv_3_3_an_image_of_a_linux_platform_only() {
    assert_eq!(
        named("ceyx-0.2.0-linux-arm64.oci.tar").kind(),
        FileKind::Image(ImagePlatform::LinuxArm64)
    );
    assert_eq!(ImagePlatform::LinuxX64.platform(), Platform::LinuxX64);
    assert!(classify("ceyx-0.2.0-macos-arm64.oci.tar").is_err());
}

#[test]
fn dlv_3_4_case_5_a_reserved_ending_without_a_platform_of_dlv_2_2() {
    let error = classify("accipiter-0.5.0-freebsd-x86-64.tar.gz").expect_err("a reserved ending");
    let finding = error.finding();
    assert_eq!(finding.code(), Code::FileName);
    assert_eq!(finding.rule(), Rule::DLV_3_4);
    assert_eq!(finding.file(), "accipiter-0.5.0-freebsd-x86-64.tar.gz");
}

#[test]
fn dlv_3_4_case_5b_another_attached_file_is_ignored() {
    for name in [
        "accipiter-0.5.0-openapi.yaml",
        "guide.md",
        "accipiter-0.5.0-openapi.yaml.sigstore.json",
    ] {
        assert!(matches!(classify(name), Ok(Classified::Attached)), "{name}");
    }
}

#[test]
fn dlv_3_4_every_reserved_ending_needs_a_name_of_dlv_3() {
    for name in [
        "notes.tar.gz",
        "notes.zip",
        "notes.cdx.json",
        "notes.oci.tar",
        "notes-release.json",
        "notes-sha256sums.txt",
    ] {
        assert!(classify(name).is_err(), "{name}");
    }
}

#[test]
fn dlv_3_6_program_names() {
    let main = ProgramName::parse("accipiter").expect("the module name");
    let worker = ProgramName::parse("accipiter-worker").expect("the module and a suffix");
    assert_eq!(main.module(), Deliverer::Module(Module::Accipiter));
    assert_eq!(worker.as_str(), "accipiter-worker");
    assert_eq!(worker.file_name(Platform::WindowsX64), "accipiter-worker.exe");
    assert_eq!(worker.file_name(Platform::MacosArm64), "accipiter-worker");
    assert_eq!(
        ProgramName::from_file_name("accipiter-worker.exe", Platform::WindowsX64),
        Some(worker.clone())
    );
    assert_eq!(
        ProgramName::from_file_name("accipiter-worker.exe", Platform::LinuxX64),
        None
    );
    for invalid in [
        "accipiter.exe",
        "accipiter-",
        "accipiter-Worker",
        "otus",
        "accipiter--worker",
        "",
    ] {
        assert_eq!(ProgramName::parse(invalid), None, "{invalid}");
    }
}

#[test]
fn dlv_14_16_ornis_names_its_files_and_programs_in_the_place_of_the_module() {
    let archive = named("ornis-0.1.0-windows-x86-64.zip");
    assert_eq!(archive.module(), Deliverer::Ornis);
    assert_eq!(archive.kind(), FileKind::Archive(Platform::WindowsX64));
    assert_eq!(named("ornis-0.1.0-release.json").kind(), FileKind::ReleaseSheet);
    assert_eq!(named("ornis-0.1.0-sha256sums.txt").kind(), FileKind::Checksums);
    let sheet = NamedFile::new(Deliverer::Ornis, version("0.1.0"), FileKind::ReleaseSheet);
    assert_eq!(sheet.name(), "ornis-0.1.0-release.json");
    let main = ProgramName::parse("ornis-delivery").expect("the program of ornis");
    let helper = ProgramName::parse("ornis-sigstore").expect("the helper of ornis");
    assert_eq!(main.module(), Deliverer::Ornis);
    assert_eq!(helper.file_name(Platform::WindowsX64), "ornis-sigstore.exe");
    assert_eq!(ProgramName::parse("ornisx"), None);
}
