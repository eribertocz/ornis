// P4: leaves signed, in the test only, with the intermediate key for a name outside the
// installation and for an IP address, served, and opened in Chromium (NET-2.3).

import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:https";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { dataFolder } from "./candidate.mjs";
import { OTHER_HOST } from "./browser.mjs";

/** A leaf for `subjectAltName`, signed with the intermediate of the authority; its PEM and key. */
function forgedLeaf(folder, name, subjectAltName) {
  const authority = join(dataFolder(), "authority");
  const [key, request, certificate, extensions] = ["key", "csr", "pem", "cnf"].map((suffix) => join(folder, `${name}.${suffix}`));
  writeFileSync(extensions, `subjectAltName=${subjectAltName}\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature\nextendedKeyUsage=serverAuth\n`);
  const steps = [
    ["req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", key, "-subj", `/CN=${name}`, "-out", request],
    ["x509", "-req", "-in", request, "-CA", join(authority, "intermediate.pem"), "-CAkey", join(authority, "intermediate-key.pem"), "-set_serial", "7", "-days", "2", "-extfile", extensions, "-out", certificate],
  ];
  for (const step of steps) {
    if (spawnSync("openssl", step, { stdio: "ignore" }).status !== 0) {
      return undefined;
    }
  }
  const chain = readFileSync(certificate, "utf8") + readFileSync(join(authority, "intermediate.pem"), "utf8");
  return { cert: chain, key: readFileSync(key, "utf8") };
}

/** Whether Chromium refuses `address`, served with `leaf`. */
async function refused(page, leaf, host) {
  const server = createServer(leaf, (request, answer) => answer.end("served"));
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = `https://${host}:${server.address().port}/`;
  let error = "";
  await page.goto(address).catch((thrown) => {
    error = String(thrown);
  });
  await new Promise((resolve) => server.close(resolve));
  return /ERR_CERT|ERR_SSL/.test(error);
}

/** P4: both leaves refused by Chromium. */
export async function p4(t) {
  const folder = mkdtempSync(join(tmpdir(), "ornis-p4-"));
  try {
    const other = forgedLeaf(folder, OTHER_HOST, `DNS:${OTHER_HOST}`);
    const address = forgedLeaf(folder, "address", "IP:127.0.0.1");
    if (!other || !address) {
      return ["yellow", "The leaves of P4 could not be signed in the test"];
    }
    const page = await (await t.browser.newContext()).newPage();
    const name = await refused(page, other, OTHER_HOST);
    const ip = await refused(page, address, "127.0.0.1");
    await page.context().close();
    if (name && ip) {
      return ["green", ""];
    }
    return ["red", name ? "Chromium accepted the leaf for 127.0.0.1" : `Chromium accepted the leaf for ${OTHER_HOST}`];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
