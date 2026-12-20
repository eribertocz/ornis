package trust

import (
	"os"
	"testing"
	"time"

	"github.com/eribertocz/ornis/tools/ornis-sigstore/internal/testsigstore"
)

// trustFiles are the files of a trust directory the fuzz target replaces, by the first byte of
// its input.
func trustFiles() []string {
	return []string{"2.root.json", "timestamp.json", "snapshot.json", "targets.json", TrustedRootTarget}
}

// FuzzTrustMaterial verifies trust directories with one file replaced by arbitrary bytes: the
// TUF and trusted root parsers never panic, and accept no file the root did not sign (TST-2).
func FuzzTrustMaterial(f *testing.F) {
	instance, err := testsigstore.New()
	if err != nil {
		f.Fatal(err)
	}
	trustedRoot, err := instance.TrustedRootJSON()
	if err != nil {
		f.Fatal(err)
	}
	signed, err := testsigstore.NewRepository(trustedRoot, testsigstore.Epoch().Add(24*time.Hour))
	if err != nil {
		f.Fatal(err)
	}
	files := trustFiles()
	for index, name := range files {
		f.Add(byte(index), signed.Files[name])
	}
	f.Fuzz(func(t *testing.T, selector byte, content []byte) {
		name := files[int(selector)%len(files)]
		read := func(requested string) ([]byte, error) {
			if requested == name {
				return content, nil
			}
			if file, ok := signed.Files[requested]; ok {
				return file, nil
			}
			return nil, os.ErrNotExist
		}
		verified, err := VerifiedTrustedRoot(read, signed.Root, testsigstore.Epoch())
		if err == nil && string(verified) != string(trustedRoot) {
			t.Fatal("trust material the root did not sign was accepted")
		}
	})
}
