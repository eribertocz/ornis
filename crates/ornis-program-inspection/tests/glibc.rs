//! The GNU C library a Linux program needs (DLV-2.3), with the test case 12 of
//! `spec/delivery/check.md`. The programs are minimal ELF files built by the tests.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::{Code, ReleaseFileName, Rule};
use ornis_program_inspection::{GlibcVersion, ProgramError, glibc_findings, needed_glibc};

const SECTION_HEADER: usize = 64;
const STRTAB: u32 = 3;
const GNU_VERNEED: u32 = 0x6fff_fffe;

/// A string table and the offset of each string in it.
#[derive(Default)]
struct Strings(Vec<u8>);

impl Strings {
    fn add(&mut self, text: &str) -> u32 {
        if self.0.is_empty() {
            self.0.push(0);
        }
        let offset = u32::try_from(self.0.len()).expect("a small table");
        self.0.extend_from_slice(text.as_bytes());
        self.0.push(0);
        offset
    }
}

/// The `.gnu.version_r` section of these libraries and versions, and its `.dynstr`.
fn version_needs(needs: &[(&str, &[&str])]) -> (Vec<u8>, Vec<u8>) {
    let mut strings = Strings::default();
    let mut section = Vec::new();
    for (index, (library, versions)) in needs.iter().enumerate() {
        let file = strings.add(library);
        let next = if index + 1 == needs.len() {
            0
        } else {
            16 + 16 * versions.len() as u32
        };
        section.extend_from_slice(&1_u16.to_le_bytes());
        section.extend_from_slice(&(versions.len() as u16).to_le_bytes());
        section.extend_from_slice(&file.to_le_bytes());
        section.extend_from_slice(&16_u32.to_le_bytes());
        section.extend_from_slice(&next.to_le_bytes());
        for (position, version) in versions.iter().enumerate() {
            let name = strings.add(version);
            let next_aux = if position + 1 == versions.len() { 0_u32 } else { 16 };
            section.extend_from_slice(&0_u32.to_le_bytes());
            section.extend_from_slice(&0_u16.to_le_bytes());
            section.extend_from_slice(&(position as u16 + 2).to_le_bytes());
            section.extend_from_slice(&name.to_le_bytes());
            section.extend_from_slice(&next_aux.to_le_bytes());
        }
    }
    (section, strings.0)
}

fn section_header(name: u32, kind: u32, offset: usize, size: usize, link: u32, info: u32) -> Vec<u8> {
    let mut header = Vec::with_capacity(SECTION_HEADER);
    header.extend_from_slice(&name.to_le_bytes());
    header.extend_from_slice(&kind.to_le_bytes());
    header.extend_from_slice(&[0_u8; 16]);
    header.extend_from_slice(&(offset as u64).to_le_bytes());
    header.extend_from_slice(&(size as u64).to_le_bytes());
    header.extend_from_slice(&link.to_le_bytes());
    header.extend_from_slice(&info.to_le_bytes());
    header.extend_from_slice(&1_u64.to_le_bytes());
    header.extend_from_slice(&0_u64.to_le_bytes());
    header
}

