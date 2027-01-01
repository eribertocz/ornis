# Configuration and outbound connections

## Purpose

This file lists the configuration of `ornis`, the keys of the answers file, and every outbound
connection `ornis` may open. A connection outside CFG-3 is a defect (ENG-1.14).

## Depends on

[`../behavior/installer.md`](../behavior/installer.md) (INS-3.2),
[`../behavior/experience.md`](../behavior/experience.md) (EXP-6).

## CFG-1 Files

- **CFG-1.1.** `ornis` reads one TOML 1.1 file, `ornis.toml`, in its configuration folder. An
  unknown key or an invalid value stops the start with `ORN_CFG_INVALID`, naming every such key in
  byte order. A missing file does too; an empty one is valid and means every default.
- **CFG-1.2.** Secrets are never values in that file: it holds references to the secret places
  (SEC-2.1). A reference is `secret:<name>`, with lower-case letters, digits and hyphens; anything else in a
  key that takes one is `ORN_CFG_INVALID`, without its value.
- **CFG-1.3.** **Forms of the values.** `installation.name` as NET-2.1; `installation.organization`, the name as the person wrote it at the first start, only to be shown, 1 to 100 characters without control characters; `roles.<role>`, only the roles of
  ACS-1.1; `identity.issuer` and `network.proxy`, an `https` address without user, password, query or
  fragment; `mail.server`, `host` or `host:port`, 465 when absent; `address.dns_provider`, lower-case
  letters, digits and hyphens; `backup.folder`, an absolute path.
- **CFG-1.4.** **The keys of the server door.** The keys `server.*` are valid only in the server door, which needs `server.address`, one address for all, or
  `server.addresses.<service>`, one for each service of NET-4.1 in the row, never both. There `address.kind` has no default and is not `internal` (INS-4.5).
- **CFG-1.5.** **What to write.** For each key that is not valid, the error names the file, the line where the key is, the key and what to write
  there, never the value (CFG-1.2). For an unknown key, `{keys}` holds the keys of CFG-2 that begin with its longest part, up to a dot, with which a
  known key begins; when there is none, the first part of every key. They are in byte order, each once, separated by a comma and a space. For
  a value, `{forms}` holds the forms of its key in this table. No code knows a key or a value that a version removed (RDM-4.14).

| Keys | `{forms}` |
|---|---|
| Those with a list of values in CFG-2 | Each value between double quotes, in the order of CFG-2, separated by a comma and a space |
| Those that are `true` or `false` | `true, false` |
| `installation.name` | `"ornis-company"` |
| `installation.organization` | `"Example Company"` |
| `address.domain`, `address.dns_zone` | `"company.example"` |
| `address.dns_key_name` | `"ornis-key.company.example"` |
| `address.dns_provider` | `"rfc2136"` |
| `address.acme_directory`, `identity.issuer`, `network.proxy` | `"https://name.company.example"` |
| `address.dns_server` | `"192.0.2.10", "192.0.2.10:53"` |
| `roles.<role>.group`, `identity.console_client`, `mail.user` | `"name"` |
| `backup.folder`, `seals.folder` | `"/srv/copies", 'D:\copies'` |
| `backup.daily_kept` | `1, 2, 3 …` |
| `backup.weekly_kept` | `0, 1, 2 …` |
| `schedule.quiet_hour` | `"02:30"` |
| `seals.timestamp_services` | `["http://one.example", "http://two.example"]` |
| `access.token_lifetime_seconds` | `60 … 300` |
| `network.internal_ranges` | `["10.0.0.0/8", "fd00::/8"]` |
| `mail.server` | `"mail.company.example", "mail.company.example:465"` |
| `mail.sender` | `"ornis@company.example"` |
| `server.address`, `server.addresses.<service>` | `"192.0.2.10"` |

## CFG-2 Keys

| Key | Type | Default | Rule |
|---|---|---|---|
| `language` | `es` \| `en` | detected | EXP-4.3 |
| `installation.name` | text | `ornis-<organization>` | NET-2.1 |
| `installation.devices` | `this_computer` \| `other_devices` | `this_computer` | NET-1.2 |
| `address.kind` | `internal` \| `domain` \| `company_certificate` | `internal` | NET-1.2 |
| `address.domain` | DNS name | — | NET-3 |
| `address.dns_provider` | `rfc2136` \| guide key | — | NET-3.2 |
| `identity.path` | `bundled` \| `company` \| `bridge` | `bundled` | IDP-1 |
| `identity.issuer` | HTTPS address | — | IDP-2 |
| `roles.<role>.group` | text | — | ACS-2.3 |
| `backup.folder` | path | — | BKP-1.5 |
| `backup.daily_kept` | integer ≥ 1 | 7 | BKP-1.1 |
| `backup.weekly_kept` | integer ≥ 0 | 4 | BKP-1.1 |
| `schedule.quiet_hour` | `HH:MM` | `02:30` | PRC-4.1 |
| `seals.outside_copy` | `folder` \| `timestamp` \| `not_wanted` | — | BKP-4 |
| `upgrades.security_at_night` | boolean | `true` | UPG-3 |
| `exposure.internet` | boolean | `false` | NET-5 |
| `access.token_lifetime_seconds` | 60–300 | 300 | ACS-4.1 |
| `network.internal_ranges` | list of CIDR | RFC 1918, RFC 4193, link-local, loopback | NET-5.1 |
| `network.proxy` | HTTPS address | — | CFG-3.2 |
| `connections.version_check` | boolean | `true` | CFG-3 #1 |
| `mail.server` | address | — | ACS-6.2 |

