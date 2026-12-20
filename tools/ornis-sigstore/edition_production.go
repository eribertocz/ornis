//go:build !testroot

package main

import "flag"

// commands are the commands of the production build: `verify` only. It has no option that
// skips a verification or replaces the embedded TUF root (DLV-14.10).
func commands() map[string]command {
	return map[string]command{"verify": verifyCommand}
}

// editionRootFlag gives the TUF root of the production build: always the embedded one.
func editionRootFlag(_ *flag.FlagSet, embeddedRoot []byte) func() ([]byte, error) {
	return func() ([]byte, error) { return embeddedRoot, nil }
}
