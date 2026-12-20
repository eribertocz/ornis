package testsigstore

import (
	"crypto"
	"crypto/ed25519"
	"crypto/rand"
	"os"
	"path/filepath"
	"time"

	"github.com/sigstore/sigstore/pkg/signature"
	"github.com/theupdateframework/go-tuf/v2/metadata"
)

// metadataLifetime is how long the root, snapshot and targets metadata of a test repository
// are valid after the epoch.
const metadataLifetime = 10 * 365 * 24 * time.Hour

// Repository is an invented TUF repository that serves one `trusted_root.json`: its first
// root, to embed in place of the Sigstore one, and the files of a trust directory.
type Repository struct {
	// Root is the first root metadata, version 1.
	Root []byte
	// Files are the files of the trust directory, by name.
	Files   map[string][]byte
	rootKey ed25519.PrivateKey
	root    *metadata.Metadata[metadata.RootType]
}

// NewRepository signs a repository whose targets hold `trusted_root.json` and whose
// timestamp expires at the given time; every role has one ed25519 key.
func NewRepository(trustedRoot []byte, timestampExpires time.Time) (*Repository, error) {
	publicKey, rootKey, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return nil, err
	}
	key, err := metadata.KeyFromPublicKey(publicKey)
	if err != nil {
		return nil, err
	}
	rootMetadata := metadata.Root(Epoch().Add(metadataLifetime))
	for _, role := range []string{metadata.ROOT, metadata.TIMESTAMP, metadata.SNAPSHOT, metadata.TARGETS} {
		if err := rootMetadata.Signed.AddKey(key, role); err != nil {
			return nil, err
		}
	}
	repository := &Repository{Files: map[string][]byte{"trusted_root.json": trustedRoot}, rootKey: rootKey, root: rootMetadata}
	if repository.Root, err = signed(rootMetadata, rootKey); err != nil {
		return nil, err
	}
	return repository, repository.signTopLevel(timestampExpires)
}

// signTopLevel signs the targets, the snapshot and the timestamp of the repository.
func (repository *Repository) signTopLevel(timestampExpires time.Time) error {
	targets := metadata.Targets(Epoch().Add(metadataLifetime))
	target, err := metadata.TargetFile().FromBytes("trusted_root.json", repository.Files["trusted_root.json"], "sha256")
	if err != nil {
		return err
	}
	targets.Signed.Targets["trusted_root.json"] = target
	snapshot := metadata.Snapshot(Epoch().Add(metadataLifetime))
	snapshot.Signed.Meta["targets.json"] = metadata.MetaFile(1)
	timestamp := metadata.Timestamp(timestampExpires)
	timestamp.Signed.Meta["snapshot.json"] = metadata.MetaFile(1)
	for name, role := range map[string]interface {
		sign(ed25519.PrivateKey) ([]byte, error)
	}{"targets.json": signer[metadata.TargetsType]{targets}, "snapshot.json": signer[metadata.SnapshotType]{snapshot}, "timestamp.json": signer[metadata.TimestampType]{timestamp}} {
		encoded, err := role.sign(repository.rootKey)
		if err != nil {
			return err
		}
		repository.Files[name] = encoded
	}
	return nil
}

// RotateRoot adds `2.root.json`, signed by the first root key and by itself, with the same
// keys and a new expiry.
func (repository *Repository) RotateRoot(expires time.Time) error {
	repository.root.Signed.Version = 2
	repository.root.Signed.Expires = expires
	repository.root.ClearSignatures()
	encoded, err := signed(repository.root, repository.rootKey)
	if err != nil {
		return err
	}
	repository.Files["2.root.json"] = encoded
	return nil
}

// WriteTo writes the trust directory.
func (repository *Repository) WriteTo(directory string) error {
	for name, content := range repository.Files {
		if err := os.WriteFile(filepath.Join(directory, name), content, 0o600); err != nil {
			return err
		}
	}
	return nil
}

// signer signs one metadata of any role.
type signer[T metadata.Roles] struct {
	metadata *metadata.Metadata[T]
}

// sign signs the metadata and encodes it.
func (role signer[T]) sign(key ed25519.PrivateKey) ([]byte, error) {
	return signed(role.metadata, key)
}

// signed signs metadata with an ed25519 key and encodes it.
func signed[T metadata.Roles](document *metadata.Metadata[T], key ed25519.PrivateKey) ([]byte, error) {
	loaded, err := signature.LoadSigner(key, crypto.Hash(0))
	if err != nil {
		return nil, err
	}
	if _, err := document.Sign(loaded); err != nil {
		return nil, err
	}
	return document.ToBytes(false)
}
