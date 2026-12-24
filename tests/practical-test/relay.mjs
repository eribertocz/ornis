// The only way out of the network of its own in which the job runs the practical test on Linux. The
// program downloads the file of a candidate from three hosts (PRT-2.5, PRT-3.1); TLS stays between
// it and them. Two of these processes make the way, joined by a socket in <folder> for each host:
// `in` listens at the address that `hosts` gives to each host, and `out` connects to it from the
// network of the computer, as any other step of the job does, so that a control of the outbound
// connections of the computer applies to it.
// Usage: node relay.mjs hosts | node relay.mjs (in | out) <folder>

import { createConnection, createServer } from "node:net";
import { join } from "node:path";
import { RELAYED, hostsFile, relay } from "./lib/relay.mjs";

const HTTPS = 443;

const [side, folder] = process.argv.slice(2);
if (side === "hosts") {
  process.stdout.write(hostsFile());
} else if (folder && (side === "in" || side === "out")) {
  for (const { host, address } of RELAYED) {
    const socket = { path: join(folder, host) };
    const [listen, next] = side === "in" ? [{ host: address, port: HTTPS }, socket] : [socket, { host, port: HTTPS }];
    createServer({ allowHalfOpen: true }, (from) => relay(from, createConnection({ ...next, allowHalfOpen: true }))).listen(listen);
  }
} else {
  process.stderr.write("usage: node relay.mjs hosts | node relay.mjs (in | out) <folder>\n");
  process.exit(2);
}
