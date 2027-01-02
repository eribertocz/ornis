//! The line that a person runs in the terminal of another computer, which writes the names of the installation in its
//! `hosts` file (NET-2.6). Every other line of that file stays, byte for byte, and when it cannot be read nothing is
//! written. Nothing of the line comes from outside: an address and names whose letters are of a closed list.

use crate::network::address::Address;
use ornis_names::ServiceName;
use std::net::Ipv4Addr;

/// The `hosts` file of Linux and macOS, as the line names it.
pub const UNIX_FILE: &str = "/etc/hosts";
/// That of Windows.
pub const WINDOWS_FILE: &str = "$env:windir\\System32\\drivers\\etc\\hosts";

/// The end of the line that the `hosts` file keeps, by which the next time finds it.
const MARK: &str = "# Ornis";

/// The line of the `hosts` file: `own`, the names of `address`, and the mark.
fn kept(address: &Address, own: Ipv4Addr) -> String {
    let names = ServiceName::all(&address.installation).map(|name| name.host());
    format!("{own} {} {MARK}", names.join(" "))
}

/// The line for the terminal of Linux and of macOS. `awk` ends each line that it writes, and fails when it cannot read;
/// the letter after its output keeps the empty lines of the end, which the shell would cut.
pub fn unix(address: &Address, own: Ipv4Addr) -> String {
    let kept = kept(address, own);
    format!(
        "sudo sh -c 'k=$(LC_ALL=C awk \"/{MARK}$/{{next}}1\" {UNIX_FILE} && echo x) && printf \"%s%s\\n\" \"${{k%x}}\" \
         \"{kept}\" > {UNIX_FILE}'"
    )
}

/// The line for the terminal of Windows. It reads and writes each byte as one letter, so that no encoding changes another
/// line, and the first error ends it.
pub fn windows(address: &Address, own: Ipv4Addr) -> String {
    let kept = kept(address, own);
    format!(
        "& {{$ErrorActionPreference=\"Stop\"; $h=\"{WINDOWS_FILE}\"; $e=[Text.Encoding]::GetEncoding(28591); \
         $k=$e.GetString([IO.File]::ReadAllBytes($h)) -replace \"(?m)^.*{MARK}\\r?(\\n|\\z)\"; \
         if($k -match \"[^\\n]\\z\"){{$k+=\"`r`n\"}}; [IO.File]::WriteAllBytes($h,$e.GetBytes($k+\"{kept}`r`n\"))}}"
    )
}
