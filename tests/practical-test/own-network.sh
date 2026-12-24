#!/usr/bin/env bash
# Run a command of the practical test on Linux in a network of its own, where no program of the
# computer holds a port. Some runners hold 127.0.0.2:443 with the control of their outbound
# connections: this neither stops it nor goes around it.
#
#   ornis-ci      the test, the program and the service of the candidate: the adapter `lan`, with the
#                 default route, and the additional adapter, which leads nowhere (NET-2.1)
#   ornis-ci-way  the other end of `lan`: it only answers for the hosts of the download
#
# Neither is joined to the network of the computer: the only way out is `relay.mjs`.
#
# Usage: own-network.sh <additional address> <command> [argument...], as root
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: own-network.sh <additional address> <command> [argument...]" >&2
  exit 2
fi
additional="$1"
shift

test_network="ornis-ci"
way_network="ornis-ci-way"
relay="$(dirname "$(realpath "$0")")/relay.mjs"
names="/etc/netns/${test_network}"
# It applies to every unit whose name starts with `ornis-practical-test-`: the service of the
# candidate and the unit that runs one of its commands, which the service manager starts.
unit_settings="/run/systemd/system/ornis-practical-test-.service.d"
sockets="$(mktemp -d)"
relays=()

clean_up() {
  if [ "${#relays[@]}" -gt 0 ]; then
    kill "${relays[@]}" 2>/dev/null || true
  fi
  rm -rf "${sockets}" "${names}" "${unit_settings}"
  systemctl daemon-reload || true
  ip netns delete "${test_network}" 2>/dev/null || true
  ip netns delete "${way_network}" 2>/dev/null || true
}
trap clean_up EXIT

mkdir -p "${names}" "${unit_settings}"
node "${relay}" hosts >"${names}/hosts"
printf '[Service]\nNetworkNamespacePath=/run/netns/%s\n' "${test_network}" >"${unit_settings}/own-network.conf"
systemctl daemon-reload

ip netns add "${test_network}"
ip netns add "${way_network}"
ip -n "${test_network}" link add lan type veth peer name lan netns "${way_network}"
ip -n "${way_network}" address add 10.98.0.1/24 dev lan
while read -r address host; do
  if [ "${host}" != "localhost" ]; then
    ip -n "${way_network}" address add "${address}/24" dev lan
  fi
done <"${names}/hosts"
ip -n "${way_network}" link set lan up
ip -n "${test_network}" link set lo up
ip -n "${test_network}" address add 10.98.0.2/24 dev lan
ip -n "${test_network}" link set lan multicast on up
ip -n "${test_network}" route add default via 10.98.0.1
ip -n "${test_network}" link add additional type dummy
ip -n "${test_network}" address add "${additional}/24" dev additional
ip -n "${test_network}" link set additional multicast on up

# The system takes a moment to say that a new adapter is up and that its addresses are its own. Until
# then the responder of the names does not use it, as it would not on a computer that is being connected.
is_ready() {
  ip -n "${test_network}" -oneline link show dev lan | grep -q ' state UP ' \
    && [ -z "$(ip -n "${test_network}" -oneline address show tentative)" ]
}
for attempt in $(seq 1 100); do
  if is_ready; then
    break
  fi
  if [ "${attempt}" -eq 100 ]; then
    echo "the network of the test is not ready after 10 seconds:" >&2
    ip -n "${test_network}" address show >&2
    exit 1
  fi
  sleep 0.1
done

node "${relay}" out "${sockets}" &
relays+=("$!")
ip netns exec "${way_network}" node "${relay}" in "${sockets}" &
relays+=("$!")

ip netns exec "${test_network}" "$@"
