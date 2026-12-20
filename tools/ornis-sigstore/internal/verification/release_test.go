package verification

import (
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

func Test_dlv_4_2_a_bundle_of_the_file_signed_by_the_release_workflow_is_verified(t *testing.T) {
	f := newFixture(t)
	outcome := f.verify(t, f.signing())
	expectResult(t, outcome, Verified)
	expected := Extensions{
		BuildTrigger: "push", RunnerEnvironment: "github-hosted", SourceRepositoryIdentifier: "1000001",
		SourceRepositoryOwnerIdentifier: "2000002", SourceRepositoryRef: "refs/tags/v" + version,
	}
	if *outcome.Extensions != expected {
		t.Fatalf("extensions %+v, expected %+v", *outcome.Extensions, expected)
	}
}

func Test_dlv_4_2_a_statement_of_another_file_name_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Statement = testsigstore.Statement(provenancePredicate, [2]string{"other-file.tar.gz", hex.EncodeToString(f.artifact.SHA256[:])})
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_4_2_a_statement_of_another_digest_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	other := sha256.Sum256([]byte("another file"))
	signing := f.signing()
	signing.Statement = testsigstore.Statement(provenancePredicate, [2]string{f.artifact.Name, hex.EncodeToString(other[:])})
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_4_2_a_statement_with_a_second_subject_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	digest := hex.EncodeToString(f.artifact.SHA256[:])
	signing.Statement = testsigstore.Statement(provenancePredicate, [2]string{f.artifact.Name, digest}, [2]string{"second-file", digest})
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_4_2_a_predicate_other_than_slsa_provenance_1_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Statement = testsigstore.Statement("https://slsa.dev/provenance/v0.2", [2]string{f.artifact.Name, hex.EncodeToString(f.artifact.SHA256[:])})
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_4_2_a_bundle_older_than_version_0_3_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.MediaType = "application/vnd.dev.sigstore.bundle+json;version=0.2"
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_4_2_a_bundle_that_is_not_json_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	expectResult(t, VerifyRelease([]byte("not a bundle"), f.material, f.artifact, expectedSigner()), SignatureInvalid)
}

func Test_dlv_4_4_a_bundle_of_another_sigstore_instance_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	other := newFixture(t)
	bundleJSON, err := other.instance.Bundle(f.signing())
	if err != nil {
		t.Fatal(err)
	}
	expectResult(t, VerifyRelease(bundleJSON, f.material, f.artifact, expectedSigner()), SignatureInvalid)
}

func Test_dlv_4_4_a_bundle_signed_with_a_key_instead_of_a_certificate_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	bundleJSON, err := f.instance.Bundle(f.signing())
	if err != nil {
		t.Fatal(err)
	}
	var document map[string]any
	if err := json.Unmarshal(bundleJSON, &document); err != nil {
		t.Fatal(err)
	}
	material := document["verificationMaterial"].(map[string]any)
	delete(material, "certificate")
	material["publicKey"] = map[string]string{"hint": base64.StdEncoding.EncodeToString([]byte("a key in the repository"))}
	keyed, err := json.Marshal(document)
	if err != nil {
		t.Fatal(err)
	}
	expectResult(t, VerifyRelease(keyed, f.material, f.artifact, expectedSigner()), SignatureInvalid)
}

func Test_dlv_14_12_case_13_a_bundle_signed_from_a_branch_is_signer_unexpected(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Identity.Subject = repository + "/" + workflow + "@refs/heads/main"
	expectResult(t, f.verify(t, signing), SignerUnexpected)
}

func Test_dlv_14_12_a_bundle_of_another_workflow_or_issuer_is_signer_unexpected(t *testing.T) {
	f := newFixture(t)
	other := f.signing()
	other.Identity.Subject = repository + "/.github/workflows/other.yml@refs/tags/v" + version
	expectResult(t, f.verify(t, other), SignerUnexpected)
	issuer := f.signing()
	issuer.Identity.Issuer = "https://issuer.test"
	expectResult(t, f.verify(t, issuer), SignerUnexpected)
}

func Test_dlv_14_10_case_14_a_certificate_expired_now_but_valid_at_its_log_time_is_verified(t *testing.T) {
	f := newFixture(t)
	if !time.Now().After(testsigstore.Epoch().Add(time.Hour)) {
		t.Fatal("the test certificate must have expired at the time of the check")
	}
	expectResult(t, f.verify(t, f.signing()), Verified)
}

func Test_dlv_14_10_a_log_time_outside_the_certificate_validity_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.IntegratedTime = at(time.Hour)
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_14_2_case_14b_an_invalid_signed_entry_timestamp_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Tamper = testsigstore.TamperSignedEntryTimestamp
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_dlv_14_2_case_14b_an_invalid_checkpoint_signature_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	for _, log := range []testsigstore.Log{testsigstore.RekorV1, testsigstore.RekorV2} {
		signing := f.signing()
		signing.Log, signing.TimeStamp, signing.Tamper = log, at(0), testsigstore.TamperCheckpoint
		expectResult(t, f.verify(t, signing), SignatureInvalid)
	}
}

func Test_dlv_14_10_case_14f_rekor_v2_with_a_time_stamp_inside_the_validity_is_verified(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Log, signing.TimeStamp = testsigstore.RekorV2, at(time.Minute)
	expectResult(t, f.verify(t, signing), Verified)
}

func Test_dlv_14_10_case_14g_a_time_stamp_outside_the_validity_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	for _, log := range []testsigstore.Log{testsigstore.RekorV1, testsigstore.RekorV2} {
		signing := f.signing()
		signing.Log, signing.TimeStamp = log, at(time.Hour)
		expectResult(t, f.verify(t, signing), SignatureInvalid)
	}
}

func Test_dlv_14_10_a_bundle_with_neither_trusted_time_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.Log = testsigstore.RekorV2
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}

func Test_tec_5_5_a_certificate_without_its_signed_certificate_timestamp_is_signature_invalid(t *testing.T) {
	f := newFixture(t)
	signing := f.signing()
	signing.WithoutCertificateTimestamp = true
	expectResult(t, f.verify(t, signing), SignatureInvalid)
}
