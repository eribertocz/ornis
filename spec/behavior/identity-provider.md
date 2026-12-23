# Identity: the three paths, the bundled provider and changing provider

## Purpose

Every installation signs in through OpenID Connect (PRI-4, PRI-7). This file states the three
paths to an identity provider, how `ornis` recognizes a company provider, the clients every
installation needs, the one-time links, what the bundled provider must prove before it ships,
who owns which screen, and how an installation changes provider without losing any person's
history.

## Depends on

[`access.md`](access.md) (ACS), [`installer.md`](installer.md) (INS),
[`backup.md`](backup.md) (BKP), [`../02-principles.md`](../02-principles.md) (PRI-3, PRI-4,
PRI-7), [`../delivery/runtime.md`](../delivery/runtime.md) (DLV-12).

## IDP-1 Three paths

- **IDP-1.1.** An installation uses exactly one identity provider at a time, by one of three
  paths:

| Path | Who operates it | When |
|---|---|---|
| `company` | The customer, already | The customer has a provider that speaks OpenID Connect |
| `bridge` | The customer, with the guide of `ornis` | The customer has only an old directory and keeps it |
| `bundled` | `ornis`, inside the installation | The customer has none, or prefers it (default) |

- **IDP-1.2.** The question of the first start, its options and its default are those of INS-6.4.
- **IDP-1.3.** `ornis` declares the provider to every service in the one format of DLV-12.2. No
  module knows which path was chosen.

## IDP-2 Recognizing a company provider

- **IDP-2.1.** The administrator writes the address of the provider. It MUST be `https`, and its
  host MUST NOT resolve to a loopback or link-local address. `ornis` reads only
  `/.well-known/openid-configuration` and the keys it names, with a timeout of 10 seconds and at most
  1 MiB each; it follows no redirect and sends no credential to test it. It connects to the same address that it
  checked. Unspecified, multicast and IPv4-mapped forms of a refused address are refused too. With
  `network.proxy`, the check is made on the name as this computer resolves it. A redirect, a larger
  body, a timeout or an invalid document is `ORN_IDP_NOT_OIDC`.
- **IDP-2.2.** **Modern:** the document is valid OpenID Connect Discovery, and its `issuer` is
  byte-equal to the address entered, one final `/` apart. The value kept and given to every module is
  the `issuer` of the document, exactly. `ornis` connects it. Every token is
  then checked by each module against that `issuer` and its own client as audience.
- **IDP-2.3.** **Not modern:** no valid document. `ornis` states in plain words that the provider
  does not offer OpenID Connect at that address, never blocks the installation, and offers three
  choices, in this order: the bundled provider (recommended), a modern provider of the customer,
  or the bridge (guide `bridge`). `ornis` does not probe other protocols.
- **IDP-2.4.** The connection guide recommends passkeys in the company provider and explains how.
  `ornis` cannot enforce them and says so.

## IDP-3 Screens

- **IDP-3.1.** The sign-in, registration and passkey screens are those of the provider in use.
  `ornis` builds none of them (PRI-3).
- **IDP-3.2.** For the bundled provider, `ornis` configures those screens, applies the Ornis
  brand, offers Spanish and English, and keeps them current with each release.
- **IDP-3.3.** The screen "People and roles" is a screen of `ornis` (ACS-6.1), shown only to
  administrators (ADM-2).

## IDP-4 The bundled provider

- **IDP-4.1.** The bundled provider is Pocket ID, with Rauthy as the reserve, both on condition
  of the practical test of IDP-5 [Maintainer, decision 16]. It is one more issuer under the same
  rules as any company provider (PRI-3).
- **IDP-4.2.** It MUST NOT be active when the path is `company` or `bridge`. Its files come with the row
  in phase 1 (INS-3.2) and nothing else: no secret, no state, no start, no name and no firewall rule,
  until the path `bundled` is chosen and the updater turns it on (PRC-5.2). Otherwise it stays off,
  and the console says so.
- **IDP-4.3.** It is packaged by `ornis` from the provider's own signed release, verified as
  DLV-4 verifies a module, and never rebuilt. It runs as its own service with its own
  unprivileged account (PRC-1). Its state is part of every backup (BKP-1.3).
- **IDP-4.4.** `ornis` talks to it only through one adapter with one implementation, which uses
  its published administration interface with the narrowest permission it offers. Clients, claims
  that reach a token, brand and settings are written only in a **preparation**, at the first start, a rotation and a
  restore: the provider answers only on loopback, with an administration key made for that run and
  deleted when it ends. Every other call uses a key limited to people, groups, login codes and the audit log. PRI-4 holds
  for every module: no module depends on the bundled provider.
