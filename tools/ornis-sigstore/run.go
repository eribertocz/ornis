package main

import (
	"encoding/json"
	"io"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/verification"
)

// Exit statuses of TEC-5.3.
const (
	exitVerified   = 0
	exitRejected   = 1
	exitIncomplete = 2
)

// command runs one command with its arguments and returns its outcome, or an error when it
// could not run.
type command func(arguments []string, environment environment) (verification.Outcome, error)

// run runs the command named by the first argument, writes its JSON object and returns the
// exit status.
func run(arguments []string, stdout io.Writer, environment environment) int {
	if len(arguments) == 0 {
		return incomplete(stdout)
	}
	selected, ok := commands()[arguments[0]]
	if !ok {
		return incomplete(stdout)
	}
	outcome, err := selected(arguments[1:], environment)
	if err != nil {
		return incomplete(stdout)
	}
	if err := json.NewEncoder(stdout).Encode(outcome); err != nil {
		return exitIncomplete
	}
	if outcome.Result == verification.Verified {
		return exitVerified
	}
	return exitRejected
}

// incomplete writes the empty object of a run that could not complete and returns exit 2.
func incomplete(stdout io.Writer) int {
	_, _ = io.WriteString(stdout, "{}\n")
	return exitIncomplete
}
