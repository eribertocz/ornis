package testsigstore

import (
	"crypto/ecdsa"
	"crypto/sha256"
	"crypto/x509"
	"encoding/base64"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"net/url"
	"strconv"
)

// Log is the transparency log a bundle is recorded in.
type Log int

const (
	// RekorV1 records a DSSE entry with a signed entry timestamp, as GitHub Actions does today.
	RekorV1 Log = iota
	// RekorV2 records a hashedrekord entry with no signed entry timestamp: the time of the
	// signature comes from an RFC 3161 time stamp.
	RekorV2
)

// Tamper is one invalid signature of the log material.
type Tamper int

const (
	// Untampered leaves every signature valid.
	Untampered Tamper = iota
	// TamperSignedEntryTimestamp breaks the signature of the signed entry timestamp.
	TamperSignedEntryTimestamp
	// TamperCheckpoint breaks the signature of the checkpoint.
	TamperCheckpoint
)

// logEntry is a transparency log entry of a bundle, in the JSON of the bundle format.
type logEntry map[string]any

// rekorV1Entry records a DSSE envelope in the Rekor v1 log, with a signed entry timestamp
// and a proof of inclusion in a tree of one entry.
func (instance *Instance) rekorV1Entry(certificate *x509.Certificate, envelope []byte, payload []byte, signature []byte, integrated int64, tamper Tamper) (logEntry, error) {
	envelopeHash, payloadHash := sha256.Sum256(envelope), sha256.Sum256(payload)
	verifier := pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: certificate.Raw})
	body, err := json.Marshal(map[string]any{
		"apiVersion": "0.0.1", "kind": "dsse",
		"spec": map[string]any{
			"envelopeHash": map[string]string{"algorithm": "sha256", "value": hex.EncodeToString(envelopeHash[:])},
			"payloadHash":  map[string]string{"algorithm": "sha256", "value": hex.EncodeToString(payloadHash[:])},
			"signatures":   []map[string]string{{"signature": base64.StdEncoding.EncodeToString(signature), "verifier": base64.StdEncoding.EncodeToString(verifier)}},
		},
	})
	if err != nil {
		return nil, err
	}
	identifier := keyIdentifier(&instance.rekorKey.PublicKey)
	promise, err := json.Marshal(map[string]any{
		"body": base64.StdEncoding.EncodeToString(body), "integratedTime": integrated,
		"logID": hex.EncodeToString(identifier[:]), "logIndex": 0,
	})
	if err != nil {
		return nil, err
	}
	signedEntryTimestamp, err := signDigest(instance.rekorKey, promise)
	if err != nil {
		return nil, err
	}
	if tamper == TamperSignedEntryTimestamp {
		signedEntryTimestamp[len(signedEntryTimestamp)-1] ^= 1
	}
	entry, err := instance.includedEntry(instance.rekorKey, "rekor.test - 1", body, "dsse", "0.0.1", tamper)
	if err != nil {
		return nil, err
	}
	entry["integratedTime"] = strconv.FormatInt(integrated, 10)
	entry["inclusionPromise"] = map[string]string{"signedEntryTimestamp": base64.StdEncoding.EncodeToString(signedEntryTimestamp)}
	return entry, nil
}

// rekorV2Entry records a DSSE envelope in the Rekor v2 log as a hashedrekord entry over the
// digest of its pre-authentication encoding, with a proof of inclusion and no signed entry
// timestamp.
func (instance *Instance) rekorV2Entry(certificate *x509.Certificate, authenticated []byte, signature []byte, tamper Tamper) (logEntry, error) {
	digest := sha256.Sum256(authenticated)
	body, err := json.Marshal(map[string]any{
		"apiVersion": "0.0.2", "kind": "hashedrekord",
		"spec": map[string]any{"hashedRekordV002": map[string]any{
			"data": map[string]string{"algorithm": "SHA2_256", "digest": base64.StdEncoding.EncodeToString(digest[:])},
			"signature": map[string]any{
				"content": base64.StdEncoding.EncodeToString(signature),
				"verifier": map[string]any{
					"keyDetails":      "PKIX_ECDSA_P256_SHA_256",
					"x509Certificate": map[string]string{"rawBytes": base64.StdEncoding.EncodeToString(certificate.Raw)},
				},
			},
		}},
	})
	if err != nil {
		return nil, err
	}
	address, err := url.Parse(RekorV2URL)
	if err != nil {
		return nil, err
	}
	return instance.includedEntry(instance.log2Key, address.Hostname(), body, "hashedrekord", "0.0.2", tamper)
}

// includedEntry is an entry of index 0 in a tree of size 1, with its proof of inclusion and
// the checkpoint the log signs for that tree.
func (instance *Instance) includedEntry(key *ecdsa.PrivateKey, origin string, body []byte, kind, version string, tamper Tamper) (logEntry, error) {
	identifier := keyIdentifier(&key.PublicKey)
	leaf := sha256.Sum256(append([]byte{0}, body...))
	checkpoint, err := signedCheckpoint(key, origin, leaf[:], tamper == TamperCheckpoint)
	if err != nil {
		return nil, err
	}
	return logEntry{
		"logIndex": "0", "logId": map[string]string{"keyId": base64.StdEncoding.EncodeToString(identifier[:])},
		"kindVersion": map[string]string{"kind": kind, "version": version},
		"inclusionProof": map[string]any{
			"logIndex": "0", "rootHash": base64.StdEncoding.EncodeToString(leaf[:]), "treeSize": "1",
			"hashes": []string{}, "checkpoint": map[string]string{"envelope": checkpoint},
		},
		"canonicalizedBody": base64.StdEncoding.EncodeToString(body),
	}, nil
}

// signedCheckpoint is the signed note of a tree of size 1 with the given root
// (c2sp.org/tlog-checkpoint): the key hint is the first four bytes of the SHA-256 of the key.
func signedCheckpoint(key *ecdsa.PrivateKey, origin string, rootHash []byte, broken bool) (string, error) {
	text := origin + "\n1\n" + base64.StdEncoding.EncodeToString(rootHash) + "\n"
	signature, err := signDigest(key, []byte(text))
	if err != nil {
		return "", err
	}
	if broken {
		signature[len(signature)-1] ^= 1
	}
	identifier := keyIdentifier(&key.PublicKey)
	hinted := binary.BigEndian.AppendUint32(nil, binary.BigEndian.Uint32(identifier[:4]))
	name := origin
	if index := len(origin) - len(" - 1"); index > 0 && origin[index:] == " - 1" {
		name = origin[:index]
	}
	return text + "\n\u2014 " + name + " " + base64.StdEncoding.EncodeToString(append(hinted, signature...)) + "\n", nil
}
