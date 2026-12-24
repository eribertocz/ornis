// The hosts that the program may reach for a download, and their addresses in the network of its own
// in which the job runs it.

/** Each host of `ALLOWED_HOSTS` of the program, with its address in the network of the test. */
export const RELAYED = ["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"].map(
  (host, index) => ({ host, address: `10.98.0.${index + 11}` }),
);

/** The text of `/etc/hosts` in the network of the test. */
export function hostsFile() {
  const lines = [{ host: "localhost", address: "127.0.0.1" }, ...RELAYED];
  return lines.map(({ host, address }) => `${address} ${host}\n`).join("");
}

/** Join two connections until both end; the failure of one ends the other. */
export function relay(from, to) {
  from.pipe(to);
  to.pipe(from);
  from.on("error", () => to.destroy());
  to.on("error", () => from.destroy());
}
