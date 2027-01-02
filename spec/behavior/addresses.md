# Addresses, certificates and ports

## Purpose

Every person reaches Ornis at one address over HTTPS, chosen once on the first day. This file
states how `ornis` chooses that address, how it obtains and renews certificates without any
service operated by the maintainer, how each service gets its own name, and which ports they
use. `ornis` is never in the path of the data: each service answers on its own name and port.

## Depends on

[`installer.md`](installer.md) (INS), [`processes.md`](processes.md) (PRC),
[`identity-provider.md`](identity-provider.md) (IDP-6.4),
[`../reference/configuration.md`](../reference/configuration.md) (CFG).
Standards: ACME (RFC 8555), ACME Renewal Information (RFC 9773), RFC 2136, X.509 name
constraints (RFC 5280), mDNS (RFC 6762).

## NET-1 One address, chosen once

- **NET-1.1.** The address is fixed on the first day and does not change when the installation
  grows.
- **NET-1.2.** `ornis` chooses with the questions of INS-6.1 step 2:

| Answer | Address | Certificate |
|---|---|---|
| Only this computer | `<installation>.local`, resolved on this computer only | Local authority, trusted on this computer |
| Other devices, no domain | `<installation>.local` (NET-2.1) | Local authority, installed on each device |
| Other devices, own domain | A name under that domain | Public authority through ACME (NET-3) |
| Company certificate | The company's name | The company's certificates, under "Advanced options" |

- **NET-1.3.** Without a domain, the assistant recommends buying one (about 5 minutes, with a
  guide) and does not insist. If the practical test leaves M14 yellow or red (IDP-5.4), an own
  domain is required for other devices.
- **NET-1.6.** **From this computer to others.** An installation of "only this computer" is opened later to
  other devices from the console, with the same name: it runs the checks of INS-5.2, opens the
  firewall (NET-5.1), publishes the name (NET-2.1) and ends with INS-5.5. It is confirmed (ACS-3.5) and recorded (`exposure.changed`, `old` `this_computer` and `new` `other_devices`), and
  no passkey is lost. The services start again, because they listen on another address (NET-4.3), and the page says so before the order (`address.open-stops`). When a check fails, everything stays as it was.
- **NET-1.4.** Changing the address later is a change of provider for the bundled provider
  (IDP-6.4), offered only when IDP-6.3 holds: each person receives a re-registration link (IDP-8),
  valid for 24 hours [Default], shown to the administrator to hand over and mailed only to
  persons who are not administrators. Administrators' links are shown only to the acting
  administrator, under the safeguard of ACS-6.5.

## NET-2 Local certificate authority

- **NET-2.1.** The internal name is `<installation>.local`, where `<installation>` is chosen at the
  first start: lower case ASCII letters, digits and hyphens, 3 to 40 characters, the first and the
  last a letter or a digit. It is proposed from the organization's name: lower case, accents
  removed, every other character (letters with no decomposition such as `ß` or `ø` included) a
  hyphen, each run of hyphens one hyphen, hyphens trimmed at both ends, cut at 40 characters and
  trimmed again. A proposal shorter than 3 characters is not offered: the first start asks the
  person for a name, checked by the same rule. "Ñandú S.A." gives `nandu-s-a`. The names
  of NET-4.1 have two labels, so default mDNS clients resolve them. `ornis` registers them through
  the mDNS responder of the system where one that publishes them runs (Avahi, mDNSResponder), and
  only otherwise through its own (TEC-2). On Windows it always uses its own: the Windows DNS
  client accepts the registration of a name but answers only the computer's own name (#145). A responder of the system that
  refuses to publish is as one that is not there: `ornis` uses its own. When no name could be published for 1 minute [Default], a lasting notice says so.
- **NET-2.2.** If another device already answers a name, `ornis` MUST NOT rename it: it shows a
  severe notice with the device's address. Only that name leaves the network, and it is tried again at each look: the others stay. The
  address is found also where the firewall of this computer refuses what it did not ask for. An address that this computer had counts as another device 120 seconds after it lost it.
