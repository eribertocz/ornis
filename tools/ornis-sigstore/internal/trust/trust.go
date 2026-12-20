// Package trust verifies the Sigstore trust material a release carries, offline, against the
// embedded TUF root (DLV-14.10): the TUF metadata for its signatures, thresholds, versions
// and the length and hashes of `trusted_root.json`, and its expiry against the build time of
// the program, never against the current clock.
package trust

import (
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strconv"
	"time"

	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/theupdateframework/go-tuf/v2/metadata"
	"github.com/theupdateframework/go-tuf/v2/metadata/trustedmetadata"
)

const (
	// TrustedRootTarget is the name of the TUF target that holds the trust material.
	TrustedRootTarget = "trusted_root.json"
	// timestampFile, snapshotFile and targetsFile are the top-level TUF metadata files.
	timestampFile = "timestamp.json"
	snapshotFile  = "snapshot.json"
	targetsFile   = "targets.json"
	// rootSuffix ends the name of each root newer than the embedded one: `<version>.root.json`.
	rootSuffix = ".root.json"
	// maximumFileBytes bounds every file read from the trust directory.
	maximumFileBytes = 16 << 20
)

// ErrTrustMaterial is the error of trust material that does not verify, cannot be read or is
// expired at the build time of the program. The verification of a bundle cannot run.
var ErrTrustMaterial = errors.New("the trust material does not verify")

// Load reads the trust directory, verifies it against the embedded TUF root at the build
// time, and returns the trust material of its `trusted_root.json`.
//
// The directory holds `<version>.root.json` for every root after the embedded one, in
// sequence, then `timestamp.json`, `snapshot.json`, `targets.json` and `trusted_root.json`.
func Load(directory string, embeddedRoot []byte, buildTime time.Time) (*root.TrustedRoot, error) {
	content, err := VerifiedTrustedRoot(directoryReader(directory), embeddedRoot, buildTime)
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrTrustMaterial, err)
	}
	material, err := root.NewTrustedRootFromJSON(content)
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrTrustMaterial, err)
	}
	return material, nil
}

// Reader reads one file of the trust material by name; a missing file is os.ErrNotExist.
type Reader func(name string) ([]byte, error)

// VerifiedTrustedRoot runs the TUF client workflow over the files of the reader, without
// network, and returns the content of `trusted_root.json` once its length and hashes are
// verified.
func VerifiedTrustedRoot(read Reader, embeddedRoot []byte, buildTime time.Time) ([]byte, error) {
	trusted, err := trustedmetadata.New(embeddedRoot)
	if err != nil {
		return nil, err
	}
	trusted.RefTime = buildTime.UTC()
	if err := updateRoots(trusted, read); err != nil {
		return nil, err
	}
	if err := updateTopLevel(trusted, read); err != nil {
		return nil, err
	}
	target, ok := trusted.Targets[metadata.TARGETS].Signed.Targets[TrustedRootTarget]
	if !ok {
		return nil, errors.New("the targets metadata does not list " + TrustedRootTarget)
	}
	content, err := read(TrustedRootTarget)
	if err != nil {
		return nil, err
	}
	if err := target.VerifyLengthHashes(content); err != nil {
		return nil, err
	}
	return content, nil
}

// updateRoots loads every root after the trusted one, in version order, until the next
// version has no file.
func updateRoots(trusted *trustedmetadata.TrustedMetadata, read Reader) error {
	for {
		name := strconv.FormatInt(trusted.Root.Signed.Version+1, 10) + rootSuffix
		content, err := read(name)
		if errors.Is(err, os.ErrNotExist) {
			return nil
		}
		if err != nil {
			return err
		}
		if _, err := trusted.UpdateRoot(content); err != nil {
			return err
		}
	}
}

// updateTopLevel loads the timestamp, the snapshot and the targets, in this order; each step
// checks the signatures, thresholds, versions, hashes and expiry the TUF specification asks.
func updateTopLevel(trusted *trustedmetadata.TrustedMetadata, read Reader) error {
	timestamp, err := read(timestampFile)
	if err != nil {
		return err
	}
	if _, err := trusted.UpdateTimestamp(timestamp); err != nil {
		return err
	}
	snapshot, err := read(snapshotFile)
	if err != nil {
		return err
	}
	if _, err := trusted.UpdateSnapshot(snapshot, false); err != nil {
		return err
	}
	targets, err := read(targetsFile)
	if err != nil {
		return err
	}
	_, err = trusted.UpdateTargets(targets)
	return err
}

// directoryReader reads the files of a trust directory, refusing one larger than the bound.
func directoryReader(directory string) Reader {
	return func(name string) ([]byte, error) {
		return readBounded(filepath.Join(directory, name))
	}
}

// readBounded reads one file, refusing one larger than the bound.
func readBounded(path string) ([]byte, error) {
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()
	content, err := io.ReadAll(io.LimitReader(file, maximumFileBytes+1))
	if err != nil {
		return nil, err
	}
	if len(content) > maximumFileBytes {
		return nil, errors.New(filepath.Base(path) + " is larger than the bound")
	}
	return content, nil
}