- **IDP-4.5.** It offers no password sign-in: passkeys only.
- **IDP-4.6.** Its fixes follow UPG-4.

## IDP-5 Practical test of the bundled provider

- **IDP-5.1.** Before any version of `ornis` ships the bundled provider, the candidate MUST pass
  every mandatory item, on the platforms of INS-1.7, without containers:

| # | Mandatory item |
|---|---|
| M1 | Register and sign in with a passkey |
| M2 | OpenID Connect Discovery and published signing keys |
| M3 | A one-time link creates the first administrator |
| M4 | Groups in the token, and access tokens whose `scope` follows the groups (ACS-1.4) |
| M5 | Restoring a backup keeps each identity (same subject) |
| M6 | Passkeys can be registered again after a change of address |
| M7 | Starts and stops as an unprivileged service under DLV-7 |
| M8 | Deactivating or lowering a person ends its sessions and revokes its refresh tokens |
| M9 | Memory use measured and stated |
| M10 | Refresh tokens with offline access, for the alerts of Ceyx |
| M11 | Inviting a person with a one-time link and no mail server |
| M12 | An administration interface with a narrow permission lets `ornis` invite, change groups, deactivate and read changes |
| M13 | Introspection (RFC 7662), or its absence stated |
| M14 | Passkeys over the internal name and the local authority (NET-2), per browser and system, in a result table |
| M15 | Re-authentication with `max_age=0`, and `auth_time` in the token |
| M16 | Rate limiting on sign-in and on one-time links |
| M17 | Public clients with PKCE; no implicit flow |
| M18 | A published security advisory process, and signed release files |
| M19 | Access-token lifetime configurable down to 300 seconds |
| M20 | Its administration can be refused by source address or served apart from its sign-in. It is mandatory only to open the installation to the internet (NET-5.2) |

- **IDP-5.2.** Improvable items: the Ornis brand on its screens; Spanish and English; a person
  who is not technical, without help and in 5 minutes or less, adds a person, gives a role and
  removes it in "People and roles"; its screens work on phone, tablet and desktop.
- **IDP-5.3.** Both candidates are tested at the same time with the same list. A candidate that
  fails only improvable items is used once `ornis` has contributed the fix to that open-source
  project and the fix is released. If both fail a mandatory item, a third candidate is tested
  with the same list. No provider that fails the list ships, and `ornis` never builds its own
  sign-in screens; the version that brings the provider waits.
- **IDP-5.4.** The result is part of the report of RDM-3.4, each item green, yellow or red. M14
  yellow or red makes the own domain the required path for several devices (RDM-3.3).

## IDP-6 Changing provider

- **IDP-6.1.** Two providers never work at the same time. The change has these steps:
  1. **Pairs.** `ornis` proposes, by mail address, a pair old person ↔ new account for every
     person. The administrator confirms or corrects each. Nothing changes yet.
  2. **Switch.** At the scheduled hour, the old provider stops at once and only the new one works.
  3. **Join.** At its first sign-in with the new provider, a person is joined to its pair only if
     the token has `email_verified` true and the mail is the paired one. The join binds the new
     (issuer, subject) and stays **pending** until an administrator confirms it; until then the
     person has no role. A pair of an administrator needs the confirmation of ACS-3.5.
  4. **Unpaired.** A person without a pair appears in a list; the administrator joins it by hand
     with a recorded reason.
- **IDP-6.2.** A wrong join can be undone. Every pair, join and undo is recorded; the past is never
  rewritten.
- **IDP-6.3.** The identity of a person in each module is (issuer, subject). `ornis` hands the
  confirmed list old → new to each module through the mechanism that module publishes (OPEN-3).
  Without that mechanism in every installed module, the change of provider MUST NOT be offered.
- **IDP-6.4.** The issuer of the bundled provider is the address of its name with its port (NET-4.1, NET-4.2). A change of address
  (NET-1.4) is therefore a change of provider and follows this section.
- **IDP-6.5.** The change is an assistant under EXP-3.3.

## IDP-7 Clients

- **IDP-7.1.** Every installation has these OpenID Connect clients:

| Client | Redirect address | Flow |
|---|---|---|
| Ceyx | as Ceyx publishes | Authorization code with PKCE; refresh with offline access (M10) |
| Nucifraga | as Nucifraga publishes | Authorization code with PKCE |
| Console of `ornis` | `https://<console name>:<port>/signed-in` (NET-4.1, NET-4.2) | Authorization code with PKCE; `max_age=0` for ACS-3.5 |

