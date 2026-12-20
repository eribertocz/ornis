// Package verification verifies one Sigstore bundle with sigstore-go: the verification core
// shared by the production program and its test build (TEC-5.5), and the release policy of
// DLV-4.2 and DLV-14.12.
package verification

import (
	"errors"

	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/sigstore/sigstore-go/pkg/verify"
)

// errNoTrustedTime is the refusal of a bundle that holds neither a signed entry timestamp
// nor an RFC 3161 time stamp a time stamp authority of the trust material can verify
// (DLV-14.10).
var errNoTrustedTime = errors.New("the bundle holds no time given by a trusted observer")

// verifierOptions are the options of the sigstore-go verifier for one bundle, the same in
// production and in the test build (TEC-5.5, DLV-14.10):
//   - the transparency log entry, with its proof of inclusion and checkpoint;
//   - the time integrated in the log, when the entry carries a signed entry timestamp;
//   - the RFC 3161 time stamps, when the bundle holds one and the trust material names a
//     time stamp authority;
//   - the signed certificate timestamp, when the bundle is signed with a certificate.
//
// The certificate is checked at every verified time, never at the current clock: no option
// uses the current time, and a bundle with no trusted time is refused.
func verifierOptions(entity verify.SignedEntity, material root.TrustedMaterial) ([]verify.VerifierOption, error) {
	options := []verify.VerifierOption{verify.WithTransparencyLog(1)}
	trustedTime := false
	if entity.HasInclusionPromise() {
		options = append(options, verify.WithIntegratedTimestamps(1))
		trustedTime = true
	}
	timestamps, err := entity.Timestamps()
	if err != nil {
		return nil, err
	}
	if len(timestamps) > 0 && len(material.TimestampingAuthorities()) > 0 {
		options = append(options, verify.WithSignedTimestamps(1))
		trustedTime = true
	}
	if !trustedTime {
		return nil, errNoTrustedTime
	}
	content, err := entity.VerificationContent()
	if err != nil {
		return nil, err
	}
	if content.Certificate() != nil {
		options = append(options, verify.WithSignedCertificateTimestamps(1))
	}
	return options, nil
}

// verifyCore verifies the signature, the certificate chain, the transparency log entry and
// the times of the bundle against the trust material, and the artifact against the
// signature, without any identity policy: the caller checks the identity on the result.
func verifyCore(entity verify.SignedEntity, material root.TrustedMaterial, artifact verify.ArtifactPolicyOption, identity verify.PolicyOption) (*verify.VerificationResult, error) {
	options, err := verifierOptions(entity, material)
	if err != nil {
		return nil, err
	}
	verifier, err := verify.NewVerifier(material, options...)
	if err != nil {
		return nil, err
	}
	return verifier.Verify(entity, verify.NewPolicy(artifact, identity))
}
