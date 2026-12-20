"""The platforms of DLV-2.2 that a release of `ornis` builds, and how each one is built.

The release sheet of `ornis` lists every platform of DLV-2.2 (DLV-14.16), so every one of them
has an archive. A Linux program is linked statically against musl, which meets DLV-2.3 on every
reference system; a macOS program targets macOS 14 (DLV-2.3); a Windows program links its C
runtime statically, so it needs nothing outside its archive (DLV-2.4).
"""

import dataclasses
import sys

MACOS_MINIMUM = "14.0"


@dataclasses.dataclass(frozen=True)
class Platform:
    """One platform of DLV-2.2 and the way its programs are built."""

    identifier: str
    rust_target: str
    go_system: str
    go_architecture: str
    archive_suffix: str

    @property
    def program_suffix(self):
        """`.exe` on Windows, nothing elsewhere (DLV-3.6)."""
        return ".exe" if self.go_system == "windows" else ""

    @property
    def is_linux(self):
        """Whether the programs are Linux programs (DLV-2.3)."""
        return self.go_system == "linux"

    @property
    def is_macos(self):
        """Whether the programs are macOS programs (DLV-2.3)."""
        return self.go_system == "darwin"


PLATFORMS = (
    Platform("linux-x86-64", "x86_64-unknown-linux-musl", "linux", "amd64", ".tar.gz"),
    Platform("linux-arm64", "aarch64-unknown-linux-musl", "linux", "arm64", ".tar.gz"),
    Platform("macos-x86-64", "x86_64-apple-darwin", "darwin", "amd64", ".tar.gz"),
    Platform("macos-arm64", "aarch64-apple-darwin", "darwin", "arm64", ".tar.gz"),
    Platform("windows-x86-64", "x86_64-pc-windows-msvc", "windows", "amd64", ".zip"),
)


def platform(identifier):
    """The platform of an identifier of DLV-2.2; `KeyError` for any other text."""
    for candidate in PLATFORMS:
        if candidate.identifier == identifier:
            return candidate
    raise KeyError(identifier)


def main(arguments):
    """`target <platform>` prints the Rust target of the platform, for the workflows."""
    if len(arguments) == 2 and arguments[0] == "target":
        print(platform(arguments[1]).rust_target)
        return 0
    print("usage: platforms.py target <platform>", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