- **IDP-7.2.** With the bundled provider, `ornis` registers them itself. With a company provider,
  the assistant shows a checklist with every value to create and verifies each client by a test
  sign-in before going on.
- **IDP-7.4.** With the bundled provider, only the groups of `ornis` may use its clients. The address of a
  resource is written without a final `/` everywhere, because the provider removes it.
- **IDP-7.3.** Machine callers (for example Ceyx to Accipiter) use what each module publishes;
  `ornis` only configures it.

## IDP-8 One-time links

- **IDP-8.1.** Every one-time link of `ornis` (first administrator, invitation, rescue,
  re-registration) carries at least 128 random bits, in the fragment of the address, never in the
  query. Its page sends `Referrer-Policy: no-referrer` and `Cache-Control: no-store`.
- **IDP-8.2.** A link is redeemed once, atomically. It expires when either its instant of expiry by
  the system clock or its length by a monotonic clock is reached, whichever comes first, so a
  restart or a sleep never lengthens it. When the system clock goes back more than 5 minutes
  (PRC-4.4), every open link is void. A used link
  answers `ORN_IDP_LINK_USED`; an expired one `ORN_IDP_LINK_EXPIRED`.
- **IDP-8.3.** Redemption attempts are limited to 10 per minute per source [Default]. Every
  redemption is recorded (ADM-6), never with the link.
- **IDP-8.5.** **The page of a link** is `/link` on the console's name, open without a session and with no other
  content; it sends the fragment in the body of a request. Where a passkey is to be registered in the
  bundled provider, `ornis` then asks it for a login code of at most 5 minutes and sends the browser to the
  provider's own page. That second address is the one exception to IDP-8.1, and `ornis` never logs
  it. A person who does not finish receives a new link from an administrator.
- **IDP-8.4.** A link never appears in a log, a notice or the record.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_IDP_NOT_OIDC` | IDP-2.1, IDP-2.3 | No valid discovery document at the address |
| `ORN_IDP_ISSUER_MISMATCH` | IDP-2.2 | The document's issuer differs from the address |
| `ORN_IDP_ADDRESS_REFUSED` | IDP-2.1 | Not `https`, or a refused address, also from a later DNS answer |
| `ORN_IDP_CLIENT_FAILED` | IDP-7.2 | A test sign-in of a client failed |
| `ORN_IDP_LINK_USED` | IDP-8.2 | The link was already used |
| `ORN_IDP_LINK_EXPIRED` | IDP-8.2 | The link expired |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Address with valid discovery | Connected | IDP-2.2 |
| 2 | Discovery whose `issuer` has another host | `ORN_IDP_ISSUER_MISMATCH` | IDP-2.2 |
| 3 | `http://` or `https://127.0.0.1` | `ORN_IDP_ADDRESS_REFUSED` | IDP-2.1 |
| 4 | Address with no discovery | Three choices; installation not blocked | IDP-2.3 |
| 4b | An issuer that ends in `/`; a redirect; a body of 100 MB; a second DNS answer that is loopback | Connected with the exact issuer; `ORN_IDP_NOT_OIDC` twice; `ORN_IDP_ADDRESS_REFUSED` | IDP-2.1, IDP-2.2 |
| 5 | Path `company` | Bundled provider off: no process, secret, state, name or rule | IDP-4.2 |
| 6 | New provider token with `email_verified` false | Not joined | IDP-6.1 |
| 7 | Join of a Reader | Pending until confirmed; no role meanwhile | IDP-6.1 |
| 8 | Old provider after the switch | Every sign-in refused | IDP-6.1 |
| 9 | A module without the alias mechanism | Change not offered | IDP-6.3 |
| 10 | Link opened twice; second at the same instant | One redemption | IDP-8.2 |
| 10b | A link opened, and the registration left for 6 minutes | The code of the provider is refused; a new link works | IDP-8.5 |
| 11 | Link in the query string | Refused | IDP-8.1 |
| 12 | Eleven redemptions in a minute | The eleventh refused | IDP-8.3 |
| 13 | Company path, client of Ceyx missing | `ORN_IDP_CLIENT_FAILED`; checklist shown | IDP-7.2 |
| 14 | A link of 24 hours; restart, sleep, and a clock set back one day | Expired in time after the first two; void after the third | IDP-8.2 |
