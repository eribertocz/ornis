# Every check of the repository (CIN-1.1). `just check` prints one line per check and the detail
# only of what fails; it runs every check and fails when any of them fails.

check:
    #!/usr/bin/env bash
    set -u
    status=0
    for script in branch scope co_author label language index references agent_settings; do
        python3 -I "scripts/checks/${script}.py" || status=1
    done
    if output="$(python3 -I -m unittest discover -s scripts/checks/tests -t scripts/checks 2>&1)"; then
        echo "ok check-tests"
    else
        echo "failed check-tests"
        echo "${output}"
        status=1
    fi
    just format || status=1
    just lint || status=1
    just test || status=1
    exit "${status}"

# Formatting, added by a later issue.
format:
    @echo "skipped format: not yet present"

# Lints with warnings as errors, added by a later issue.
lint:
    @echo "skipped lint: not yet present"

# Every test of the programs, added by a later issue.
test:
    @echo "skipped test: not yet present"
