package main

import (
	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/trust"
	"github.com/sigstore/sigstore-go/pkg/root"
)

// loadTrust verifies the trust directory against the TUF root at the build time of the
// program (DLV-14.10).
func loadTrust(directory string, embeddedRoot []byte, environment environment) (*root.TrustedRoot, error) {
	buildTime, err := environment.buildTime()
	if err != nil {
		return nil, err
	}
	return trust.Load(directory, embeddedRoot, buildTime)
}
