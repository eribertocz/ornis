package testsigstore

import (
	"crypto/ecdsa"
	"crypto/rand"
	"crypto/sha256"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/asn1"
	"math/big"
	"net/url"
	"time"

	"golang.org/x/crypto/cryptobyte"
)

const (
	// certificateLifetime is how long a signing certificate is valid, as Fulcio gives it.
	certificateLifetime = 10 * time.Minute
	// tlsSHA256 and tlsECDSA name the algorithms of an SCT signature (RFC 5246).
	tlsSHA256 = 4
	tlsECDSA  = 3
	// precertificateEntry is the log entry type of an embedded SCT (RFC 6962).
	precertificateEntry = 1
)

// Identity is what the signing certificate says of the signer: its issuer and subject, and
// the extensions of the workflow that DLV-14.12 names.
type Identity struct {
	Issuer, Subject                                                   string
	BuildTrigger, RunnerEnvironment, RepositoryIdentifier, Ref, Owner string
}

// GitHubIdentity is the identity of a release workflow of GitHub Actions run by a push of the
// tag `v<version>` on a GitHub-hosted runner.
func GitHubIdentity(repository, workflow, version, repositoryIdentifier, ownerIdentifier string) Identity {
	return Identity{
		Issuer: "https://token.actions.githubusercontent.com", Subject: repository + "/" + workflow + "@refs/tags/v" + version,
		BuildTrigger: "push", RunnerEnvironment: "github-hosted", RepositoryIdentifier: repositoryIdentifier,
		Ref: "refs/tags/v" + version, Owner: ownerIdentifier,
	}
}

// fulcioExtension is the object identifier of a Fulcio extension `1.3.6.1.4.1.57264.1.<n>`.
func fulcioExtension(number int, value string) pkix.Extension {
	encoded, _ := asn1.MarshalWithParams(value, "utf8")
	return pkix.Extension{Id: asn1.ObjectIdentifier{1, 3, 6, 1, 4, 1, 57264, 1, number}, Value: encoded}
}

// signingCertificate issues the certificate of a signing key, valid from notBefore for the
// certificate lifetime, with an embedded SCT of the instance's log when asked.
func (instance *Instance) signingCertificate(identity Identity, key *ecdsa.PublicKey, notBefore time.Time, withTimestamp bool) (*x509.Certificate, error) {
	subject, err := url.Parse(identity.Subject)
	if err != nil {
		return nil, err
	}
	template := &x509.Certificate{
		SerialNumber: big.NewInt(notBefore.UnixNano()), NotBefore: notBefore, NotAfter: notBefore.Add(certificateLifetime),
		KeyUsage: x509.KeyUsageDigitalSignature, ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageCodeSigning},
		URIs: []*url.URL{subject},
		ExtraExtensions: []pkix.Extension{
			fulcioExtension(8, identity.Issuer), fulcioExtension(11, identity.RunnerEnvironment),
			fulcioExtension(14, identity.Ref), fulcioExtension(15, identity.RepositoryIdentifier),
			fulcioExtension(17, identity.Owner), fulcioExtension(20, identity.BuildTrigger),
		},
	}
	precertificate, err := createCertificate(template, instance.caIntermediate, key, instance.caKey)
	if err != nil || !withTimestamp {
		return precertificate, err
	}
	timestamps, err := instance.timestampList(precertificate.RawTBSCertificate, notBefore)
	if err != nil {
		return nil, err
	}
	template.ExtraExtensions = append(template.ExtraExtensions, timestamps)
	return createCertificate(template, instance.caIntermediate, key, instance.caKey)
}

// timestampList is the extension of one SCT over the certificate without it (RFC 6962).
func (instance *Instance) timestampList(tbsCertificate []byte, at time.Time) (pkix.Extension, error) {
	logIdentifier := keyIdentifier(&instance.ctKey.PublicKey)
	milliseconds := uint64(at.UnixMilli())
	issuerKeyHash := sha256.Sum256(instance.caIntermediate.RawSubjectPublicKeyInfo)
	var input cryptobyte.Builder
	input.AddUint8(0)
	input.AddUint8(0)
	input.AddUint64(milliseconds)
	input.AddUint16(precertificateEntry)
	input.AddBytes(issuerKeyHash[:])
	input.AddUint24LengthPrefixed(func(builder *cryptobyte.Builder) { builder.AddBytes(tbsCertificate) })
	input.AddUint16(0)
	message, err := input.Bytes()
	if err != nil {
		return pkix.Extension{}, err
	}
	signature, err := signDigest(instance.ctKey, message)
	if err != nil {
		return pkix.Extension{}, err
	}
	var list cryptobyte.Builder
	list.AddUint16LengthPrefixed(func(timestamps *cryptobyte.Builder) {
		timestamps.AddUint16LengthPrefixed(func(timestamp *cryptobyte.Builder) {
			timestamp.AddUint8(0)
			timestamp.AddBytes(logIdentifier[:])
			timestamp.AddUint64(milliseconds)
			timestamp.AddUint16(0)
			timestamp.AddUint8(tlsSHA256)
			timestamp.AddUint8(tlsECDSA)
			timestamp.AddUint16LengthPrefixed(func(value *cryptobyte.Builder) { value.AddBytes(signature) })
		})
	})
	encodedList, err := list.Bytes()
	if err != nil {
		return pkix.Extension{}, err
	}
	value, err := asn1.Marshal(encodedList)
	if err != nil {
		return pkix.Extension{}, err
	}
	return pkix.Extension{Id: asn1.ObjectIdentifier{1, 3, 6, 1, 4, 1, 11129, 2, 4, 2}, Value: value}, nil
}

// signDigest signs the SHA-256 of a message with ECDSA, in ASN.1.
func signDigest(key *ecdsa.PrivateKey, message []byte) ([]byte, error) {
	digest := sha256.Sum256(message)
	return ecdsa.SignASN1(rand.Reader, key, digest[:])
}