fn elf_header(section_offset: usize, sections: u16) -> Vec<u8> {
    let mut header = vec![0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    header.extend_from_slice(&3_u16.to_le_bytes());
    header.extend_from_slice(&62_u16.to_le_bytes());
    header.extend_from_slice(&1_u32.to_le_bytes());
    header.extend_from_slice(&0_u64.to_le_bytes());
    header.extend_from_slice(&0_u64.to_le_bytes());
    header.extend_from_slice(&(section_offset as u64).to_le_bytes());
    header.extend_from_slice(&0_u32.to_le_bytes());
    for field in [64_u16, 56, 0, 64, sections, sections - 1] {
        header.extend_from_slice(&field.to_le_bytes());
    }
    header
}

/// A minimal 64-bit little-endian ELF program that needs these libraries and symbol versions;
/// with none, a statically linked program without `.gnu.version_r`.
fn program(needs: &[(&str, &[&str])]) -> Vec<u8> {
    let mut names = Strings::default();
    let (dynstr_name, needs_name) = (names.add(".dynstr"), names.add(".gnu.version_r"));
    let shstrtab_name = names.add(".shstrtab");
    let (needs_section, dynstr) = version_needs(needs);
    let mut body = Vec::new();
    let mut headers = section_header(0, 0, 0, 0, 0, 0);
    if !needs.is_empty() {
        headers.extend(section_header(dynstr_name, STRTAB, 64 + body.len(), dynstr.len(), 0, 0));
        body.extend_from_slice(&dynstr);
        let count = u32::try_from(needs.len()).expect("a few");
        headers.extend(section_header(
            needs_name,
            GNU_VERNEED,
            64 + body.len(),
            needs_section.len(),
            1,
            count,
        ));
        body.extend_from_slice(&needs_section);
    }
    headers.extend(section_header(
        shstrtab_name,
        STRTAB,
        64 + body.len(),
        names.0.len(),
        0,
        0,
    ));
    body.extend_from_slice(&names.0);
    while body.len() % 8 != 0 {
        body.push(0);
    }
    let sections = u16::try_from(headers.len() / SECTION_HEADER).expect("a few");
    let mut file = elf_header(64 + body.len(), sections);
    file.extend(body);
    file.extend(headers);
    file
}

fn archive() -> ReleaseFileName {
    ReleaseFileName::new("accipiter-0.9.0-linux-x86-64.tar.gz").expect("a name")
}

#[test]
fn dlv_2_3_case_12_a_program_that_needs_glibc_2_35_is_too_new() {
    let program = program(&[("libc.so.6", &["GLIBC_2.2.5", "GLIBC_2.35"])]);
    assert_eq!(needed_glibc(&program), Ok(Some(GlibcVersion::new(2, 35, 0))));
    let findings = glibc_findings(&archive(), &program).expect("an ELF program");
    assert_eq!(findings.len(), 1);
    let finding = findings.first().expect("one finding");
    assert_eq!(finding.code(), Code::GlibcTooNew);
    assert_eq!(finding.rule(), Rule::DLV_2_3);
    assert_eq!(finding.file(), "accipiter-0.9.0-linux-x86-64.tar.gz");
}

#[test]
fn dlv_2_3_a_program_that_needs_glibc_2_34_or_older_passes() {
    let program = program(&[("libc.so.6", &["GLIBC_2.2.5", "GLIBC_2.34", "GLIBC_2.17"])]);
    assert_eq!(needed_glibc(&program), Ok(Some(GlibcVersion::NEWEST_ALLOWED)));
    assert_eq!(glibc_findings(&archive(), &program), Ok(Vec::new()));
}

#[test]
fn dlv_2_3_a_statically_linked_program_passes() {
    let program = program(&[]);
    assert_eq!(needed_glibc(&program), Ok(None));
    assert_eq!(glibc_findings(&archive(), &program), Ok(Vec::new()));
}

#[test]
fn dlv_2_3_the_newest_version_of_every_library_counts() {
    let program = program(&[
        ("libm.so.6", &["GLIBC_2.29"]),
        ("libgcc_s.so.1", &["GCC_3.0"]),
        ("libc.so.6", &["GLIBC_2.2.5", "GLIBC_2.38"]),
    ]);
    assert_eq!(needed_glibc(&program), Ok(Some(GlibcVersion::new(2, 38, 0))));
    assert_eq!(glibc_findings(&archive(), &program).map(|found| found.len()), Ok(1));
}

#[test]
fn dlv_2_3_versions_of_other_libraries_and_private_ones_are_not_counted() {
    let program = program(&[
        ("libstdc++.so.6", &["GLIBCXX_3.4.30", "CXXABI_1.3"]),
        ("libc.so.6", &["GLIBC_PRIVATE", "GLIBC_2.28"]),
    ]);
    assert_eq!(needed_glibc(&program), Ok(Some(GlibcVersion::new(2, 28, 0))));
}

#[test]
fn dlv_2_3_symbol_version_names() {
    let version = |name: &str| GlibcVersion::from_symbol_version(name.as_bytes());
    assert_eq!(version("GLIBC_2.34"), Some(GlibcVersion::new(2, 34, 0)));
    assert_eq!(version("GLIBC_2.2.5"), Some(GlibcVersion::new(2, 2, 5)));
    for other in [
        "GLIBC_PRIVATE",
        "GLIBCXX_3.4",
        "GLIBC_2",
        "GLIBC_2.",
        "GLIBC_2.3.4.5",
        "GLIBC_+2.3",
    ] {
        assert_eq!(version(other), None, "{other}");
    }
    assert!(GlibcVersion::new(2, 34, 1) > GlibcVersion::NEWEST_ALLOWED);
}

#[test]
fn dlv_2_3_a_file_that_is_not_an_elf_program_is_refused() {
    assert_eq!(
        needed_glibc(b"invented program accipiter 0.9.0\n"),
        Err(ProgramError::NotElf)
    );
    let broken = program(&[("libc.so.6", &["GLIBC_2.35"])]);
    let truncated = broken.get(..broken.len() - SECTION_HEADER).expect("a prefix");
    assert_eq!(needed_glibc(truncated), Err(ProgramError::Malformed));
}
