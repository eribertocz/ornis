// Package testsigstore builds invented Sigstore material for the tests: a test instance with
// its certificate authority, certificate transparency log, transparency logs and time stamp
// authority, the bundles it signs and a TUF repository that serves its `trusted_root.json`.
// Nothing of it is a copy of a real release (ENG-2.3); it is never part of the program.
package testsigstore

import (
	"crypto"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/asn1"
	"encoding/hex"
	"math/big"
	"time"

	"github.com/sigstore/sigstore-go/pkg/root"
)

const (
	// RekorURL is the base URL of the Rekor v1 log of the instance.
	RekorURL = "https://rekor.test"
	// RekorV2URL is the base URL of the Rekor v2 log; its host is the checkpoint origin.
	RekorV2URL = "https://log2.rekor.test"
	// trustedRootMediaType is the media type of `trusted_root.json`.
	trustedRootMediaType = "application/vnd.dev.sigstore.trustedroot+json;version=0.1"
	// authorityLifetime is how long the authorities of the instance are valid around Epoch.
	authorityLifetime = 365 * 24 * time.Hour
)

// Epoch is the reference time of every test instance: its authorities are valid a year before
// and after it, so that every test bundle lies in the past of the clock that runs the tests.
func Epoch() time.Time {
	return time.Date(2026, time.March, 1, 12, 0, 0, 0, time.UTC)
}

// Instance is an invented Sigstore instance: every key and certificate is generated at
// creation.
type Instance struct {
	caRoot, caIntermediate   *x509.Certificate
	caKey                    *ecdsa.PrivateKey
	ctKey, rekorKey, log2Key *ecdsa.PrivateKey
	tsaRoot, tsaLeaf         *x509.Certificate
	tsaKey                   *ecdsa.PrivateKey
}

// New generates a test instance.
func New() (*Instance, error) {
	instance := &Instance{}
	var err error
	keys := []**ecdsa.PrivateKey{&instance.ctKey, &instance.rekorKey, &instance.log2Key}
	for _, key := range keys {
		if *key, err = newKey(); err != nil {
			return nil, err
		}
	}
	if instance.caRoot, instance.caIntermediate, instance.caKey, err = newChain("ca", x509.ExtKeyUsageCodeSigning); err != nil {
		return nil, err
	}
	if instance.tsaRoot, instance.tsaLeaf, instance.tsaKey, err = newChain("tsa", x509.ExtKeyUsageTimeStamping); err != nil {
		return nil, err
	}
	return instance, nil
}

// TrustedRoot is the trust material of the instance.
func (instance *Instance) TrustedRoot() (*root.TrustedRoot, error) {
	start := Epoch().Add(-authorityLifetime)
	authority := &root.FulcioCertificateAuthority{
		Root: instance.caRoot, Intermediates: []*x509.Certificate{instance.caIntermediate},
		ValidityPeriodStart: start, URI: "https://ca.test",
	}
	stamper := &root.SigstoreTimestampingAuthority{
		Root: instance.tsaRoot, Leaf: instance.tsaLeaf, ValidityPeriodStart: start, URI: "https://tsa.test",
	}
	logs := map[string]*root.TransparencyLog{}
	for url, key := range map[string]*ecdsa.PrivateKey{RekorURL: instance.rekorKey, RekorV2URL: instance.log2Key} {
		log := transparencyLog(url, key, start)
		logs[hex.EncodeToString(log.ID)] = log
	}
	ctLog := transparencyLog("https://ct.test", instance.ctKey, start)
	return root.NewTrustedRoot(trustedRootMediaType, []root.CertificateAuthority{authority},
		map[string]*root.TransparencyLog{hex.EncodeToString(ctLog.ID): ctLog},
		[]root.TimestampingAuthority{stamper}, logs)
}

// TrustedRootJSON is the `trusted_root.json` of the instance.
func (instance *Instance) TrustedRootJSON() ([]byte, error) {
	material, err := instance.TrustedRoot()
	if err != nil {
		return nil, err
	}
	return material.MarshalJSON()
}