- **NET-2.3.** The authority has two levels. A root, with critical name constraints permitting
  only the names of NET-4.1 under this installation, one permitted `dNSName` subtree for each,
  and excluding every IPv4 and IPv6 range, signs one intermediate with the same constraints. A
  subtree also permits the names below it (RFC 5280); the issuing helper signs only the names of
  NET-4.1 and refuses every other. The root lasts 20 years and the intermediate 10 years [Default],
  both starting 5 minutes in the past; their subjects are `CN=<installation> root` and
  `CN=<installation> intermediate`, and a leaf's subject is its name. Keys are P-256 ECDSA. The root key is kept as
  NET-2.9 states. The intermediate key is a secret readable only by the issuing helper (PRC-5).
- **NET-2.4.** For every other device, the console shows a QR code that holds only the address
  where `ornis` serves the root certificate, and next to it the SHA-256 fingerprint of the root as
  upper-case hexadecimal pairs separated by colons (`AB:CD:…`, 95 characters), the form Windows,
  Android and Firefox show. The guide tells the person to compare the fingerprint shown on the
  device with the one on the console screen or in the invitation (ACS-6.2), never shows it on a page that the device opens before it trusts the root, because that page would
  vouch for itself, gives the real steps of each system, and says that a
  certificate warning of the browser means "stop". The product never asks anyone to accept one; the question
  of the system when a person installs the root is another thing, and the guide shows it. Where the
  dialog of a system shows only a digest other than SHA-256, the console also shows that one, for that system
  only [To verify on Windows and Android, before the release that brings it].
- **NET-2.5.** On the installation computer, once the first start knows the name (INS-6.1), the
  updater (PRC-5.2) trusts the root in the system store and, on Linux, also in the machine-wide
  policy files of the browsers, in folders that only root writes; on macOS, INS-3.7 applies. It never
  writes in the home of a person. For a browser that reads neither, the console shows the step of
  NET-2.4. Which browser reads which, per system and package, is proved in the first commit of its
  implementation [To verify].
- **NET-2.6.** If a device does not resolve the name, the console offers an assistant that adds
  the names, pointing only to the installation's own address, to the router or to that device. No button leads to it before it has its page (ADM-2.5), which comes with the arrival of a device (INS-5.5).
  It has the three pages of its sketch, `/address/names`, `/address/names/computer` and `/address/names/router`, reached from the failure of INS-5.5 and from the page of the address,
  and "Back" returns to where the person came from. It exists only with the local authority and other devices, and has the names of NET-4.1 that the installation uses and the address of NET-2.8.
  1. **First what changes nothing.** The network, the VPN and the private DNS of the device, with the address of NET-4.5 to open on it. While a page of the assistant is open, it waits for a device
     as INS-5.5 does: when one arrives, the page says so and leads to the certificate (NET-2.4). A device has arrived when it received `/root` or `/guide` from `ornis`; this computer itself never counts.
     The console knows only the instant of the last arrival, in memory, and never which device it was.
  2. **A computer.** One line for the terminal of Windows, macOS or Linux, which writes the names in its `hosts` file in one line that ends in `# Ornis`, in the place of the one that an earlier
     time left. Every other line stays byte for byte, whatever its encoding is, also when the file is empty or has no end in its last line. When the file cannot be read, nothing is written. The line holds nothing but the address and the names, downloads nothing and has no secret; the page says what it does. It is
     never shown on a page over HTTP (NET-4.5), because another device of the network could change it.
  3. **A phone or a tablet.** It cannot keep names, so they go in the router, with the address of this computer reserved there. A name that ends in `.local` belongs to mDNS (RFC 6762), and a phone may
     never ask the router for it: the page says so, and that the person can use a computer meanwhile. It never promises that it works.
  4. **When the address changes.** What was added by hand does not follow NET-2.8. `ornis` keeps in `names.json`, `{"version":1,"address":"192.168.1.20"}`, the address that the assistant showed last on its two pages of steps, also in every backup, so that the notice comes after a move to another computer too; when the names give another one for
     10 minutes [Default], `notice.names-address-changed` leads to the assistant. The notice goes when a person opens one of those two pages, which show the new address, or when the address is again the one kept.
- **NET-2.7.** Leaf certificates last 30 days [Default], start 5 minutes in the past, and are
  renewed at two thirds of their life without any action of a person. A failed renewal is
  retried every hour and gives a severe notice when less than 7 days remain.
- **NET-2.8.** **The names follow the computer.** The names give only the address of the interface
  that reaches the other devices, never that of a virtual adapter or of a VPN. When that address
  changes, or the computer wakes up, `ornis` publishes the names with the new one within 30
  seconds, without a person. When the computer has no such address, a lasting notice says so.
