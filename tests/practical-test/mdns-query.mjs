// Ask the network for the address of a host with a plain multicast DNS query, from its own
// process and socket (NET-2.1). It ends with 0 when an answer gives `<address>`, 1 otherwise.
// Usage: node mdns-query.mjs <host> <address>

import { queryAddresses } from "./lib/mdns.mjs";

const [host, address] = process.argv.slice(2);
if (!address) {
  process.stderr.write("usage: node mdns-query.mjs <host> <address>\n");
  process.exit(2);
}

const addresses = await queryAddresses(host, address);
if (addresses.includes(address)) {
  process.stdout.write(`${host} answers ${address} over multicast DNS\n`);
} else {
  const answer = addresses.length > 0 ? `answers ${addresses.join(", ")}` : "has no answer";
  process.stdout.write(`${host} ${answer} over multicast DNS, not ${address}\n`);
  process.exitCode = 1;
}
