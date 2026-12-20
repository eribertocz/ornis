//! The symbol versions an ELF program needs: its `.gnu.version_r` section.

use crate::glibc::GlibcVersion;
use object::elf::{FileHeader32, FileHeader64};
use object::read::elf::FileHeader;
use object::{Endianness, FileKind};

/// Why the symbol versions of a program could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramError {
    /// The file is not an ELF program.
    NotElf,
    /// The file says it is an ELF program, but its headers or sections are broken.
    Malformed,
}

impl From<object::Error> for ProgramError {
    fn from(_: object::Error) -> Self {
        Self::Malformed
    }
}

/// The newest version of the GNU C library the program needs, or `None` when it needs none, as
/// a statically linked program does.
pub fn needed_glibc(program: &[u8]) -> Result<Option<GlibcVersion>, ProgramError> {
    match FileKind::parse(program).map_err(|_| ProgramError::NotElf)? {
        FileKind::Elf32 => newest::<FileHeader32<Endianness>>(program),
        FileKind::Elf64 => newest::<FileHeader64<Endianness>>(program),
        _ => Err(ProgramError::NotElf),
    }
}

fn newest<Elf: FileHeader<Endian = Endianness>>(program: &[u8]) -> Result<Option<GlibcVersion>, ProgramError> {
    let header = Elf::parse(program)?;
    let endian = header.endian()?;
    let sections = header.sections(endian, program)?;
    let Some((mut needs, link)) = sections.gnu_verneed(endian, program)? else {
        return Ok(None);
    };
    let strings = sections.strings(endian, program, link)?;
    let mut newest = None;
    while let Some((_, mut auxiliaries)) = needs.next()? {
        while let Some(auxiliary) = auxiliaries.next()? {
            let name = auxiliary.name(endian, strings)?;
            newest = newest.max(GlibcVersion::from_symbol_version(name));
        }
    }
    Ok(newest)
}
