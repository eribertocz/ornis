// An invented authority for one run: a root and one leaf for the invented names. The browser
// trusts the leaf by the digest of its key, so no store of this computer is changed for it. The
// provider trusts the root for its sign-out notices: on Linux by `SSL_CERT_FILE` of its own
// process, on Windows by the store of the system, from which `forget` takes it out. The root can only
// vouch for names under `localhost`, and its key is deleted as soon as the leaf is signed, so a run
// that is ended by force leaves nothing that is of use to anybody.

import { execFileSync } from "node:child_process";
import { createHash, X509Certificate } from "node:crypto";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { WINDOWS } from "./program.mjs";

/**
 * The host name of the provider, and those of the invented modules and of the console of Ornis. A
 * browser gives every name under `localhost` the loopback, with no server of names and no setting.
 */
export const PROVIDER_HOST = "id.ornis.localhost";
export const CONSOLE_HOST = "ornis.localhost";
export const CLIENT_HOSTS = [CONSOLE_HOST, "ceyx.ornis.localhost", "nucifraga.ornis.localhost"];

// More than a year, for the test that puts the clock one year ahead.
const DAYS = "500";

function openssl(folder, ...words) {
  execFileSync("openssl", words, { cwd: folder, stdio: ["ignore", "ignore", "pipe"] });
}

/** Make the authority in `folder`. */
export function makeAuthority(folder) {
  const names = [PROVIDER_HOST, ...CLIENT_HOSTS, "localhost"].map((name) => `DNS:${name}`).join(",");
  writeFileSync(join(folder, "root.cnf"), "[req]\ndistinguished_name=name\nx509_extensions=root\nprompt=no\n[name]\nCN=ornis identity tests\n[root]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign\nsubjectKeyIdentifier=hash\nnameConstraints=critical,permitted;DNS:localhost,excluded;IP:0.0.0.0/0.0.0.0,excluded;IP:0:0:0:0:0:0:0:0/0:0:0:0:0:0:0:0\n");
  writeFileSync(join(folder, "leaf.cnf"), `basicConstraints=CA:FALSE\nkeyUsage=digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=${names}\nauthorityKeyIdentifier=keyid\n`);
  writeFileSync(join(folder, "request.cnf"), "[req]\ndistinguished_name=name\nprompt=no\n[name]\nCN=ornis identity leaf\n");
  const key = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes"];
  openssl(folder, "req", "-x509", ...key, "-config", "root.cnf", "-days", DAYS, "-keyout", "root-key.pem", "-out", "root.pem");
  openssl(folder, "req", "-new", ...key, "-config", "request.cnf", "-keyout", "leaf-key.pem", "-out", "leaf.csr");
  openssl(folder, "x509", "-req", "-in", "leaf.csr", "-CA", "root.pem", "-CAkey", "root-key.pem", "-set_serial", "7", "-days", DAYS, "-extfile", "leaf.cnf", "-out", "leaf.pem");
  // Nobody signs with this root again, also when the run is ended before it is forgotten.
  rmSync(join(folder, "root-key.pem"));
  const leaf = readFileSync(join(folder, "leaf.pem"), "utf8");
  const certificate = new X509Certificate(leaf);
  const root = readFileSync(join(folder, "root.pem"), "utf8");
  const thumbprint = new X509Certificate(root).fingerprint.replaceAll(":", "");
  if (WINDOWS) {
    execFileSync("certutil", ["-addstore", "-f", "Root", join(folder, "root.pem")], { stdio: "ignore" });
  }
  return {
    root,
    rootFile: join(folder, "root.pem"),
    leafFile: join(folder, "leaf.pem"),
    keyFile: join(folder, "leaf-key.pem"),
    leaf,
    key: readFileSync(join(folder, "leaf-key.pem"), "utf8"),
    leafDigest: createHash("sha256").update(certificate.publicKey.export({ type: "spki", format: "der" })).digest("base64"),
    forget() {
      if (WINDOWS) {
        execFileSync("certutil", ["-delstore", "Root", thumbprint], { stdio: "ignore" });
      }
    },
  };
}
