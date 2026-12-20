package testsigstore

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"time"
)

const (
	// BundleMediaType is the media type of a bundle of version 0.3.
	BundleMediaType = "application/vnd.dev.sigstore.bundle.v0.3+json"
	// InTotoPayloadType is the payload type of an in-toto statement in a DSSE envelope.
	InTotoPayloadType = "application/vnd.in-toto+json"
	// certificateLead is how long before the signature its certificate starts to be valid.
	certificateLead = time.Minute
)

// Signing describes one bundle the instance signs.
type Signing struct {
	// Identity is what the certificate says of the signer.
	Identity Identity
	// Statement is the payload of the DSSE envelope.
	Statement []byte
	// Time is the time of the signature: the certificate is valid from one minute before it
	// for ten minutes, and a Rekor v1 entry is integrated at it.
	Time time.Time
	// Log is the transparency log of the entry.
	Log Log
	// TimeStamp, when set, adds an RFC 3161 time stamp at that time.
	TimeStamp *time.Time
	// Tamper breaks one signature of the log material.
	Tamper Tamper
	// MediaType replaces the media type of version 0.3 when set.
	MediaType string
	// IntegratedTime, when set, replaces Time as the time integrated in a Rekor v1 entry.
	IntegratedTime *time.Time
	// WithoutCertificateTimestamp leaves the SCT out of the certificate.
	WithoutCertificateTimestamp bool
}

// integrated is the time integrated in a Rekor v1 entry, in seconds.
func (signing Signing) integrated() int64 {
	if signing.IntegratedTime != nil {
		return signing.IntegratedTime.Unix()
	}
	return signing.Time.Unix()
}

// Bundle signs a DSSE envelope of the statement and returns its bundle, in JSON.
func (instance *Instance) Bundle(signing Signing) ([]byte, error) {
	key, err := newKey()
	if err != nil {
		return nil, err
	}
	certificate, err := instance.signingCertificate(signing.Identity, &key.PublicKey, signing.Time.Add(-certificateLead), !signing.WithoutCertificateTimestamp)
	if err != nil {
		return nil, err
	}
	authenticated := preAuthenticationEncoding(InTotoPayloadType, signing.Statement)
	signature, err := signDigest(key, authenticated)
	if err != nil {
		return nil, err
	}
	envelope := map[string]any{
		"payload": base64.StdEncoding.EncodeToString(signing.Statement), "payloadType": InTotoPayloadType,
		"signatures": []map[string]string{{"sig": base64.StdEncoding.EncodeToString(signature)}},
	}
	encodedEnvelope, err := json.Marshal(envelope)
	if err != nil {
		return nil, err
	}
	var entry logEntry
	if signing.Log == RekorV2 {
		entry, err = instance.rekorV2Entry(certificate, authenticated, signature, signing.Tamper)
	} else {
		entry, err = instance.rekorV1Entry(certificate, encodedEnvelope, signing.Statement, signature, signing.integrated(), signing.Tamper)
	}
	if err != nil {
		return nil, err
	}
	material := map[string]any{
		"certificate": map[string]string{"rawBytes": base64.StdEncoding.EncodeToString(certificate.Raw)},
		"tlogEntries": []logEntry{entry},
	}
	if signing.TimeStamp != nil {
		stamp, err := instance.timeStamp(signature, *signing.TimeStamp)
		if err != nil {
			return nil, err
		}
		material["timestampVerificationData"] = map[string]any{
			"rfc3161Timestamps": []map[string]string{{"signedTimestamp": base64.StdEncoding.EncodeToString(stamp)}},
		}
	}
	mediaType := signing.MediaType
	if mediaType == "" {
		mediaType = BundleMediaType
	}
	return json.Marshal(map[string]any{"mediaType": mediaType, "verificationMaterial": material, "dsseEnvelope": envelope})
}

// preAuthenticationEncoding is the message a DSSE signature covers.
func preAuthenticationEncoding(payloadType string, payload []byte) []byte {
	return fmt.Appendf(nil, "DSSEv1 %d %s %d %s", len(payloadType), payloadType, len(payload), payload)
}

// Statement is an in-toto statement, version 1, with the given predicate type and subjects,
// each a name and its SHA-256 in hexadecimal.
func Statement(predicateType string, subjects ...[2]string) []byte {
	described := make([]map[string]any, 0, len(subjects))
	for _, subject := range subjects {
		described = append(described, map[string]any{"name": subject[0], "digest": map[string]string{"sha256": subject[1]}})
	}
	encoded, _ := json.Marshal(map[string]any{
		"_type": "https://in-toto.io/Statement/v1", "subject": described,
		"predicateType": predicateType, "predicate": map[string]any{"buildDefinition": map[string]any{}},
	})
	return encoded
}
