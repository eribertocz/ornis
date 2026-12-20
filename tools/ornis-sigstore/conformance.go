//go:build testroot

package main

import (
	"crypto"
	"encoding/hex"
	"errors"
	"flag"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/trust"
	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/verification"
	"github.com/sigstore/sigstore-go/pkg/root"
	"github.com/sigstore/sigstore-go/pkg/verify"
	"github.com/sigstore/sigstore/pkg/cryptoutils"
)

// conformanceTrustVariable names the trust directory of the production Sigstore instance,
// used for a case of the suite that gives no `trusted_root.json`. It is verified against the
// embedded TUF root at the build time, as in production.
const conformanceTrustVariable = "ORNIS_SIGSTORE_CONFORMANCE_TRUST"

// errDigest is the error of a digest that is not `<algorithm>:<hexadecimal>`.
var errDigest = errors.New("the digest is invalid")

// conformanceArguments are the arguments of `verify-bundle`.
type conformanceArguments struct {
	bundle, identity, issuer, trustedRoot, key string
	staging                                    bool
}

// conformanceCommand is `verify-bundle`, in the protocol of the sigstore-conformance suite:
//
//	verify-bundle --bundle <file> (--certificate-identity <subject>
//	    --certificate-oidc-issuer <issuer> | --key <file>) [--trusted-root <file>]
//	    <file or algorithm:hexadecimal digest>
func conformanceCommand(arguments []string, environment environment) (verification.Outcome, error) {
	flags := flag.NewFlagSet("verify-bundle", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	var parsed conformanceArguments
	flags.StringVar(&parsed.bundle, "bundle", "", "")
	flags.StringVar(&parsed.identity, "certificate-identity", "", "")
	flags.StringVar(&parsed.issuer, "certificate-oidc-issuer", "", "")
	flags.StringVar(&parsed.trustedRoot, "trusted-root", "", "")
	flags.StringVar(&parsed.key, "key", "", "")
	flags.BoolVar(&parsed.staging, "staging", false, "")
	if err := flags.Parse(arguments); err != nil || flags.NArg() != 1 || parsed.bundle == "" || parsed.staging {
		return verification.Outcome{}, errArguments
	}
	material, err := conformanceMaterial(parsed.trustedRoot, environment)
	if err != nil {
		return verification.Outcome{}, err
	}
	artifact, closeArtifact, err := conformanceArtifact(flags.Arg(0))
	if err != nil {
		return verification.Outcome{}, err
	}
	defer closeArtifact()
	bundleJSON, err := readBounded(parsed.bundle, maximumBundleBytes)
	if err != nil {
		return verification.Outcome{}, err
	}
	key, err := conformanceKey(parsed.key)
	if err != nil {
		return verification.Outcome{}, err
	}
	signer := conformanceSigner(parsed)
	result := verification.VerifyConformance(bundleJSON, material, artifact, signer, key)
	return verification.Outcome{Result: result}, nil
}

// conformanceMaterial is the `trusted_root.json` of the case, taken directly, or else the
// production trust material, verified as in production.
func conformanceMaterial(trustedRoot string, environment environment) (root.TrustedMaterial, error) {
	if trustedRoot != "" {
		return root.NewTrustedRootFromPath(trustedRoot)
	}
	directory := os.Getenv(conformanceTrustVariable)
	if directory == "" {
		return nil, errArguments
	}
	buildTime, err := environment.buildTime()
	if err != nil {
		return nil, err
	}
	return trust.Load(directory, environment.embeddedRoot, buildTime)
}

// conformanceArtifact is the artifact policy of a file, read whole, or of a digest
// `<algorithm>:<hexadecimal>`.
func conformanceArtifact(fileOrDigest string) (verify.ArtifactPolicyOption, func(), error) {
	algorithm, encoded, isDigest := strings.Cut(fileOrDigest, ":")
	if isDigest && isAlgorithmName(algorithm) && filepath.VolumeName(fileOrDigest) == "" {
		digest, err := hex.DecodeString(encoded)
		if err != nil {
			return nil, nil, errDigest
		}
		return verify.WithArtifactDigest(algorithm, digest), func() {}, nil
	}
	file, err := os.Open(fileOrDigest)
	if err != nil {
		return nil, nil, err
	}
	return verify.WithArtifact(file), func() { _ = file.Close() }, nil
}

// isAlgorithmName tells a digest algorithm, as `sha256`, from the start of a path that holds a
// colon, as the drive of `D:\artifact` on Windows or a directory elsewhere.
func isAlgorithmName(text string) bool {
	for _, character := range text {
		if (character < 'a' || character > 'z') && (character < '0' || character > '9') {
			return false
		}
	}
	return text != ""
}

// conformanceKey is the managed public key of the case, when it gives one.
func conformanceKey(path string) (crypto.PublicKey, error) {
	if path == "" {
		return nil, nil
	}
	encoded, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return cryptoutils.UnmarshalPEMToPublicKey(encoded)
}

// conformanceSigner is the expected signer of the case, when it gives one.
func conformanceSigner(parsed conformanceArguments) *verification.Signer {
	if parsed.identity == "" && parsed.issuer == "" {
		return nil
	}
	return &verification.Signer{Issuer: parsed.issuer, Subject: parsed.identity}
}
