// The pinned program of the provider: downloaded from the address that
// `spec/platform/practical-test.json` pins, without a credential, and never started before its
// SHA-256 is the pinned one (IDP-4.3).

import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const WINDOWS = process.platform === "win32";

const PINS = fileURLToPath(new URL("../../../spec/platform/practical-test.json", import.meta.url));

/** The pinned entry of the provider. */
export function pin() {
  return JSON.parse(readFileSync(PINS, "utf8")).candidates.find((entry) => entry.candidate === "pocket-id");
}

/** The pinned file for this computer. */
function pinnedFile() {
  const system = { linux: "linux", win32: "windows", darwin: "macos" }[process.platform];
  const platform = `${system}-${process.arch === "arm64" ? "arm64" : "x86-64"}`;
  const file = pin().files.find((entry) => entry.platform === platform);
  if (!file) {
    throw new Error(`no file of the provider is pinned for ${platform}`);
  }
  return file;
}

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/** The path of the program, downloaded once for each computer and checked at every use. */
export async function program() {
  const file = pinnedFile();
  const folder = join(process.env.ORNIS_IDENTITY_FILES || tmpdir(), "ornis-identity-program");
  const path = join(folder, `${file.sha256}${WINDOWS ? ".exe" : ""}`);
  if (existsSync(path) && digest(readFileSync(path)) === file.sha256) {
    return path;
  }
  const answer = await fetch(file.url, { credentials: "omit" });
  if (!answer.ok) {
    throw new Error(`the pinned address answered ${answer.status}`);
  }
  const bytes = Buffer.from(await answer.arrayBuffer());
  if (digest(bytes) !== file.sha256) {
    throw new Error(`the SHA-256 of the downloaded file is ${digest(bytes)}, not the pinned one`);
  }
  mkdirSync(folder, { recursive: true });
  const part = join(folder, `${process.pid}.part`);
  writeFileSync(part, bytes);
  chmodSync(part, 0o755);
  rmSync(path, { force: true });
  renameSync(part, path);
  return path;
}
