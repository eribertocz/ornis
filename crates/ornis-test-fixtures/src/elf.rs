//! A minimal Linux program: a 64-bit little-endian ELF file with no `.gnu.version_r`, as a
//! statically linked program has, so that it needs no version of the GNU C library (DLV-2.3).

/// The size of the ELF header and of one section header of a 64-bit file.
const HEADER: usize = 64;
/// The type of a string table section.
const STRING_TABLE: u32 = 3;

/// The names of the sections: the empty name, then `.shstrtab`.
const SECTION_NAMES: &[u8] = b"\0.shstrtab\0";

fn section_header(name: u32, kind: u32, offset: usize, size: usize) -> Vec<u8> {
    let mut header = Vec::with_capacity(HEADER);
    header.extend_from_slice(&name.to_le_bytes());
    header.extend_from_slice(&kind.to_le_bytes());
    header.extend_from_slice(&[0_u8; 16]);
    header.extend_from_slice(&(offset as u64).to_le_bytes());
    header.extend_from_slice(&(size as u64).to_le_bytes());
    header.extend_from_slice(&[0_u8; 8]);
    header.extend_from_slice(&1_u64.to_le_bytes());
    header.extend_from_slice(&0_u64.to_le_bytes());
    header
}

/// The program: the ELF header, the names of the sections, the text that tells programs apart,
/// then the section headers (the empty section and `.shstrtab`).
pub(crate) fn program(text: &[u8], arm64: bool) -> Vec<u8> {
    let machine: u16 = if arm64 { 183 } else { 62 };
    let mut body = SECTION_NAMES.to_vec();
    body.extend_from_slice(text);
    while !body.len().is_multiple_of(8) {
        body.push(0);
    }
    let mut file = vec![0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&machine.to_le_bytes());
    file.extend_from_slice(&1_u32.to_le_bytes());
    file.extend_from_slice(&0_u64.to_le_bytes());
    file.extend_from_slice(&0_u64.to_le_bytes());
    file.extend_from_slice(&((HEADER + body.len()) as u64).to_le_bytes());
    file.extend_from_slice(&0_u32.to_le_bytes());
    for field in [64_u16, 56, 0, 64, 2, 1] {
        file.extend_from_slice(&field.to_le_bytes());
    }
    file.extend(body);
    file.extend(section_header(0, 0, 0, 0));
    file.extend(section_header(1, STRING_TABLE, HEADER, SECTION_NAMES.len()));
    file
}