- **NET-2.9.** **The root key is out of reach.** The root key is encrypted to the recovery key only
  (BKP-2.2), and only that sealed copy stays on the computer and goes into every backup, copied
  without opening it. Until the recovery key is confirmed in the first start, the issuing helper
  holds the root key; the first start does not end without sealing it and deleting the open one.
  The open one is written over in its own place before it is deleted, and it is deleted also when that fails; whatever
  fails, each later request tries again, and none answers that the key is sealed while an open one is there.
  Making a new root or a new intermediate (SEC-5.1) asks for the recovery key; rotating the recovery
  key (BKP-2.5) asks for the old one and seals the root key again. When the old key is lost, the
  rotation makes a new recovery key with a new root and a new intermediate, and says first that
  every device must trust the new root. Without a local authority there is no root key, and the old
  key is not asked for.

- **NET-2.10.** **This computer resolves its own names.** In the office door, operation 4 of the updater (PRC-5.2) writes the internal names of NET-4.1
  in the `hosts` file of the system, each with `127.0.0.1`, between two lines that mark them as of Ornis, so that every program of the computer finds them
  with no network and no name server, and nothing changes there when the network does. The rest of the file stays byte for byte. When another line of the file
  gives one of those names another address, nothing is written: `ORN_NET_NAME_TAKEN`, with that address. A line that ends in `# Ornis` and gives one of those
  names is that of NET-2.6, run here or before the installation moved here: the updater removes it in the same write, and it is never a name taken. Uninstalling removes only the lines that the updater
  recorded, also when the marks are gone. Other devices never receive `127.0.0.1`: what is published follows NET-2.8.

## NET-3 Public authority

- **NET-3.1.** With an own domain, `ornis` obtains certificates directly from a free public
  authority through ACME: that of `address.acme_directory`, whose terms the administrator accepts in
  the assistant. No service of the maintainer takes part.
- **NET-3.2.** For an installation inside the internal network, the challenge is DNS-01. The guide
  recommends delegating `_acme-challenge.<name>` by CNAME to a zone used only for that, so the key
  `ornis` holds can change nothing else, and publishing CAA records with the authority, the account and `dns-01` as the only way. RFC 2136 is supported first;
  other providers through the guide. The guide says that every public certificate names its hosts
  in public logs.
- **NET-3.3.** Only when the installation is open to the internet (NET-5.2) may HTTP-01 or
  TLS-ALPN-01 be used.
- **NET-3.4.** Renewal follows the window of ACME Renewal Information when the authority offers
  it, otherwise two thirds of the life. A failed renewal gives a lasting notice when one third of
  the life remains, and a severe one when 7 days remain.
- **NET-3.6.** **Company certificate.** It is given as one PEM file with the leaf and its
  intermediates, and one PEM file with its PKCS #8 key, not encrypted. `ornis` refuses it with
  `ORN_NET_CERTIFICATE_INVALID`, naming the first cause in this order: unreadable, key of another
  certificate, a name of NET-4.1 missing, not valid today, chain incomplete. The key goes to the
  updater (PRC-5.7). `ornis` cannot renew it: the notices come at the times of NET-3.4, as `notice.certificate-company` and `notice.certificate-company-ending`, and both ask for a new file.
  The chain is complete when the leaf reaches, through the certificates of the file, a root that this computer trusts. A name with `*` serves for one label, and only
  the first. One certificate serves every service, and a new one is checked in the same way before it takes the place of the one in use.
- **NET-3.7.** **The record.** For each name of NET-4.1 under `<address>`, the challenge is one TXT record. When `_acme-challenge.<name>` is inside `address.dns_zone`, the record has that name. Otherwise
  the challenge is delegated, and the record is `_acme-challenge.<name>.<address.dns_zone>`: the guide and the assistant give the CNAME line of each name, ready to copy. A name longer than 253 bytes
  is refused before anything is asked.
  1. Every update has TSIG and goes by TCP to `address.dns_server`; an answer without a valid signature is a refusal. An update adds one value and never replaces those that it did not write.
  2. The record is ready when `address.dns_server` itself answers it. `ornis` asks every 5 seconds for at most 2 minutes [Default], and only then tells the authority. Otherwise it is `ORN_NET_DNS_NOT_UPDATED`, and the authority is told nothing.
  3. Each value is deleted when its order ends, well or badly. The helper writes it down before it adds it, so a power cut leaves none for longer than the next start.
     A server that does not answer is asked again for 7 days [Default] after the value was written down. Then the helper forgets the value and the key that only that value kept. The values of another
     server or zone stop no order and no new permission.
