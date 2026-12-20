package testsigstore

import (
	"crypto"
	"crypto/sha256"
	"encoding/asn1"
	"time"

	"github.com/digitorus/timestamp"
)

// timeStamp is an RFC 3161 time stamp of the instance's authority over a signature, at the
// given time.
func (instance *Instance) timeStamp(signature []byte, at time.Time) ([]byte, error) {
	digest := sha256.Sum256(signature)
	template := timestamp.Timestamp{
		HashAlgorithm: crypto.SHA256, HashedMessage: digest[:], Time: at,
		Policy: asn1.ObjectIdentifier{1, 3, 6, 1, 4, 1, 57264, 2},
	}
	return template.CreateResponseWithOpts(instance.tsaLeaf, instance.tsaKey, crypto.SHA256)
}