These keys are added by the issue that uses them, and are unknown (CFG-1.1) until then:

| Key | Type | Default | Rule |
|---|---|---|---|
| `installation.organization` | text | `installation.name` | INS-6.1 |
| `address.acme_directory` | HTTPS address | `https://acme-v02.api.letsencrypt.org/directory` | NET-3.1 |
| `address.dns_server` | `host` or `host:port` | port 53 | NET-3.2 |
| `address.dns_zone` | DNS name | — | NET-3.2 |
| `address.dns_key_name` | DNS name | — | NET-3.2 |
| `address.dns_key_algorithm` | `hmac-sha256` \| `hmac-sha512` | `hmac-sha256` | NET-3.2 |
| `seals.folder` | path | — | BKP-4.2 |
| `seals.timestamp_services` | list of two addresses, `https` or `http`, without user, password, query or fragment, on two hosts | `["http://timestamp.digicert.com", "http://timestamp.sectigo.com"]` | BKP-4.2 |
| `mail.security` | `tls` \| `starttls` | `tls` | ACS-6.2 |
| `mail.sender` | mail address | — | ACS-6.2 |
| `mail.user` | text | — | ACS-6.2 |
| `identity.console_client` | text | — | IDP-7.2 |
| `server.engine` | `podman` \| `docker` | the one found, Podman first | INS-4.2 |
| `server.rootless` | boolean | `true` with Podman, `false` with Docker | INS-4.2 |
| `server.address` | IP address | — | NET-5.4 |
| `server.addresses.<service>` | IP address | — | NET-5.4 |

With `starttls`, a server that does not offer it receives nothing. The certificate of the server is always
verified, and no key turns that off. The password of `mail.user` is a secret of `ornis` (SEC-2), written by the updater
(PRC-5.7) and never named in this file. Without `mail.user`, `ornis` signs in to no mail server.

The key of the DNS permission is held by the issuing helper (PRC-5.3), never named in this file.

The answers file of INS-3.4 has the same keys.

## CFG-3 Outbound connections

- **CFG-3.1.** This is the only list of outbound connections of `ornis` (ENG-1.14). Each row is
  `always` (needed to work), `chosen` (only after the administrator chose it), or `action` (only
  while an administrator's action runs).

| # | To | Kind | Sends |
|---|---|---|---|
| 1 | The list of releases of `ornis` on GitHub, and the table of the latest one with its signature (UPG-2.4) and, when it is needed, its chain (UPG-2.5), from the hosts of row 2 | `chosen` (on by default, off with `connections.version_check`) | Only the request, with a fixed user agent (UPG-2.1) |
| 2 | The packages of a row (INS-1.10) and, for `ornis-delivery`, the release files of a module on GitHub (`api.github.com`, `github.com` and its download redirects `objects.githubusercontent.com` and `release-assets.githubusercontent.com`, DLV-14.2) | `action` (an installation, an upgrade, a restore, or `ornis-delivery check --release`) or `chosen` (UPG-3) | Only the requests. An installation uses the fixed user agent of row 1; `ornis-delivery`, its own (DLV-14.15) |
| 3 | The ACME authority | `chosen` (own domain) | What ACME requires (NET-3) |
| 4 | The customer's DNS provider | `chosen` (own domain) | The challenge records (NET-3.2) |
| 5 | The identity provider | `always` | Discovery, keys, administration (IDP) |
| 6 | Two RFC 3161 time-stamping services, those of `seals.timestamp_services`, or the chosen folder. The only row that may use `http`: the answer is signed (BKP-4.7) | `chosen` | Seal hashes only (BKP-4) |
| 7 | The customer's mail server | `chosen` | Invitations and notices (NTC-1.2) |

- **CFG-3.4.** The program refuses any host outside the rows. Those of rows 3, 4 and 6 are given at
  start from the configuration; without them, the row is closed.
- **CFG-3.8.** **What the system does by itself.** Windows brings into its store, from its maker, a public root that a chain needs: that is a connection of the system, not of
  `ornis`, and follows the settings of the system. `ornis` never lets the system follow an address that a certificate names (Authority Information Access): who sent it chose that address.
- **CFG-3.2.** Every connection goes through `network.proxy` when set.
- **CFG-3.6.** CFG-3.2 holds for every port, and has two exceptions, both direct:
  1. a connection to a loopback address of this computer. A proxy would reach its own, and would see what the bundled provider receives (IDP-4.4);
  2. the one of the issuing helper to `address.dns_server` (NET-3.8), so that the holder of the key speaks to one host only and never knows a proxy. When it is not reached, it is `ORN_NET_DNS_NOT_UPDATED`.
- **CFG-3.7.** **What loopback is.** A host is loopback only by how it is written: an address of `127.0.0.0/8`, `::1`, or the name
  `localhost` or one that ends in `.localhost`, which `ornis` takes as `127.0.0.1` and `::1` without asking any DNS server (RFC 6761). With a proxy,
  any other name goes to the proxy, whatever it resolves to, and is resolved here only when a condition asks for it (CFG-3.5).
- **CFG-3.5.** **One resolution.** Who asks for a connection may give a condition for the address (IDP-2.1). Without a proxy, the door resolves the name once,
  checks the condition and connects to that same address, with the name for TLS. With a proxy, it checks the name as this computer resolves it. No other crate resolves a name.
- **CFG-3.3.** No connection sends usage data, telemetry or any business value.

## Codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_CFG_INVALID` | CFG-1.1 | Unknown key or invalid value |
