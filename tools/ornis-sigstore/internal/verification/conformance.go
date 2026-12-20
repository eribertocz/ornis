//go:build testroot

package verification

import (
	"crypto"
	"time"

	"github.com/sigstore/sigstore-go/pkg/bundle"
	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/sigstore/sigstore-go/pkg/verify"
	"github.com/sigstore/sigstore/pkg/signature"
)

// VerifyConformance verifies a bundle as the sigstore-conformance suite asks, with the same
// verification core as production (TEC-5.5): against a managed public key when one is given,
// else against the expected signer, when one is given. It applies no statement policy.
func VerifyConformance(bundleJSON []byte, material root.TrustedMaterial, artifact verify.ArtifactPolicyOption, signer *Signer, key crypto.PublicKey) Result {
	var entity bundle.Bundle
	if err := entity.UnmarshalJSON(bundleJSON); err != nil {
		return SignatureInvalid
	}
	identity := verify.WithoutIdentitiesUnsafe()
	if key != nil {
		managed, err := managedKeyMaterial(key)
		if err != nil {
			return SignatureInvalid
		}
		material = root.TrustedMaterialCollection{managed, material}
		identity = verify.WithKey()
	}
	result, err := verifyCore(&entity, material, artifact, identity)
	if err != nil {
		return SignatureInvalid
	}
	if key == nil && signer != nil {
		if result.Signature == nil || result.Signature.Certificate == nil || !signerMatches(*result.Signature.Certificate, *signer) {
			return SignerUnexpected
		}
	}
	return Verified
}

// managedKeyMaterial is the trust material of one managed public key, valid at every time.
func managedKeyMaterial(key crypto.PublicKey) (root.TrustedMaterial, error) {
	verifier, err := signature.LoadDefaultVerifier(key)
	if err != nil {
		return nil, err
	}
	return root.NewTrustedPublicKeyMaterial(func(string) (root.TimeConstrainedVerifier, error) {
		return root.NewExpiringKey(verifier, time.Time{}, time.Time{}), nil
	}), nil
}