- **NET-3.8.** **The permission.** `ornis` gives the key of the DNS permission to the issuing helper once, with the server, the zone, the name and the algorithm of the key, and `<address>`, and keeps no copy of the key. The helper
  tries it with a record of its own, which it adds, reads and deletes, before it takes the place of the one before. From then on it takes from `ornis` only a name of NET-4.1 and a value of 43 characters of base64url: it builds
  the name of the record itself, and refuses everything else (PRC-5.3).
- **NET-3.9.** **The authority.** Every address of the ACME directory and of its answers that `ornis` asks is `https` and of the same host as `address.acme_directory`; another is refused as `ORN_NET_ACME_REFUSED`.
  That of the terms is often of another host of the authority: `ornis` never opens it and only shows it. It is `https`, has 1,024 bytes at most, no user before the host and no character that hides a part of it, or it is refused the same way.
  1. **Account.** The account has a key of its own and no mail address. The terms are shown with their address, and are accepted by an administrator, once for each address of the terms; the record keeps it. When the authority asks for new terms, a renewal
     waits for a person and says so with the notice of NET-3.4. The same happens when the authority no longer knows the account: a person accepts the terms again, and the account is made with the same key.
  2. **One certificate for each service,** with only its name. The request comes from the updater (PRC-5.7). What the authority returns is checked before it is used, as in NET-3.6 but against the public roots of this computer, and has to be of that request.
     Otherwise it is `ORN_NET_CERTIFICATE_INVALID` and the one in use stays.
  3. **An order is kept** in its file before the challenge is written, so after a cut the same order goes on, and no new one is asked while it is alive.
  4. **When it fails.** A failed order is tried again after 1 hour, and then after twice the time before, at most once a day. When the authority says until when to wait, nothing is asked before that instant. In the first start a person sees the error at once, and
     "Try again" asks for a new order, at most 3 times in an hour: the public authorities close the door for longer to whoever goes on.
- **NET-3.10.** **Renewal by window.** `ornis` asks the authority for the window of each certificate every 6 hours, or when it says, and takes one instant at random inside it. A window that is already past means now.
  No instant is later than when one sixth of the life of the certificate is left [Default]: a window beyond it is cut there, so that a failure still has time. When the authority offers none, or its answer
  is not valid, NET-3.4 gives the instant. The new certificate says which one it replaces. A computer that slept through the instant renews when it wakes up.
  After a certificate is given, `ornis` by itself orders no other for that name during a day, whatever the window says; an administrator can.
- **NET-3.5.** The guide warns to turn on the automatic renewal of the domain itself.

## NET-4 Names and ports

- **NET-4.1.** Each service has its own name:

| Service | Internal name | Under an own domain |
|---|---|---|
| Ceyx | `<installation>.local` | `<address>` |
| Bundled provider | `<installation>-id.local` | `id.<address>` |
| Accipiter | `<installation>-data.local` | `data.<address>` |
| Nucifraga | `<installation>-ai.local` | `ai.<address>` |
| Console of `ornis` | `<installation>-admin.local` | `admin.<address>` |

- **NET-4.2.** Ports [Default]:

| Service | Office and server doors | Trial door (`localhost`) |
|---|---|---|
| Ceyx | 443 | 47400 |
| Bundled provider | 8443 | 47401 |
| Accipiter | 9443 | 47402 |
| Nucifraga | 10443 | 47403 |
| Console | 7443 | 47404 |

  In the office door every name gives the one address of NET-2.8, always with these ports: `ornis`
  never adds an address to the computer. The port is part of the address of each service, its issuer
  and its redirect addresses included. In the server door, NET-5.4 also allows one address per name,
  all on 443, and INS-4.16 allows 11443 for Ceyx.
- **NET-4.3.** Each service listens itself, with its own certificate, through the bindings its
  release sheet declares (DLV-6.6). `ornis` does not forward any request of a service (PRI-2).
  In the office door they listen on `127.0.0.1` when only this computer uses the installation, and on `0.0.0.0` behind the rules of NET-5.1
  when other devices do.
