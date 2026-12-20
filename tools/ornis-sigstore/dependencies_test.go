package main

import (
	"go/build"
	"path/filepath"
	"strings"
	"testing"
)

const modulePath = "github.com/eribertocz/ornis/tools/ornis-sigstore"

// productionImports are the packages outside the module that the production program imports
// directly, across every package of the module it uses.
func productionImports(t *testing.T) map[string]bool {
	t.Helper()
	context := build.Default
	context.BuildTags = nil
	external := map[string]bool{}
	pending, seen := []string{"."}, map[string]bool{}
	for len(pending) > 0 {
		directory := pending[0]
		pending = pending[1:]
		if seen[directory] {
			continue
		}
		seen[directory] = true
		found, err := context.ImportDir(directory, 0)
		if err != nil {
			t.Fatal(err)
		}
		for _, imported := range found.Imports {
			if local, ok := strings.CutPrefix(imported, modulePath+"/"); ok && !strings.Contains(local, "testsigstore") {
				pending = append(pending, filepath.FromSlash(local))
			} else {
				external[imported] = true
			}
		}
	}
	return external
}

func Test_tec_5_2_sigstore_go_is_the_only_sigstore_dependency_of_the_production_program(t *testing.T) {
	imports := productionImports(t)
	for imported := range imports {
		if strings.HasPrefix(imported, "github.com/sigstore/") && !strings.HasPrefix(imported, "github.com/sigstore/sigstore-go/") {
			t.Errorf("the production program imports %s", imported)
		}
		if strings.Contains(imported, "testsigstore") || imported == "net/http" {
			t.Errorf("the production program imports %s", imported)
		}
	}
	if !imports["github.com/sigstore/sigstore-go/pkg/verify"] {
		t.Fatal("the production program does not verify with sigstore-go")
	}
}
