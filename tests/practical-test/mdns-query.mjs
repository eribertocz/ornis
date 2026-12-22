// Ask the network for the addresses of a host with a plain multicast DNS query, from its own
// process and socket (NET-2.1), on the interface that has `<address>`. It prints a JSON array of
// every address the answers give, empty when nobody answers within `<seconds>`.
// Usage: node mdns-query.mjs <host> <address> <seconds>

import { queryAddresses } from "./lib/mdns.mjs";

const [host, address, seconds] = process.argv.slice(2);
if (!seconds) {
  process.stderr.write("usage: node mdns-query.mjs <host> <address> <seconds>\n");
  process.exit(2);
}

process.stdout.write(`${JSON.stringify(await queryAddresses(host, address, Number(seconds)))}\n`);