- **NET-4.4.** During a pause (ADM-3), while Ceyx is stopped, `ornis` serves on Ceyx's name only a
  static maintenance page: no script, no cookie, no service worker, with a link to the console's
  name.
- **NET-4.7.** `ornis` cannot read the key of Ceyx (PRC-5.7), so the page of NET-4.4 is served by a small program of `ornis`,
  `ornis-pause-page`, under the account of Ceyx and with its certificate. The updater, or the engine helper in the server door, starts it when Ceyx has freed its
  port and ends it before Ceyx starts. It answers every path with that page and status 503, and reads nothing else.
  - Its service is `ornis-ceyx-pause-page`, as a command of Ceyx (PRC-1.1), started and stopped as every service of the installation (PRC-2.5). On Linux it has the account of Ceyx; on Windows, where a service has only the
    account of its own name, that account, to which the updater gives the certificate of Ceyx. In both, the unit or the host opens to it the certificate and the file below, and nothing else of Ceyx, and lets it write nothing. While a pause lasts, `ornis` starts it again at its own start.
  - The hour, its zone, the language and the name of the console are in `pause-page.json`, in the configuration folder of Ceyx, that `ornis` writes. The program accepts only the names that it knows, and checks the form of each value.
  - Because it reads nothing of the request, the page has both languages, first that of the installation.
  - A request has a limit of size and of time, and the connections at one time are a fixed number: one that waits or says too much is closed, and the page goes on for the others.
  In the server door it is an image that `ornis` builds as that of INS-4.14, `ornis/ornis-pause-page-<version>-<platform>.oci` in the package of the row. It runs
  with the user, the limits and the certificate folder of Ceyx, and with no other folder.
- **NET-4.5.** HTTP is never served, not even to redirect, except the ACME challenge of NET-3.3,
  the trial door on `localhost`, and, with the local authority, two files on port 80 of Ceyx's
  name: the root certificate at `/root`, and at `/guide` the page that says how to install it, without a
  script and without the fingerprint, because a device that does not trust it yet can reach no
  HTTPS address without a warning. The page is in the language of the browser, as those of ADM-1.9, and reads nothing else of the request. It has the steps of Android, open, and those of Windows, folded; it is there whenever `/root` is. Every other path answers `404`. The fingerprint of NET-2.4,
  read on the console or in the invitation (ACS-6.2), is what proves that file. The first start before its certificate exists
  (INS-6.7) and the rescue (ADM-5.3) are served on loopback only.
- **NET-4.6.** Every service and the console use `__Host-` cookies, a strict content security
  policy and `Cross-Origin-Opener-Policy: same-origin`. For modules this is a request (OPEN-9).

## NET-5 Exposure

- **NET-5.1.** By default each listener accepts only the internal ranges: RFC 1918, RFC 4193,
  link-local, loopback, and the ranges the administrator adds. An added range MUST lie inside
  RFC 1918, RFC 4193 or RFC 6598 (the addresses of many VPNs); any other is refused with
  `ORN_NET_RANGE_PUBLIC`, because a public address enters only through NET-5.2. `ornis` writes this rule in the
  host firewall in the office door, before a service listens, for the services, for port 80 of
  NET-4.5 and, while names are published for other devices (NET-2.1), for UDP 5353, whichever responder publishes them: with that port closed no device finds the
  names, and nobody sees that another one answers them (NET-2.2); on Windows,
  for the private and domain profiles only. Uninstalling removes it (ADM-8.1). A public IPv6 address on an interface gives a lasting notice.
- **NET-5.9.** **The firewall also refuses.** An allow rule alone leaves a port open where another rule of the computer already opens it. So in the office door, for each TCP
  port of NET-4.2 and for port 80 of NET-4.5, `ornis` writes two rules: allow the ranges of NET-5.1, and refuse every other address. UDP 5353 has only the first, because
  other programs share it. The refusal exists before the service listens, so port 80 is served and the names are published only after
  operation 4 of PRC-5.2 ended, and both stop before it is undone. No change of the rules leaves a moment without the refusal, also when it is cut at any point: the new
  one is there before the old one goes. What a person removed, a zone of `firewalld` for example, never stops a change nor the uninstallation.
  1. **Windows:** the refusal holds in every profile, and in the public one it refuses every address. A refusal of Windows wins over any allow rule, so it names the
     addresses outside the ranges, never all of them, in the private and domain profiles.
  2. **Linux:** both are in a table of nftables of its own, `inet ornis`, restored at each start of the computer before the services. Where `ufw` or `firewalld` is active, whose own
     refusal would come after it, `ornis` also adds there the rules that allow the ranges, and removes only those that it added.
