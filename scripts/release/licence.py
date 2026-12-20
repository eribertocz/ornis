"""The licence of `ornis`, read from one place for the whole release.

The licence is the SPDX expression `license` of `[workspace.package]` in `Cargo.toml`, and its
text is the file `LICENSE` at the root of the repository. Every archive holds that file as
`LICENSE` (DLV-3.5), and every bill of materials gives that expression to the programs of
`ornis` and to the crates of its workspace (DLV-4.5). No other script names the licence.
"""

import dataclasses
import pathlib
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
LICENCE_FILE = "LICENSE"


class LicenceMissing(Exception):
    """The repository does not state its licence yet: no `license` in `Cargo.toml`, or no `LICENSE`."""


@dataclasses.dataclass(frozen=True)
class Licence:
    """The licence of the repository: its SPDX expression and the path of its text."""

    expression: str
    text_path: pathlib.Path


def licence(root=ROOT):
    """The licence of the repository at `root`; `LicenceMissing` when either part is absent."""
    root = pathlib.Path(root)
    manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    expression = manifest.get("workspace", {}).get("package", {}).get("license")
    if not isinstance(expression, str) or not expression:
        raise LicenceMissing("Cargo.toml declares no license in [workspace.package]")
    text_path = root / LICENCE_FILE
    if not text_path.is_file():
        raise LicenceMissing(f"the repository has no {LICENCE_FILE} file")
    return Licence(expression, text_path)
