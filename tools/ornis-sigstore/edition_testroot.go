//go:build testroot

package main

import (
	"flag"
	"os"
)

// commands are the commands of the test build: `verify`, which also takes a test TUF root,
// and `verify-bundle`, the entrypoint of the sigstore-conformance suite (TEC-5.5). This build
// is used by tests and fixtures and is never shipped.
func commands() map[string]command {
	return map[string]command{"verify": verifyCommand, "verify-bundle": conformanceCommand}
}

// editionRootFlag adds `--tuf-root <file>`, a test TUF root that replaces the embedded one.
func editionRootFlag(flags *flag.FlagSet, embeddedRoot []byte) func() ([]byte, error) {
	path := flags.String("tuf-root", "", "")
	return func() ([]byte, error) {
		if *path == "" {
			return embeddedRoot, nil
		}
		return os.ReadFile(*path)
	}
}
