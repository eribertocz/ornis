"""Check `index` (CNV-2.1): `python3 -I scripts/build_index.py --check` passes.

The index and the code list are current, and no rule identifier or code is defined twice. Every
problem `build_index.py` reports fails this check, except the cited identifiers that are not
defined, which the `references` check reports.
"""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)
import specification_index  # noqa: E402

CHECK = "index"


def problems(lines):
    """The problems of the output of `build_index.py --check` that belong to this check."""
    return [line for line in lines if not specification_index.is_reference(line)]


def main(root="."):
    return repository.run(CHECK, lambda: problems(specification_index.run_check(root)))


if __name__ == "__main__":
    sys.exit(main())
