"""Check `references` (CNV-2.1): every rule identifier cited in `spec/` is defined.

It runs `python3 -I scripts/build_index.py --check` and fails on every cited identifier the
script reports as not defined; the other problems belong to the `index` check.
"""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)
import specification_index  # noqa: E402

CHECK = "references"


def problems(lines):
    """The problems of the output of `build_index.py --check` that belong to this check."""
    return [line for line in lines if specification_index.is_reference(line)]


def main(root="."):
    return repository.run(CHECK, lambda: problems(specification_index.run_check(root)))


if __name__ == "__main__":
    sys.exit(main())
