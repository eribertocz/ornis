// Command ornis-sigstore verifies one Sigstore bundle against one release file, offline,
// with the trust material of DLV-14.10 and the expected signer of DLV-14.12 (TEC-5.2).
//
// It writes one JSON object on standard output and nothing else, and exits with 0 when the
// bundle is verified, 1 when it is not, and 2 when it could not run (TEC-5.3).
package main

import (
	"os"
)

func main() {
	os.Exit(run(os.Args[1:], os.Stdout, productionEnvironment()))
}
