package trust

import (
	"errors"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

// repository signs a test repository of a test instance's trust material whose timestamp
// expires one day after the epoch, and writes its trust directory.
func repository(t *testing.T) (*testsigstore.Repository, string) {
	t.Helper()
	instance, err := testsigstore.New()
	if err != nil {
		t.Fatal(err)
	}
	trustedRoot, err := instance.TrustedRootJSON()
	if err != nil {
		t.Fatal(err)
	}
	signed, err := testsigstore.NewRepository(trustedRoot, testsigstore.Epoch().Add(24*time.Hour))
	if err != nil {
		t.Fatal(err)
	}
	return signed, write(t, signed)
}

// write writes the trust directory of a repository.
func write(t *testing.T, signed *testsigstore.Repository) string {
	t.Helper()
	directory := t.TempDir()
	if err := signed.WriteTo(directory); err != nil {
		t.Fatal(err)
	}
	return directory
}

// expectRefused fails the test unless loading is refused as trust material that does not
// verify.
func expectRefused(t *testing.T, err error) {
	t.Helper()
	if !errors.Is(err, ErrTrustMaterial) {
		t.Fatalf("error %v, expected %v", err, ErrTrustMaterial)
	}
}

func Test_dlv_14_10_trust_material_verified_against_the_embedded_root_is_loaded(t *testing.T) {
	signed, directory := repository(t)
	material, err := Load(directory, signed.Root, testsigstore.Epoch())
	if err != nil {
		t.Fatal(err)
	}
	if len(material.RekorLogs()) != 2 || len(material.FulcioCertificateAuthorities()) != 1 {
		t.Fatalf("unexpected trust material %+v", material)
	}
}

func Test_dlv_14_10_case_14d_a_timestamp_expired_after_the_build_but_before_the_check_is_verified(t *testing.T) {
	signed, directory := repository(t)
	if !time.Now().After(testsigstore.Epoch().Add(24 * time.Hour)) {
		t.Fatal("the test timestamp must have expired at the time of the check")
	}
	if _, err := Load(directory, signed.Root, testsigstore.Epoch().Add(time.Hour)); err != nil {
		t.Fatal(err)
	}
}

func Test_dlv_14_10_case_14e_a_timestamp_already_expired_at_the_build_is_refused(t *testing.T) {
	signed, directory := repository(t)
	_, err := Load(directory, signed.Root, testsigstore.Epoch().Add(48*time.Hour))
	expectRefused(t, err)
}

func Test_dlv_14_10_a_trusted_root_whose_hash_is_not_the_one_signed_is_refused(t *testing.T) {
	signed, _ := repository(t)
	signed.Files[TrustedRootTarget] = append(signed.Files[TrustedRootTarget], ' ')
	_, err := Load(write(t, signed), signed.Root, testsigstore.Epoch())
	expectRefused(t, err)
}

func Test_dlv_14_10_metadata_not_signed_by_the_embedded_root_is_refused(t *testing.T) {
	signed, directory := repository(t)
	other, _ := repository(t)
	_, err := Load(directory, other.Root, testsigstore.Epoch())
	expectRefused(t, err)
	if _, err := Load(directory, signed.Root, testsigstore.Epoch()); err != nil {
		t.Fatal(err)
	}
}

func Test_dlv_14_10_a_missing_file_of_the_trust_directory_is_refused(t *testing.T) {
	signed, _ := repository(t)
	delete(signed.Files, "snapshot.json")
	_, err := Load(write(t, signed), signed.Root, testsigstore.Epoch())
	expectRefused(t, err)
}

func Test_dlv_14_10_every_newer_root_is_loaded_in_sequence(t *testing.T) {
	signed, _ := repository(t)
	if err := signed.RotateRoot(testsigstore.Epoch().Add(time.Hour)); err != nil {
		t.Fatal(err)
	}
	directory := write(t, signed)
	if _, err := Load(directory, signed.Root, testsigstore.Epoch()); err != nil {
		t.Fatal(err)
	}
	_, err := Load(directory, signed.Root, testsigstore.Epoch().Add(2*time.Hour))
	expectRefused(t, err)
}
