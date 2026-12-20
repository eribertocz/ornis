package verification

import (
	"crypto/sha256"
	"encoding/hex"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
	"github.com/sigstore/sigstore-go/pkg/root"
)

const (
	repository = "https://github.com/invented-owner/invented-module"
	workflow   = ".github/workflows/release.yml"
	version    = "1.2.3"
	fileName   = "invented-module-1.2.3-linux-x86-64.tar.gz"
)

// fixture is a test instance, its trust material and a release file it signs.
type fixture struct {
	instance *testsigstore.Instance
	material *root.TrustedRoot
	artifact Artifact
}

func newFixture(t testing.TB) fixture {
	t.Helper()
	instance, err := testsigstore.New()
	if err != nil {
		t.Fatal(err)
	}
	material, err := instance.TrustedRoot()
	if err != nil {
		t.Fatal(err)
	}
	return fixture{instance: instance, material: material, artifact: Artifact{Name: fileName, SHA256: sha256.Sum256([]byte("invented release file"))}}
}

// identity is the expected identity of the release workflow for the tag.
func identity() testsigstore.Identity {
	return testsigstore.GitHubIdentity(repository, workflow, version, "1000001", "2000002")
}

// expectedSigner is the signer DLV-14.12 expects of that identity.
func expectedSigner() Signer {
	return Signer{Issuer: "https://token.actions.githubusercontent.com", Subject: repository + "/" + workflow + "@refs/tags/v" + version}
}

// provenance is the SLSA Provenance statement of the fixture's file.
func (f fixture) provenance() []byte {
	return testsigstore.Statement(provenancePredicate, [2]string{f.artifact.Name, hex.EncodeToString(f.artifact.SHA256[:])})
}

// signing is a valid signing of the fixture's file, recorded in Rekor v1 at the epoch.
func (f fixture) signing() testsigstore.Signing {
	return testsigstore.Signing{Identity: identity(), Statement: f.provenance(), Time: testsigstore.Epoch()}
}

// verify signs and verifies one bundle against the fixture's file and the expected signer.
func (f fixture) verify(t *testing.T, signing testsigstore.Signing) Outcome {
	t.Helper()
	bundleJSON, err := f.instance.Bundle(signing)
	if err != nil {
		t.Fatal(err)
	}
	return VerifyRelease(bundleJSON, f.material, f.artifact, expectedSigner())
}

// at is a time relative to the epoch.
func at(offset time.Duration) *time.Time {
	moment := testsigstore.Epoch().Add(offset)
	return &moment
}

// expectResult fails the test when the outcome is not the expected result.
func expectResult(t *testing.T, outcome Outcome, expected Result) {
	t.Helper()
	if outcome.Result != expected {
		t.Fatalf("result %q, expected %q", outcome.Result, expected)
	}
	if (outcome.Extensions != nil) != (expected == Verified) {
		t.Fatalf("extensions %v for result %q", outcome.Extensions, outcome.Result)
	}
}
