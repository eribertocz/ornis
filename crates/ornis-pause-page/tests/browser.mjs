// Opens the page of a pause with Chromium, which trusts the authority of the test as a device where a person installed it, and
// ignores no error of a certificate. Arguments: the file of the root, the host and the port. It prints what each path showed.

import { execFileSync } from "node:child_process";
import { X509Certificate } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

// The pinned driver is that of the tests of the identity.
const require = createRequire(new URL("../../../tests/identity/package.json", import.meta.url));
const { chromium } = require("playwright");
const [root, host, port] = process.argv.slice(2);
const home = mkdtempSync(join(tmpdir(), "ornis-browser-"));
const quiet = { stdio: "ignore" };

/** Let the browser trust the root, and give what ends that. */
function trust() {
  if (process.platform === "win32") {
    execFileSync("certutil", ["-addstore", "-f", "Root", root], quiet);
    const thumbprint = new X509Certificate(readFileSync(root)).fingerprint.replaceAll(":", "");
    return () => execFileSync("certutil", ["-delstore", "Root", thumbprint], quiet);
  }
  const store = join(home, ".pki", "nssdb");
  mkdirSync(store, { recursive: true });
  execFileSync("certutil", ["-d", `sql:${store}`, "-N", "--empty-password"], quiet);
  execFileSync("certutil", ["-d", `sql:${store}`, "-A", "-t", "C,,", "-n", "ornis-test", "-i", root], quiet);
  return () => {};
}

/** What the path shows in a page of its own. */
async function look(context, path) {
  const page = await context.newPage();
  const asked = [];
  page.on("request", (request) => asked.push(new URL(request.url()).host));
  const answer = await page.goto(`https://${host}:${port}${path}`);
  const seen = {
    path,
    status: answer.status(),
    protocol: (await answer.securityDetails())?.protocol,
    title: await page.title(),
    headings: await page.locator("h1").allInnerTexts(),
    links: await page.locator("a").evaluateAll((links) => links.map((link) => link.href)),
    others: asked.filter((asked) => asked !== `${host}:${port}`),
    cookies: (await context.cookies()).length,
  };
  await page.close();
  return seen;
}

const forget = trust();
const environment = process.platform === "win32" ? process.env : { ...process.env, HOME: home };
const options = ["--no-proxy-server", `--host-resolver-rules=MAP ${host} 127.0.0.1`];
const browser = await chromium.launch({ args: options, env: environment });
try {
  const context = await browser.newContext({ locale: "es-BO" });
  const seen = [];
  for (const path of ["/", "/dashboards/7?tab=1", "/oauth/callback?code=x", "/favicon.ico"]) {
    seen.push(await look(context, path));
  }
  process.stdout.write(JSON.stringify(seen));
} finally {
  await browser.close();
  forget();
  rmSync(home, { recursive: true, force: true });
}
