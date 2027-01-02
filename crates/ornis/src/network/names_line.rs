//! The line that a person runs in the terminal of another computer, which writes the names of the installation in its
//! `hosts` file (NET-2.6). Every other line of that file stays, byte for byte, and when it cannot be read nothing is
//! written. Nothing of the line comes from outside: an address and the names of [`Address::names`], whose letters are of a closed list.
//!
//! [`Address::names`]: crate::network::address::Address::names

use ornis_names::BY_HAND as MARK;
use std::net::Ipv4Addr;

/// The `hosts` file of Linux and macOS, as the line names it.
pub const UNIX_FILE: &str = "/etc/hosts";
/// That of Windows.
pub const WINDOWS_FILE: &str = "$env:windir\\System32\\drivers\\etc\\hosts";

/// The line of the `hosts` file: `own`, `names` and the mark.
fn kept(names: &[String], own: Ipv4Addr) -> String {
    format!("{own} {} {MARK}", names.join(" "))
}

/// The line for the terminal of Linux and of macOS. `awk` ends each line that it writes, and fails when it cannot read;
/// the letter after its output keeps the empty lines of the end, which the shell would cut.
pub fn unix(names: &[String], own: Ipv4Addr) -> String {
    let kept = kept(names, own);
    format!(
        "sudo sh -c 'k=$(LC_ALL=C awk \"/{MARK}$/{{next}}1\" {UNIX_FILE} && echo x) && printf \"%s%s\\n\" \"${{k%x}}\" \
         \"{kept}\" > {UNIX_FILE}'"
    )
}

/// The line for the terminal of Windows. It reads and writes each byte as one letter, so that no encoding changes another
/// line, with `-creplace` because the mark of a person may differ only in the case of a letter, and the first error ends it.
pub fn windows(names: &[String], own: Ipv4Addr) -> String {
    let kept = kept(names, own);
    format!(
        "& {{$ErrorActionPreference=\"Stop\"; $h=\"{WINDOWS_FILE}\"; $e=[Text.Encoding]::GetEncoding(28591); \
         $k=$e.GetString([IO.File]::ReadAllBytes($h)) -creplace \"(?m)^.*{MARK}\\r?(\\n|\\z)\"; \
         if($k -match \"[^\\n]\\z\"){{$k+=\"`r`n\"}}; [IO.File]::WriteAllBytes($h,$e.GetBytes($k+\"{kept}`r`n\"))}}"
    )
}
