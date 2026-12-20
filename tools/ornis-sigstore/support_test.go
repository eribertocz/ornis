package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

const (
	repository   = "https://github.com/invented-owner/invented-module"
	workflow     = ".github/workflows/release.yml"
	version      = "1.2.3"
	issuer       = "https://token.actions.githubusercontent.com"
	fileName     = "invented-module-1.2.3.sheet.json"
	fileContents = "{\"invented\": true}\n"
)

// release is a signed release file in a directory, with the trust directory of a test TUF
// repository and the environment of a program built at the epoch with that repository's
// root.
type release struct {
	instance               *testsigstore.Instance
	repository             *testsigstore.Repository
	directory, trust, file string
	environment            environment
}

func newRelease(t *testing.T) release {
	t.Helper()
	instance, err := testsigstore.New()
	if err != nil {
		t.Fatal(err)
	}
	trustedRoot, err := instance.TrustedRootJSON()
	if err != nil {
		t.Fatal(err)
	}
	signed, err := testsigstore.NewRepository(trustedRoot, testsigstore.Epoch().Add(24*time.Hour))
	if err != nil {
		t.Fatal(err)
	}
	directory, trust := t.TempDir(), t.TempDir()
	if err := signed.WriteTo(trust); err != nil {
		t.Fatal(err)
	}
	file := filepath.Join(directory, fileName)
	if err := os.WriteFile(file, []byte(fileContents), 0o600); err != nil {
		t.Fatal(err)
	}
	built := func() (time.Time, error) { return testsigstore.Epoch(), nil }
	return release{instance: instance, repository: signed, directory: directory, trust: trust, file: file,
		environment: environment{embeddedRoot: signed.Root, buildTime: built}}
}

// digest is the SHA-256 of the release file, in hexadecimal.
func digest() string {
	sum := sha256.Sum256([]byte(fileContents))
	return hex.EncodeToString(sum[:])
}

// sign writes the bundle of the release file signed with the subject, and returns its path.
func (r release) sign(t *testing.T, subject string) string {
	t.Helper()
	identity := testsigstore.GitHubIdentity(repository, workflow, version, "1000001", "2000002")
	identity.Subject = subject
	statement := testsigstore.Statement("https://slsa.dev/provenance/v1", [2]string{fileName, digest()})
	bundleJSON, err := r.instance.Bundle(testsigstore.Signing{Identity: identity, Statement: statement, Time: testsigstore.Epoch()})
	if err != nil {
		t.Fatal(err)
	}
	path := r.file + ".sigstore.json"
	if err := os.WriteFile(path, bundleJSON, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// expectedSubject is the subject DLV-14.12 expects for the tag.
func expectedSubject() string {
	return repository + "/" + workflow + "@refs/tags/v" + version
}

// verifyArguments are the arguments of `verify` for a bundle of the release file.
func (r release) verifyArguments(bundle string) []string {
	return []string{"verify", "--bundle", bundle, "--trust", r.trust, "--issuer", issuer, "--subject", expectedSubject(), "--file", r.file}
}

// execute runs the program and returns its exit status and the object it wrote.
func execute(t *testing.T, arguments []string, environment environment) (int, map[string]any) {
	t.Helper()
	var stdout bytes.Buffer
	status := run(arguments, &stdout, environment)
	var object map[string]any
	decoder := json.NewDecoder(&stdout)
	if err := decoder.Decode(&object); err != nil {
		t.Fatalf("standard output is not one JSON object: %v", err)
	}
	if decoder.More() {
		t.Fatal("standard output holds more than one JSON object")
	}
	return status, object
}

// expectRun fails the test unless the run exits with the status and writes the result; an
// empty result expects the empty object.
func expectRun(t *testing.T, status int, object map[string]any, expectedStatus int, expectedResult string) {
	t.Helper()
	if status != expectedStatus {
		t.Fatalf("exit %d, expected %d (%v)", status, expectedStatus, object)
	}
	if expectedResult == "" {
		if len(object) != 0 {
			t.Fatalf("object %v, expected {}", object)
		}
		return
	}
	if object["result"] != expectedResult {
		t.Fatalf("result %v, expected %s", object["result"], expectedResult)
	}
}
