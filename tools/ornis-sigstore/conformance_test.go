//go:build testroot

package main

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"

	"github.com/sigstore/sigstore-go/pkg/tuf"
)

// conformanceArguments are the arguments the sigstore-conformance suite gives for a bundle.
func (r release) conformanceArguments(t *testing.T, bundle, subject string) []string {
	t.Helper()
	trustedRoot, err := r.instance.TrustedRootJSON()
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(r.directory, "trusted_root.json")
	if err := os.WriteFile(path, trustedRoot, 0o600); err != nil {
		t.Fatal(err)
	}
	return []string{"verify-bundle", "--bundle", bundle, "--certificate-identity", subject,
		"--certificate-oidc-issuer", issuer, "--trusted-root", path, r.file}
}

func Test_tec_5_5_the_test_build_verifies_a_bundle_against_the_trusted_root_of_the_case(t *testing.T) {
	r := newRelease(t)
	status, object := execute(t, r.conformanceArguments(t, r.sign(t, expectedSubject()), expectedSubject()), r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_tec_5_5_the_test_build_verifies_a_digest_of_the_case(t *testing.T) {
	r := newRelease(t)
	arguments := r.conformanceArguments(t, r.sign(t, expectedSubject()), expectedSubject())
	arguments[len(arguments)-1] = "sha256:" + digest()
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_tec_5_5_the_test_build_reads_a_file_whose_path_has_a_colon(t *testing.T) {
	r := newRelease(t)
	arguments := r.conformanceArguments(t, r.sign(t, expectedSubject()), expectedSubject())
	// An absolute path on Windows starts with its drive, as in `D:\`; elsewhere a name may hold one.
	if runtime.GOOS != "windows" {
		path := filepath.Join(r.directory, "D:artifact")
		if err := os.WriteFile(path, []byte(fileContents), 0o600); err != nil {
			t.Fatal(err)
		}
		arguments[len(arguments)-1] = path
	}
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_tec_5_5_the_test_build_refuses_another_identity(t *testing.T) {
	r := newRelease(t)
	status, object := execute(t, r.conformanceArguments(t, r.sign(t, expectedSubject()), repository+"/other"), r.environment)
	expectRun(t, status, object, exitRejected, "signer_unexpected")
}

func Test_tec_5_5_the_test_build_refuses_a_bundle_of_another_instance(t *testing.T) {
	r, other := newRelease(t), newRelease(t)
	arguments := other.conformanceArguments(t, r.sign(t, expectedSubject()), expectedSubject())
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitRejected, "signature_invalid")
}

func Test_tec_5_5_the_test_build_without_a_trusted_root_needs_the_production_trust(t *testing.T) {
	r := newRelease(t)
	arguments := r.conformanceArguments(t, r.sign(t, expectedSubject()), expectedSubject())
	arguments = append(arguments[:len(arguments)-3], r.file)
	t.Setenv(conformanceTrustVariable, "")
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitIncomplete, "")
	t.Setenv(conformanceTrustVariable, r.trust)
	status, object = execute(t, arguments, r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_dlv_14_10_the_test_build_takes_a_test_tuf_root(t *testing.T) {
	r := newRelease(t)
	arguments := r.verifyArguments(r.sign(t, expectedSubject()))
	r.environment.embeddedRoot = tuf.DefaultRoot()
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitIncomplete, "")
	root := filepath.Join(r.directory, "root.json")
	if err := os.WriteFile(root, r.repository.Root, 0o600); err != nil {
		t.Fatal(err)
	}
	status, object = execute(t, append(arguments, "--tuf-root", root), r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}
