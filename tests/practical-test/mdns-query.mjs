// Ask the network for the addresses of a host with a plain multicast DNS query, from its own
// process and socket (NET-2.1), on the interface that has `<address>`. It prints a JSON array of
// every address the answers give, empty when nobody answers within `<seconds>`.
// With `bound`, the socket is only bound to the address, as the question of `start` (PRT-4.4).
// Usage: node mdns-query.mjs <host> <address> <seconds> [bound]

import { queryAddresses } from "./lib/mdns.mjs";

const [host, address, seconds, bound] = process.argv.slice(2);
if (!seconds) {
  process.stderr.write("usage: node mdns-query.mjs <host> <address> <seconds> [bound]\n");
  process.exit(2);
}

process.stdout.write(`${JSON.stringify(await queryAddresses(host, address, Number(seconds), bound === "bound"))}\n`);
