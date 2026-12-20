package main

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"flag"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/verification"
)

const (
	// digestPrefix starts a digest given instead of a file: `sha256:<hexadecimal>`.
	digestPrefix = "sha256:"
	// maximumBundleBytes bounds the bundle read.
	maximumBundleBytes = 16 << 20
)

// errArguments is the error of arguments that do not name one bundle, one trust directory,
// one signer and one file or digest.
var errArguments = errors.New("the arguments are invalid")

// verifyArguments are the arguments of `verify`.
type verifyArguments struct {
	bundle, trust, issuer, subject, file, digest, name string
}

// verifyCommand is `verify`: the production verification of one release file (TEC-5.2).
//
//	ornis-sigstore verify --bundle <file> --trust <directory> --issuer <issuer>
//	    --subject <subject> (--file <file> | --digest sha256:<hexadecimal> --name <name>)
func verifyCommand(arguments []string, environment environment) (verification.Outcome, error) {
	flags := flag.NewFlagSet("verify", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	var parsed verifyArguments
	flags.StringVar(&parsed.bundle, "bundle", "", "")
	flags.StringVar(&parsed.trust, "trust", "", "")
	flags.StringVar(&parsed.issuer, "issuer", "", "")
	flags.StringVar(&parsed.subject, "subject", "", "")
	flags.StringVar(&parsed.file, "file", "", "")
	flags.StringVar(&parsed.digest, "digest", "", "")
	flags.StringVar(&parsed.name, "name", "", "")
	embeddedRoot := editionRootFlag(flags, environment.embeddedRoot)
	if err := flags.Parse(arguments); err != nil || flags.NArg() != 0 || !parsed.complete() {
		return verification.Outcome{}, errArguments
	}
	artifact, err := parsed.artifact()
	if err != nil {
		return verification.Outcome{}, err
	}
	rootBytes, err := embeddedRoot()
	if err != nil {
		return verification.Outcome{}, err
	}
	material, err := loadTrust(parsed.trust, rootBytes, environment)
	if err != nil {
		return verification.Outcome{}, err
	}
	bundleJSON, err := readBounded(parsed.bundle, maximumBundleBytes)
	if err != nil {
		return verification.Outcome{}, err
	}
	signer := verification.Signer{Issuer: parsed.issuer, Subject: parsed.subject}
	return verification.VerifyRelease(bundleJSON, material, artifact, signer), nil
}

// complete tells whether every required argument is given, and exactly one of a file and a
// digest with its name.
func (parsed verifyArguments) complete() bool {
	if parsed.bundle == "" || parsed.trust == "" || parsed.issuer == "" || parsed.subject == "" {
		return false
	}
	if parsed.file != "" {
		return parsed.digest == "" && parsed.name == ""
	}
	return parsed.digest != "" && parsed.name != ""
}

// artifact is the release file of the arguments: the name and SHA-256 of the file, or the
// digest and name given.
func (parsed verifyArguments) artifact() (verification.Artifact, error) {
	if parsed.file != "" {
		digest, err := fileSHA256(parsed.file)
		return verification.Artifact{Name: filepath.Base(parsed.file), SHA256: digest}, err
	}
	digest, err := parseDigest(parsed.digest)
	return verification.Artifact{Name: parsed.name, SHA256: digest}, err
}

// parseDigest reads `sha256:<64 hexadecimal digits>`.
func parseDigest(text string) ([sha256.Size]byte, error) {
	var digest [sha256.Size]byte
	encoded, ok := strings.CutPrefix(text, digestPrefix)
	if !ok || len(encoded) != hex.EncodedLen(sha256.Size) {
		return digest, errArguments
	}
	if _, err := hex.Decode(digest[:], []byte(encoded)); err != nil {
		return digest, errArguments
	}
	return digest, nil
}

// fileSHA256 is the SHA-256 of a file, read as a stream.
func fileSHA256(path string) ([sha256.Size]byte, error) {
	var digest [sha256.Size]byte
	file, err := os.Open(path)
	if err != nil {
		return digest, err
	}
	defer file.Close()
	hash := sha256.New()
	if _, err := io.Copy(hash, file); err != nil {
		return digest, err
	}
	copy(digest[:], hash.Sum(nil))
	return digest, nil
}

// readBounded reads a file, refusing one larger than the bound.
func readBounded(path string, bound int64) ([]byte, error) {
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()
	content, err := io.ReadAll(io.LimitReader(file, bound+1))
	if err != nil {
		return nil, err
	}
	if int64(len(content)) > bound {
		return nil, errArguments
	}
	return content, nil
}
