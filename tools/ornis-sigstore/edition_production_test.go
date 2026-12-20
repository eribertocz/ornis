//go:build !testroot

package main

import (
	"bytes"
	"testing"

	"github.com/sigstore/sigstore-go/pkg/tuf"
)

func Test_dlv_14_10_the_production_build_has_no_option_that_replaces_the_root(t *testing.T) {
	r := newRelease(t)
	arguments := append(r.verifyArguments(r.sign(t, expectedSubject())), "--tuf-root", r.trust+"/1.root.json")
	status, object := execute(t, arguments, r.environment)
	expectRun(t, status, object, exitIncomplete, "")
}

func Test_dlv_14_10_the_production_build_has_only_the_verify_command(t *testing.T) {
	if commands := commands(); len(commands) != 1 || commands["verify"] == nil {
		t.Fatalf("commands %v", commands)
	}
}

func Test_dlv_14_10_the_production_build_embeds_the_sigstore_tuf_root(t *testing.T) {
	if !bytes.Equal(productionEnvironment().embeddedRoot, tuf.DefaultRoot()) || len(tuf.DefaultRoot()) == 0 {
		t.Fatal("the production build does not embed the Sigstore TUF root")
	}
}
