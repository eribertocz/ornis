package verification

import (
	"testing"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

// FuzzBundle verifies arbitrary bundles of a release file: the bundle parser and the
// verification of untrusted input never panic, and accept nothing they cannot verify
// (TST-2).
func FuzzBundle(f *testing.F) {
	fixture := newFixture(f)
	for _, signing := range []func() []byte{
		func() []byte { return mustBundle(f, fixture, fixture.signing()) },
		func() []byte { return []byte(`{"mediaType":"application/vnd.dev.sigstore.bundle.v0.3+json"}`) },
	} {
		f.Add(signing())
	}
	other := newFixture(f)
	f.Fuzz(func(t *testing.T, bundleJSON []byte) {
		outcome := VerifyRelease(bundleJSON, other.material, fixture.artifact, expectedSigner())
		if outcome.Result == Verified {
			t.Fatal("a bundle of another instance verified")
		}
	})
}

// mustBundle signs a bundle or fails the fuzz target.
func mustBundle(f *testing.F, fixture fixture, signing testsigstore.Signing) []byte {
	f.Helper()
	bundleJSON, err := fixture.instance.Bundle(signing)
	if err != nil {
		f.Fatal(err)
	}
	return bundleJSON
}