// transparencyLog describes one log of the instance: its identifier is the SHA-256 of its key.
func transparencyLog(url string, key *ecdsa.PrivateKey, start time.Time) *root.TransparencyLog {
	identifier := keyIdentifier(&key.PublicKey)
	return &root.TransparencyLog{
		BaseURL: url, ID: identifier[:], ValidityPeriodStart: start,
		HashFunc: crypto.SHA256, PublicKey: &key.PublicKey, SignatureHashFunc: crypto.SHA256,
	}
}

// keyIdentifier is the SHA-256 of the DER public key, the identifier of a log.
func keyIdentifier(key *ecdsa.PublicKey) [sha256.Size]byte {
	encoded, _ := x509.MarshalPKIXPublicKey(key)
	return sha256.Sum256(encoded)
}

// newKey generates an ECDSA P-256 key.
func newKey() (*ecdsa.PrivateKey, error) {
	return ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
}

// newChain generates a root certificate and the certificate it signs for one usage: an
// intermediate authority for code signing, a time stamping leaf for time stamps.
func newChain(name string, usage x509.ExtKeyUsage) (*x509.Certificate, *x509.Certificate, *ecdsa.PrivateKey, error) {
	rootKey, err := newKey()
	if err != nil {
		return nil, nil, nil, err
	}
	rootTemplate := authorityTemplate(name+"-root", x509.KeyUsageCertSign, nil, true)
	rootCertificate, err := createCertificate(rootTemplate, rootTemplate, &rootKey.PublicKey, rootKey)
	if err != nil {
		return nil, nil, nil, err
	}
	childKey, err := newKey()
	if err != nil {
		return nil, nil, nil, err
	}
	isAuthority := usage == x509.ExtKeyUsageCodeSigning
	keyUsage := x509.KeyUsageDigitalSignature
	if isAuthority {
		keyUsage = x509.KeyUsageCertSign
	}
	childTemplate := authorityTemplate(name+"-child", keyUsage, []x509.ExtKeyUsage{usage}, isAuthority)
	if !isAuthority {
		childTemplate.ExtraExtensions = []pkix.Extension{criticalTimeStampingUsage()}
	}
	child, err := createCertificate(childTemplate, rootCertificate, &childKey.PublicKey, rootKey)
	if err != nil {
		return nil, nil, nil, err
	}
	return rootCertificate, child, childKey, nil
}

// authorityTemplate is the template of a certificate of the instance, valid around Epoch.
func authorityTemplate(name string, keyUsage x509.KeyUsage, usages []x509.ExtKeyUsage, isAuthority bool) *x509.Certificate {
	return &x509.Certificate{
		SerialNumber: big.NewInt(1), Subject: pkix.Name{CommonName: name, Organization: []string{"test"}},
		NotBefore: Epoch().Add(-authorityLifetime), NotAfter: Epoch().Add(authorityLifetime),
		KeyUsage: keyUsage, ExtKeyUsage: usages, BasicConstraintsValid: true, IsCA: isAuthority,
	}
}

// criticalTimeStampingUsage is the extended key usage of a time stamping leaf, critical as
// RFC 3161 asks.
func criticalTimeStampingUsage() pkix.Extension {
	value, _ := asn1.Marshal([]asn1.ObjectIdentifier{{1, 3, 6, 1, 5, 5, 7, 3, 8}})
	return pkix.Extension{Id: asn1.ObjectIdentifier{2, 5, 29, 37}, Critical: true, Value: value}
}

// createCertificate signs a template with the parent's key.
func createCertificate(template, parent *x509.Certificate, key crypto.PublicKey, signer crypto.Signer) (*x509.Certificate, error) {
	encoded, err := x509.CreateCertificate(rand.Reader, template, parent, key, signer)
	if err != nil {
		return nil, err
	}
	return x509.ParseCertificate(encoded)
}