- **NET-5.2.** Opening to the internet is a separate choice, confirmed (ACS-3.5) and recorded.
  Even then, the console, the rescue, the first start and the administration of the bundled
  provider accept only the internal ranges. With the bundled provider this choice is offered only
  when IDP-5.1 M20 is proved.
- **NET-5.3.** The user-account installation (INS-3.5) and the trial door are never exposed.
- **NET-5.4.** **Server door.** `ornis` publishes each port only on the addresses of the host that
  the administrator chose: one per name, all on 443, or one for all with the ports of NET-4.2; never on `0.0.0.0` or `[::]`, because the ports a container engine publishes
  may pass outside the host firewall. They MUST be internal unless NET-5.2 was confirmed, and
  even then the console stays on an internal one.
- **NET-5.5.** **Services that reach each other in the server door.** Each container reaches the services that its `peers` and its issuer name, and no other, by the same name, port and
  certificate as a person does, without the name server of the host: the engine helper writes the names in each container. Before the first start ends,
  `ornis` proves from inside each container the discovery document of the issuer and the `/readyz` of each peer, or stops with
  `ORN_INS_NAME_UNRESOLVED`. How each engine does it is proved in the first commit of its implementation. [To verify]
- **NET-5.6.** **Refusal by address in the server door.** The engine publishes its ports before the ordinary rules of the host firewall. With a rootful
  engine, the updater writes the rule of NET-5.1 where it is evaluated before those of the engine, and restores it after each start of the
  engine; with a rootless one, in the host firewall.
- **NET-5.7.** The first start proves that a service sees the real address of another device. When the engine hides it, `ornis`
  states the setting that corrects it, and NET-5.2 is not offered until it is corrected.
