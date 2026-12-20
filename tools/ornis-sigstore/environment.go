package main

import (
	"errors"
	"runtime/debug"
	"time"

	"github.com/sigstore/sigstore-go/pkg/tuf"
)

// vcsTimeSetting is the build setting that holds the time of the commit built.
const vcsTimeSetting = "vcs.time"

// errBuildTimeUnknown is the error of a program built without the time of its commit.
var errBuildTimeUnknown = errors.New("the program does not hold the time of the commit it was built from")

// environment is what a run depends on besides its arguments: the embedded TUF root and the
// build time of the program, against which the expiry of the TUF metadata is checked.
type environment struct {
	// embeddedRoot is the TUF root the trust material is verified against.
	embeddedRoot []byte
	// buildTime is the time of the commit built, or an error when the build does not hold it.
	buildTime func() (time.Time, error)
}

// productionEnvironment is the environment of the program as built: the Sigstore TUF root
// embedded in sigstore-go, and the time of the commit that Go records in the program.
func productionEnvironment() environment {
	return environment{embeddedRoot: tuf.DefaultRoot(), buildTime: commitTime}
}

// commitTime is the time of the commit the program was built from, as Go records it in the
// build information (`vcs.time`): the same for every build of the same commit.
func commitTime() (time.Time, error) {
	information, ok := debug.ReadBuildInfo()
	if !ok {
		return time.Time{}, errBuildTimeUnknown
	}
	for _, setting := range information.Settings {
		if setting.Key == vcsTimeSetting {
			return time.Parse(time.RFC3339, setting.Value)
		}
	}
	return time.Time{}, errBuildTimeUnknown
}
