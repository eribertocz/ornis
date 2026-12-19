# Every check of the repository (CIN-1.1). `just check` prints one line per check and the detail
# only of what fails; it runs every check and fails when any of them fails.

set shell := ["bash", "-cu"]
set windows-shell := ["bash", "-cu"]

check:
    #!/usr/bin/env bash
    set -u
    status=0
    just repository || status=1
    for recipe in format lint test dependencies; do
        just "${recipe}" || status=1
    done
    exit "${status}"

# The checks that need no compiled program, and the tests of every check script. A pull request
# that changes only the specification scope runs these alone.
repository:
    #!/usr/bin/env bash
    set -u
    status=0
    for script in branch scope co_author label language index references agent_settings size unsafe fuzz; do
        python3 -I "scripts/checks/${script}.py" || status=1
    done
    if output="$(python3 -I -m unittest discover -s scripts/checks/tests -t scripts/checks 2>&1)"; then
        echo "ok check-tests"
    else
        echo "failed check-tests"
        echo "${output}"
        status=1
    fi
    exit "${status}"

# Formatting of every Rust file.
format:
    @just _report format cargo fmt --all --check

# Lints with warnings as errors, tests included.
lint:
    @just _report lint cargo clippy --workspace --all-targets --locked -- -D warnings

# Every test of the programs.
test:
    @just _report test cargo test --workspace --locked

# Every dependency approved in `deny.toml`; licences and advisories (ENG-1.5).
dependencies:
    @just _report dependencies cargo deny --log-level error check

# Size limits of ENG-1.3.
size:
    @python3 -I scripts/checks/size.py

# `unsafe` only in the crates of TEC-3 (ENG-1.2).
unsafe:
    @python3 -I scripts/checks/unsafe.py

# Every fuzz target for its time budget (TST-2).
fuzz:
    @python3 -I scripts/checks/fuzz.py

# Run a command quietly: print `ok <name>`, or `failed <name>` and the command's output.
[private]
_report name +command:
    @if output="$({{ command }} 2>&1)"; then echo "ok {{ name }}"; else echo "failed {{ name }}"; echo "${output}"; exit 1; fi