- **NET-5.8.** **Outside addresses of a module** (`chosen_addresses`, DLV-6.9). The list is empty until an administrator adds an entry, confirmed (ACS-3.5) and recorded: one module, one exact name or
  address, and one port. A pattern, a range, a loopback or link-local address and a name of the installation are refused. The console shows every
  entry, and `ornis` itself never connects to them (CFG-3.1).
  1. **Office door:** `ornis` does not close the rest, because the firewall of the system rules what enters (NET-5.1). The console says so.
  2. **Server door:** NET-5.5 closes the way out, and an entry opens nothing until the way to open only that name is proved. Meanwhile the console says that this door does not offer it. [To verify]

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_NET_NAME_TAKEN` | NET-2.2 | Another device answers a name of the installation |
| `ORN_NET_RENEWAL_FAILED` | NET-2.7, NET-3.4 | A certificate could not be renewed |
| `ORN_NET_RANGE_PUBLIC` | NET-5.1 | An added range is not a private one |
| `ORN_NET_ACME_UNREACHABLE` | NET-3.1 | The public authority did not answer |
| `ORN_NET_ACME_REFUSED` | NET-3.1 | The public authority refused the names or the account |
| `ORN_NET_ACME_LIMIT` | NET-3.1 | The public authority asks to wait; the text says until when |
| `ORN_NET_DNS_NOT_UPDATED` | NET-3.2 | The challenge record was refused or does not appear |
| `ORN_NET_CERTIFICATE_INVALID` | NET-3.1, NET-3.6 | The certificate given or received does not serve |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | A leaf for a name outside the installation, or for an IP address, under the intermediate | Rejected by every browser of the 0.2.0 table | NET-2.3 |
| 2 | Name already answered by another device | No rename; severe notice | NET-2.2 |
| 2j | One of five names answered by another device, with `ufw` and with `firewalld` active | That name withdrawn, the notice with the address of the device; the other four answered | NET-2.2 |
| 2k | Avahi with `disable-publishing=yes`; and no responder that can publish | The own responder publishes; the notice after 1 minute, gone once they are published | NET-2.1 |
| 2l | Avahi with `firewalld`, whose zone closes mDNS: a second computer asks for the names; it answers one of them; then the installation goes back to only this computer | Found; that name withdrawn, with the notice of NET-2.2; UDP 5353 closed as before | NET-5.1, NET-2.2 |
| 2b | Organization "Ñandú S.A." | Proposed `nandu-s-a` | NET-2.1 |
| 2c | Organization "Ab" or "ß" | No proposal; the person is asked for a name | NET-2.1 |
| 2d | A name typed with a hyphen at an end, or of 41 characters | Refused | NET-2.1 |
| 2e | A leaf for `x.<installation>.local` asked of the issuing helper | Refused | NET-2.3 |
| 2f | The router gives the computer another address, and it wakes up from sleep | Every name gives the new address within 30 seconds, and no other | NET-2.8 |
| 2g | A computer with a virtual adapter and a VPN | Every name gives only the address of the local network | NET-2.8 |
| 2h | This computer without a network, a Linux server without a program of mDNS, and a network whose address changes: every name asked on this computer | `127.0.0.1` | NET-2.10 |
| 2i | A `hosts` file with other lines, without a last line end, with one of the names already there, and with the marks deleted before uninstalling | The other lines byte for byte; `ORN_NET_NAME_TAKEN` and nothing written; only the recorded lines removed | NET-2.10 |
| 2p | The line of NET-2.6 run on this computer, before and after its own names were written; one with the same end and only names of others | It goes at the next start, and port 80 and the names are there; the other line stays byte for byte | NET-2.10 |
| 2m | The line of the assistant on Windows, macOS and Linux: run twice, the second time with another address; with other lines in the file, one of them not in UTF-8, and without a last line end; with an empty file; on the computer of Ornis itself, where the marks of NET-2.10 stay; with a file that cannot be read; without the rights of an administrator | One line of Ornis with the last address, and every other line as it was; nothing written and an error of the system in the last two | NET-2.6 |
| 2n | The assistant open while a device arrives; in an installation of only this computer, with an own domain and with a company certificate | The arrival and the way to the certificate; no way to the assistant and its pages absent in the other three | NET-2.6 |
| 2o | The address of this computer changes after a page of steps was opened; comes back; changes, and the page is opened again; changes and nobody ever opened it | The notice after 10 minutes; gone; gone; no notice | NET-2.6 |
| 3 | Every name resolved from default Ubuntu, Fedora, Windows 11, macOS, iOS and Android clients | Resolved | NET-2.1 |
| 4 | Leaf at two thirds of its life | Renewed | NET-2.7 |
| 5 | 45-day public certificate | Renewed in its ARI window | NET-3.4 |
| 6 | Own domain, internal network | DNS-01 only; nothing listens on the internet | NET-3.2 |
| 6b | A company certificate with each cause of NET-3.6, and with two at once | Refused; the first cause named | NET-3.6 |
| 6c | A company certificate `*.example.com` for `data.ornis.example.com`, and one whose root this computer does not trust | Refused: a name missing; chain incomplete | NET-3.6 |
| 6d | The zone of the domain itself, and a zone of its own with the CNAME lines | One TXT at the name that each case gives; no other record changes | NET-3.7 |
| 6e | The DNS server refuses, does not sign, answers late, or accepts and never shows the record | `ORN_NET_DNS_NOT_UPDATED` in at most 2 minutes; the authority was asked for no check | NET-3.7 |
| 6f | A power cut after each step of an order | The same order ends; no TXT value of `ornis` is left | NET-3.7, NET-3.9 |
| 6g | The issuing helper asked by `ornis` for a record of another name, another type, a value of another form or another zone; a key that the server refuses | Refused, nothing sent; the key of before stays | NET-3.8 |
| 6h | A directory with an address of another host or of `http`; a certificate of another key, of another name, of another root and already ended | Refused; the one in use stays | NET-3.9 |
| 6i | The authority without an answer, with a refusal, with a limit until an instant, and with new terms | Its code and its text; nothing asked before the instant; a person asked to accept | NET-3.9 |
| 6j | A window in the past, one without sense, none, and a computer asleep during its instant | Renewed now; at two thirds; at two thirds; when it wakes up | NET-3.10 |
| 6l | Terms at a page of another host, at `http`, at `data:` and at `https://known.example@other.example/` | Shown and never asked for; the other three refused | NET-3.9 |
| 6m | An authority that forgets the account; one whose window is always in the past, after a certificate was given | A person accepts again, same key; no order by itself for a day, and one of an administrator goes on | NET-3.9, NET-3.10 |
| 6n | The server of the permission before never answers again: a new permission, 30 orders, and 8 days | Every order goes on; then no value and no key of before is left | NET-3.7 |
| 6o | A window that begins in the last hour of the certificate, and one that begins before and ends there | Renewed when one sixth of its life is left; at an instant between its beginning and that one | NET-3.10 |
| 6k | Every file, log and record searched for the key of the DNS permission after it is given, and after an order | Only in the folder of the issuing helper | NET-3.8 |
| 7 | Pause | Ceyx's name serves the static page; no cookie set | NET-4.4 |
| 8 | Request from a public address, not exposed | Refused | NET-5.1 |
| 8b | Another rule of the computer opens a port of NET-4.2 to everybody; Windows, nftables alone, `ufw` and `firewalld`; and Windows with its network turned public | A public address refused; an internal one answered, except in the public network | NET-5.9 |
| 8c | The rules changed, and the change cut after each step, while another rule of the computer opens the port to everybody | A public address refused at every moment | NET-5.9 |
| 8d | The zone of `firewalld` that holds a rule of `ornis` deleted by a person; then a change, and an uninstallation | Both end; the refusal in force until the second | NET-5.9 |
| 8e | Operation 4 fails, and an address is undone | Port 80 closed and no name published | NET-5.9 |
| 9 | Exposed; console requested from a public address | Refused | NET-5.2 |
| 10 | Port 80 scanned, with the local authority and with a public one | `/root` answers the certificate, `/guide` its page and every other path `404`; closed outside NET-3.3 | NET-4.5 |
| 11 | A question for a name from another computer, Windows and Linux | Answered through the firewall | NET-5.1, NET-2.1 |
| 12 | Search the computer and an opened backup for the root key after the first start | Only the copy sealed to the recovery key | NET-2.9 |
| 12b | The write, the overwriting and the deletion of the open root key fail, each once | No answer says "sealed" while the open key is there; the next request deletes it | NET-2.9 |
| 13 | Added ranges `0.0.0.0/0`, `::/0` and `8.8.8.0/24` | `ORN_NET_RANGE_PUBLIC` | NET-5.1 |
| 14 | Server door with Docker and with rootless Podman, request from a public address, also forwarded by the router | Refused; no port listens on every address; the log shows the real address | NET-5.4, NET-5.6, NET-5.7 |
| 14b | Docker and Podman, rootful and rootless, one address per name and one for all, the name server of the host off: sign-in and a query | Both work | NET-5.5 |
| 14d | To the page of a pause: a request without an end, one of 1 MiB, one byte each second, and more connections than its number | Each closed at its limit; the page still answers; nothing written, and nothing of Ceyx readable but its certificate | NET-4.7 |
| 7b | Open to other devices with a public network, with a firewall rule that refuses, and with a cut after each step | Its code each time, and only this computer reaches it, as before | NET-1.6 |
| 14c | A pause in every door | The page, with a valid certificate and status 503 | NET-4.7 |
| 15 | The certificate file changed on its way | The fingerprint on the device differs from the console's; the guide says stop | NET-2.4, NET-4.5 |
| 16 | Uninstall | No firewall rule of `ornis` left | NET-5.1, ADM-8.1 |
| 17 | Rotate the recovery key without the old one; and with a public certificate | New root, stated first; and no root nor old key asked for | NET-2.9 |
| 18 | Entries `*.example.com`, `10.0.0.0/8`, `169.254.169.254:80`, `localhost:1` and the name of Accipiter | Refused | NET-5.8 |
| 19 | The server door with one good entry, while the way out is not proved | The module has no way out; the console says it | NET-5.8 |

## Open verification

- NET-5.8, to be tried before it is a rule, with Docker and Podman, rootful and rootless: the container of the module has no route out, and a program of `ornis` in its own container
  is the only exit. It accepts `CONNECT` to the names and ports of the list and no other, resolves the name once, refuses an answer that is loopback, link-local or a service of the installation, opens no TLS, and
  goes through `network.proxy` when set. It passes only if, from inside the module, these fail: the address of an allowed name on another port, an address
  without its name, IPv6, a DNS question with data in the name, the host and its other containers; and an entry removed closes the connections that are open.
- Passkeys over `.local` and the local authority, and trust installation, per system and
  browser (IDP-5.1 M14; plan B in RDM-3.3).
