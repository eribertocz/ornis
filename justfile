# Every check of the repository (CIN-1.1). `just check` prints one line per check and the detail
# only of what fails; it runs every check and fails when any of them fails.

set shell := ["bash", "-cu"]
set windows-shell := ["bash", "-cu"]

check:
    #!/usr/bin/env bash
    set -u
    status=0
    just repository || status=1
    for recipe in examples format lint test driver dependencies fuzz go; do
        just "${recipe}" || status=1
    done
    exit "${status}"

# The checks that need no compiled program, and the tests of every check script and of the
# scripts of the release and the watch (`scripts/release/`, `scripts/watch/`). A pull request
# that changes only the specification scope runs these alone.
repository:
    #!/usr/bin/env bash
    set -u
    status=0
    for script in branch scope co_author label language index references agent_settings size unsafe; do
        python3 -I "scripts/checks/${script}.py" || status=1
    done
    for tests in checks release watch; do
        if output="$(python3 -I -m unittest discover -s "scripts/${tests}/tests" -t "scripts/${tests}" 2>&1)"; then
            echo "ok ${tests%s}-tests"
        else
            echo "failed ${tests%s}-tests"
            echo "${output}"
            status=1
        fi
    done
    exit "${status}"

# Every file under `spec/contracts/examples/` is valid against its schema (CIN-1, DLV-5.1).
examples:
    @just _report examples cargo test -p ornis-release-sheet --test examples --locked

# Formatting of every Rust file.
format:
    @just _report format cargo fmt --all --check

# Lints with warnings as errors, tests included.
lint:
    @just _report lint cargo clippy --workspace --all-targets --locked -- -D warnings

# Every test of the programs.
test:
    @just _report test cargo test --workspace --locked

# The tests that need an administrator and the real service manager: other accounts, real services.
# They install and remove services, so they run only on a computer that can be thrown away, such as
# a machine of CI, and are not part of `just check`. Those of the network make two computers of their own,
# joined by nothing else (`tests/network/computers.rs`).
system:
    #!/usr/bin/env bash
    set -u
    if [ "$(uname -s)" = Linux ] && [ "$(id -u)" != 0 ]; then
        export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sudo --preserve-env"
    fi
    just _report system cargo test -p ornis-firewall -p ornis-issuing-helper -p ornis-local-call -p ornis-names -p ornis-ports -p ornis-services -p ornis-service-host -p ornis-trust -p ornis-updater -p ornis --locked --no-fail-fast -- --ignored --test-threads=1

# The tests of the driver of the practical test, `tests/practical-test/` (PRT-5.1), with Node.
driver:
    @just _report driver node --test tests/practical-test/test/results.test.mjs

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

# The checks of the Go program `ornis-sigstore` (TEC-5.2, TST-2), only when the change touches
# `tools/ornis-sigstore/`, so that a change of Rust only stays fast.
go:
    #!/usr/bin/env bash
    set -u
    base="$(python3 -I -c 'import sys; sys.path.insert(0, "scripts/checks"); import repository; print(repository.base_reference())')"
    if [ -z "$(git diff --name-only "${base}" -- tools/ornis-sigstore)$(git status --porcelain -- tools/ornis-sigstore)" ]; then
        echo "ok go: unchanged"
        exit 0
    fi
    just go-checks

# Every check of `ornis-sigstore`: formatting, vet, tests of both builds, advisories, licences
# (TEC-4.1), a reproducible build and every fuzz target for its time budget.
go-checks:
    #!/usr/bin/env bash
    set -u
    cd tools/ornis-sigstore
    # The tools are built with the pinned toolchain of `go.mod`, which also comes first in PATH:
    # govulncheck and go-licenses read the standard library of the toolchain that built them.
    export GOTOOLCHAIN="go$(sed -n 's/^go //p' go.mod)"
    export PATH="$(go env GOROOT)/bin:${PATH}"
    status=0
    report() {
        local name="$1"
        shift
        if output="$("$@" 2>&1)"; then echo "ok ${name}"; else echo "failed ${name}"; echo "${output}"; status=1; fi
    }
    report go-format test -z "$(gofmt -l .)"
    report go-vet sh -c 'go vet ./... && go vet -tags testroot ./...'
    report go-test sh -c 'go test ./... && go test -tags testroot ./...'
    report go-advisories go run golang.org/x/vuln/cmd/govulncheck@v1.11.0 ./...
    # The licence file of these modules is the short Apache-2.0 notice, which go-licenses cannot
    # classify; each was read and is Apache-2.0. The module itself has the licence of the repository.
    report go-licenses go run github.com/google/go-licenses/v2@v2.0.1 check \
        --allowed_licenses=MIT,Apache-2.0,BSD-2-Clause,BSD-3-Clause,ISC,Unicode-3.0 \
        --ignore github.com/eribertocz/ornis --ignore github.com/in-toto/attestation \
        --ignore github.com/in-toto/in-toto-golang --ignore github.com/cyberphone/json-canonicalization .
    report go-reproducible just go-reproducible
    report go-fuzz sh -c 'go test -run="^$" -fuzz="^FuzzBundle$" -fuzztime=60s ./internal/verification && go test -run="^$" -fuzz="^FuzzTrustMaterial$" -fuzztime=60s ./internal/trust'
    exit "${status}"

# The production build of `ornis-sigstore`, reproducible: no path of the machine and no build
# identifier (TEC-5.4). Two builds into different directories must be byte-identical.
go-reproducible:
    #!/usr/bin/env bash
    set -eu
    cd tools/ornis-sigstore
    first="$(mktemp -d)" second="$(mktemp -d)"
    trap 'rm -rf "${first}" "${second}"' EXIT
    go build -trimpath -ldflags=-buildid= -o "${first}/ornis-sigstore" .
    go build -trimpath -ldflags=-buildid= -o "${second}/ornis-sigstore" .
    cmp "${first}/ornis-sigstore" "${second}/ornis-sigstore"

# Run a command quietly: print `ok <name>`, or `failed <name>` and the command's output.
[private]
_report name +command:
    @if output="$({{ command }} 2>&1)"; then echo "ok {{ name }}"; else echo "failed {{ name }}"; echo "${output}"; exit 1; fi
