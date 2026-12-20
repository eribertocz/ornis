package verification

import (
	"encoding/hex"

	"github.com/sigstore/sigstore-go/pkg/bundle"
	"github.com/sigstore/sigstore-go/pkg/fulcio/certificate"
	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/sigstore/sigstore-go/pkg/verify"
)

const (
	// minimumBundleVersion is the oldest bundle version accepted for a release file.
	minimumBundleVersion = "v0.3"
	// inTotoPayloadType is the payload type of a DSSE envelope holding an in-toto statement.
	inTotoPayloadType = "application/vnd.in-toto+json"
	// statementType is the type of an in-toto statement, version 1.
	statementType = "https://in-toto.io/Statement/v1"
	// provenancePredicate is the predicate type of SLSA Provenance, version 1 (DLV-4.2).
	provenancePredicate = "https://slsa.dev/provenance/v1"
	// sha256Algorithm is the name of SHA-256 in a statement subject and an artifact policy.
	sha256Algorithm = "sha256"
)

// Artifact is the release file a bundle must sign: its name and its SHA-256.
type Artifact struct {
	// Name is the file name, without directory.
	Name string
	// SHA256 is the SHA-256 of the file.
	SHA256 [32]byte
}

// Signer is the identity DLV-14.12 expects of the certificate: its issuer and its subject,
// compared exactly.
type Signer struct {
	// Issuer is the OIDC issuer of the certificate.
	Issuer string
	// Subject is the subject alternative name of the certificate.
	Subject string
}

// VerifyRelease verifies the bundle of one release file (DLV-4.2, DLV-14.10, DLV-14.12):
// the bundle, version 0.3 or later, signed keyless with a certificate, verifies against the
// trust material; its DSSE envelope holds an in-toto statement whose predicate is SLSA
// Provenance version 1 and whose only subject is the file by name and SHA-256; and its
// certificate has the expected issuer and subject.
func VerifyRelease(bundleJSON []byte, material root.TrustedMaterial, artifact Artifact, signer Signer) Outcome {
	entity, ok := releaseBundle(bundleJSON)
	if !ok {
		return rejected(SignatureInvalid)
	}
	result, err := verifyCore(entity, material, verify.WithArtifactDigest(sha256Algorithm, artifact.SHA256[:]), verify.WithoutIdentitiesUnsafe())
	if err != nil || result.Signature == nil || result.Signature.Certificate == nil {
		return rejected(SignatureInvalid)
	}
	if !statementIsArtifact(result, artifact) {
		return rejected(SignatureInvalid)
	}
	summary := *result.Signature.Certificate
	if !signerMatches(summary, signer) {
		return rejected(SignerUnexpected)
	}
	return Outcome{Result: Verified, Extensions: extensionsOf(summary)}
}

// releaseBundle parses a bundle and keeps it only when DLV-4.2 can accept its form: version
// 0.3 or later, a DSSE envelope of an in-toto statement, and a certificate.
func releaseBundle(bundleJSON []byte) (*bundle.Bundle, bool) {
	var entity bundle.Bundle
	if err := entity.UnmarshalJSON(bundleJSON); err != nil {
		return nil, false
	}
	if !entity.MinVersion(minimumBundleVersion) {
		return nil, false
	}
	envelope, err := entity.Envelope()
	if err != nil || envelope == nil || envelope.RawEnvelope().PayloadType != inTotoPayloadType {
		return nil, false
	}
	content, err := entity.VerificationContent()
	if err != nil || content.Certificate() == nil {
		return nil, false
	}
	return &entity, true
}

// statementIsArtifact tells whether the verified statement is SLSA Provenance version 1
// whose only subject is the artifact, by name and SHA-256 (DLV-4.2).
func statementIsArtifact(result *verify.VerificationResult, artifact Artifact) bool {
	statement := result.Statement
	if statement == nil || statement.GetType() != statementType || statement.GetPredicateType() != provenancePredicate {
		return false
	}
	subjects := statement.GetSubject()
	if len(subjects) != 1 || subjects[0].GetName() != artifact.Name {
		return false
	}
	return subjects[0].GetDigest()[sha256Algorithm] == hex.EncodeToString(artifact.SHA256[:])
}

// signerMatches tells whether the certificate has exactly the expected issuer and subject.
func signerMatches(summary certificate.Summary, signer Signer) bool {
	identity, err := verify.NewShortCertificateIdentity(signer.Issuer, "", signer.Subject, "")
	if err != nil {
		return false
	}
	return identity.Verify(summary) == nil
}

// extensionsOf keeps the certificate extensions that DLV-14.12 names.
func extensionsOf(summary certificate.Summary) *Extensions {
	return &Extensions{
		BuildTrigger:                    summary.BuildTrigger,
		RunnerEnvironment:               summary.RunnerEnvironment,
		SourceRepositoryIdentifier:      summary.SourceRepositoryIdentifier,
		SourceRepositoryOwnerIdentifier: summary.SourceRepositoryOwnerIdentifier,
		SourceRepositoryRef:             summary.SourceRepositoryRef,
	}
}
