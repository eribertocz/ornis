package main

import (
	"errors"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

func Test_tec_5_3_a_verified_bundle_exits_0_with_the_extensions_of_the_signer(t *testing.T) {
	r := newRelease(t)
	status, object := execute(t, r.verifyArguments(r.sign(t, expectedSubject())), r.environment)
	expectRun(t, status, object, exitVerified, "verified")
	extensions, ok := object["extensions"].(map[string]any)
	if !ok {
		t.Fatalf("no extensions in %v", object)
	}
	expected := map[string]string{
		"build_trigger": "push", "runner_environment": "github-hosted", "source_repository_identifier": "1000001",
		"source_repository_owner_identifier": "2000002", "source_repository_ref": "refs/tags/v" + version,
	}
	if len(extensions) != len(expected) {
		t.Fatalf("extensions %v, expected %v", extensions, expected)
	}
	for key, value := range expected {
		if extensions[key] != value {
			t.Fatalf("extension %s is %v, expected %s", key, extensions[key], value)
		}
	}
}

func Test_tec_5_3_a_digest_and_name_verify_as_the_file(t *testing.T) {
	r := newRelease(t)
	arguments := r.verifyArguments(r.sign(t, expectedSubject()))
	arguments = append(arguments[:len(arguments)-2], "--digest", "sha256:"+digest(), "--name", fileName)
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_tec_5_3_a_bundle_that_does_not_verify_exits_1_with_signature_invalid(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	arguments := r.verifyArguments(bundle)
	arguments = append(arguments[:len(arguments)-2], "--digest", "sha256:"+digest(), "--name", "another-file.json")
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitRejected, "signature_invalid")
	if _, present := object["extensions"]; present {
		t.Fatal("extensions given for a bundle that does not verify")
	}
}

func Test_tec_5_3_case_13_a_bundle_signed_from_a_branch_exits_1_with_signer_unexpected(t *testing.T) {
	r := newRelease(t)
	status, object := execute(t, r.verifyArguments(r.sign(t, repository+"/"+workflow+"@refs/heads/main")), r.environment)
	expectRun(t, status, object, exitRejected, "signer_unexpected")
}

func Test_tec_5_3_arguments_that_name_no_signer_exit_2_with_the_empty_object(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	for _, arguments := range [][]string{
		{}, {"sign"}, {"verify", "--bundle", bundle, "--trust", r.trust, "--file", r.file},
		append(r.verifyArguments(bundle), "--name", fileName), append(r.verifyArguments(bundle), "extra"),
		{"verify", "--bundle", bundle, "--trust", r.trust, "--issuer", issuer, "--subject", expectedSubject(), "--digest", "sha256:00", "--name", fileName},
	} {
		status, object := execute(t, arguments, r.environment)
		expectRun(t, status, object, exitIncomplete, "")
	}
}

func Test_tec_5_3_a_file_that_cannot_be_read_exits_2(t *testing.T) {
	r := newRelease(t)
	arguments := r.verifyArguments(r.directory + "/missing.sigstore.json")
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitIncomplete, "")
}

func Test_dlv_14_10_case_14e_trust_material_expired_at_the_build_exits_2(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	r.environment.buildTime = func() (time.Time, error) { return testsigstore.Epoch().Add(48 * time.Hour), nil }
	status, object := execute(t, r.verifyArguments(bundle), r.environment)
	expectRun(t, status, object, exitIncomplete, "")
}

func Test_dlv_14_10_case_14d_trust_material_expired_after_the_build_verifies(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	r.environment.buildTime = func() (time.Time, error) { return testsigstore.Epoch().Add(23 * time.Hour), nil }
	status, object := execute(t, r.verifyArguments(bundle), r.environment)
	expectRun(t, status, object, exitVerified, "verified")
}

func Test_dlv_14_10_a_program_without_its_build_time_exits_2(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	r.environment.buildTime = func() (time.Time, error) { return time.Time{}, errors.New("unknown") }
	status, object := execute(t, r.verifyArguments(bundle), r.environment)
	expectRun(t, status, object, exitIncomplete, "")
}

func Test_dlv_14_10_the_trust_material_is_verified_against_the_embedded_root(t *testing.T) {
	r := newRelease(t)
	bundle := r.sign(t, expectedSubject())
	r.environment.embeddedRoot = productionEnvironment().embeddedRoot
	status, object := execute(t, r.verifyArguments(bundle), r.environment)
	expectRun(t, status, object, exitIncomplete, "")
}
