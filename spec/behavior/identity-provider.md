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
  brand, offers Spanish and English, and keeps them current with each release. Its logos are `ornis-mark` and `ornis-mark-dark`,
  its small icon is `ornis-mark-small` (EXP-7.7), and its background is a plain one of the color of the page: no picture of the provider's own stays.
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
- **IDP-4.3.** It is packaged by `ornis` from the provider's own release, and never rebuilt. The row names the SHA-256 of its
  program for each platform (`bundled_provider.files`), and the table is signed by `ornis`: the installer and the updater accept that
  program and no other, or it is `ORN_INS_UNVERIFIED`. What its authors signed is verified once, when the row is written (CMP-3.2). It runs as its own service with its own
  unprivileged account (PRC-1). Its state is part of every backup (BKP-1.3).
- **IDP-4.4.** `ornis` talks to it only through one adapter with one implementation, which uses
  its published administration interface with the narrowest permission it offers. Clients, their permissions and the claims
  that reach a token are written only in a **preparation**, at the first start, a rotation, a
  restore, and an upgrade or a return between rows whose `clients` differ: the provider answers only on loopback, with an administration key made for that run and
  deleted when it ends. Every other call uses the client of IDP-4.8. Brand and settings are those of IDP-4.7. PRI-4 holds
  for every module: no module depends on the bundled provider.
- **IDP-4.5.** It offers no password sign-in: passkeys only. A login code of the provider opens a session by itself, so nobody receives a role by one:
  **the person of an open link is in no group.** It enters its group only when `ornis` sees the passkey of that link (IDP-4.11), so what the code opened gives nothing in
  any module (IDP-7.4). An invited person has no group until then. A person who exists (ACS-6.5) leaves its group when its link is used, not before, and has it back with the passkey,
  or, when the link ends without one, only if it still has another known passkey. The record keeps its role meanwhile, and ACS-3.1 counts that one. When the time of the code ends
  without a passkey, `ornis` ends the sessions of the person.
- **IDP-4.6.** Its fixes follow UPG-4.
- **IDP-4.7.** **Only what `ornis` uses is on.** The program is never changed (IDP-4.3); what is not used is turned off by its settings,
  which `ornis` gives to the service as environment variables at each start. With `UI_CONFIG_DISABLED` they are the whole configuration, and no
  screen or call can change it. For Pocket ID 3 they are these [Verified: its code and its program 3.3.0, 2026-12-23]:

| Setting | Value | What it does |
|---|---|---|
| `UI_CONFIG_DISABLED` | `true` | The settings are only these |
| `ALLOW_USER_SIGNUPS` | `disabled` | Nobody creates an account alone: every person is invited (ACS-6.2) |
| `EMAIL_LOGIN_CODES`, `EMAIL_LOGIN_CODES_FOR_ADMINS` | `disabled`, `false` | No sign-in with a code by mail (IDP-4.5) |
| `DEVICE_LOGIN_ENABLED` | `false` | No sign-in approved from another device, which a deceived person could approve for someone else. It is on unless this is set |
| `SMTP_ENABLED`, `REQUIRE_USER_EMAIL`, `EMAILS_VERIFIED` | `false` each | `ornis` sends the mail; an address is optional and never counts as proved |
| `ALLOW_OWN_ACCOUNT_EDIT` | `false` | A name and an address change only in "People and roles", because IDP-6.1 joins by address |
| `LDAP_ENABLED`, `CIMD_URL_ALLOWLIST`, `ENABLED_FEATURES` | `false`, `[]`, `[]` | No directory, no client that registers itself, no page of an optional part |
| `WEBAUTHN_USER_VERIFICATION` | `required` | A passkey always asks for the finger, the face or the PIN |
| `SESSION_DURATION` | `1440` | A session of the provider lasts one day |
| `ANALYTICS_DISABLED`, `VERSION_CHECK_DISABLED` | `true` each | It tells its authors nothing and asks for no version |
| `FIDO_MDS_URL`, `FIDO_CMDS_URL`, `ICON_LIBRARY_URL` | `disabled` each | It downloads nothing |
| each `OUTBOUND_ALLOWED_HOSTS_…` of its release | `none`, but the list of IDP-7.8 for `…_BACKCHANNEL_LOGOUT` | It opens no connection to a private or loopback address, but the sign-out notices of the modules |
| `CLUSTER_PORT` | a free UDP port of the loopback, chosen by `ornis` | It opens this second port always, and does not start when another program has it |
| `ALLOW_INSECURE_CALLBACK_URLS`, `DISABLE_RATE_LIMITING`, `TRUST_PROXY` | `false` each | Its protections stay on |
| `APP_NAME`, `APPEARANCE` and the paths of its images | those of `ornis` | The brand (IDP-3.2) |

  `STATIC_API_KEY`, `MAXMIND_LICENSE_KEY`, `AUDIT_LOG_STREAM_URL` and the exporters of measurements are never set, the first one apart, and only
  in a preparation. A release of the provider with a setting or an optional part that this table and its tests do not know is not
  admitted to a row until this rule says what to do with it.
  Ended without its own stop, the provider refuses to start until 90 seconds after that instant by the system clock, which may be a year when the clock was wrong. So it is always stopped with
  its own signal and its time to end, on Windows too. After a cut nobody waits: when the provider answers that one instance already runs, `ornis` asks the updater to
  renew its folder (PRC-5.2, operation 11), once for each start. `import --forcefully-acquire-lock` and `HA_ENABLED` are never used, nor is its database changed by hand.
  Meanwhile the console and the pages of the first start show `service.provider-starting`. If it has not started after 3 minutes [Default] it is `ORN_PRC_SERVICE_DOWN`; when the clock is behind the last
  trusted time (PRC-4.4) or behind the last instant that `ornis` recorded while the provider ran, the cause shown is `error.service-down.cause.clock`.
- **IDP-4.8.** **`ornis` is a client, not a person.** Outside a preparation `ornis` uses the provider as the client `ornis-administration`, with a
  secret, no redirect address and no person: it asks for an access token of its own, of 5 minutes, with only `users:read`, `users:write`,
  `users:login-codes`, `groups:read` and `audit-logs:read` on the interface of the provider. That client cannot read or change
  a client, a setting or a permission, nor create an administrator of the provider.
  The groups of `ornis` and their claims are made in a preparation: with `groups:write` that client could also change which groups may use a client. The check of ACS-1.10
  reads that list too. Its secret has no end date and is changed by "Rotate keys" (SEC-5).
- **IDP-4.9.** **No person administers the provider.** No person has the administrator mark of the provider, an administrator of Ornis included: its
  administration screens and its door for assistants of artificial intelligence, which cannot be turned off, then refuse everyone. The check of
  ACS-1.10 includes the mark, and one that appears is the severe notice of that rule.
- **IDP-4.10.** **Its first-administrator page never opens.** The provider gives its own administration to the first visitor while it has no person.
  So a preparation creates first the person `ornis-setup`, deactivated, with no group, passkey or address, and the provider answers outside loopback only
  after `GET /api/signup/setup` answers 404. `ornis` asks it at each start and every minute [Default]. If the page is ever open, or that person is missing, the provider is stopped at once, that person is created again while only this computer reaches it, and then it answers again. If any of it fails it stays stopped, and it is tried at the next look. `ornis` never shows, counts, changes or removes that person, and creates it again when it is missing.

- **IDP-4.11.** **Every passkey is known.** The provider lets whoever holds an open session add a passkey, without asking for the one that exists. So `ornis` keeps the identifier
  of each passkey that was made through one of its links or its page of the second passkey, and each of those admits exactly one. Every minute [Default], from the log of the provider, before each confirmation
  (ACS-3.5) and in the check of ACS-1.10, it looks for others. One that it does not know is removed at once, whoever its person is, the sessions of that person end, its open link is void, and administrators and
  that person receive `notice.passkey-removed`, solved when an administrator marks it as reviewed, which is an entry of the record. When two appear for one link, both are removed.
  The page of the second passkey opens only after a confirmation as that of ACS-3.5, made by the person whose passkey it will be, whatever its role: with only an open session, somebody else could make a passkey that `ornis`
  takes as known. The page of the provider does not come back, so the confirmation and that page open in another tab, and the page of the console waits until `ornis` sees the passkey. That person receives a mail (`mail.passkey-added`) where a mail server is configured, and the record has the entry `passkey.added`.
  The passkeys that `ornis` knows are never touched, so nobody is left outside. A restore brings the list and the provider of the same instant.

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
- **IDP-6.6.** **The orders of a change** (DLV-7.9). Before step 2, the console shows for each module the number of `count_private_loss`, or that the module
  does not say it. Each join that is confirmed goes to every module with `apply_aliases`; when one does not do it, the join stays pending and `undo_aliases`
  takes it back in the others. The undo of IDP-6.2 uses `undo_aliases`.

## IDP-7 Clients

- **IDP-7.1.** Every installation has these OpenID Connect clients:

| Client | Redirect address | Flow |
|---|---|---|
| Ceyx | of the row (IDP-7.10) | Authorization code with PKCE; refresh with offline access (M10) |
| Nucifraga | of the row (IDP-7.10) | Authorization code with PKCE |
| Console of `ornis` | `https://<console name>:<port>/signed-in` (NET-4.1, NET-4.2) | Authorization code with PKCE; `max_age=0` for ACS-3.5 |

- **IDP-7.2.** With the bundled provider, `ornis` registers them itself. With a company provider,
  the assistant shows a checklist with every value to create and verifies each client by a test
  sign-in before going on.
- **IDP-7.4.** With the bundled provider, only the groups of `ornis` may use its clients. Each client requires PKCE, has the device
  code flow off, which is on unless it is said, and shows no consent page, because the three belong to the installation. The address of a
  resource is written without a final `/` everywhere, because the provider removes it.
- **IDP-7.5.** **One module for each token.** Pocket ID gives an access token for one resource, and only when the authorization request names it with `resource`
  (RFC 8707); without it, a request with scopes of a module fails with `invalid_scope`. So each module that asks for a token for another one sends `resource`
  with the address of that one (OPEN-19), and no token is good for two modules. [Verified in `spec/reports/acting-for-a-person.md`]
- **IDP-7.6.** **No introspection with the bundled provider.** It answers a client only about the tokens of that client, so a good token of another one reads as
  not active. `ornis` never configures it in a module; the short life of a token is the bound (ACS-4.1).
- **IDP-7.7.** **Claims travel with `openid`.** Pocket ID adds a claim only when the request has a scope to which its claim policy ties it, and a
  module asks only for the scopes that it needs. So the policy of each client ties to `openid` the claim `groups`, in the ID token, and the claim
  `ornis_scopes`, in the access token (ACS-1.8), taken from the claim that the group carries for that client (ACS-1.11).
  `groups` goes in the access token too, so that whoever authors the model can take its roles from it (ACS-1.5); `ornis` configures nothing with it there. Without `groups` in the ID token, Ceyx refuses everybody with `CYX_SIGN_NO_ROLE`. [Verified with Ceyx at `9baeeae0`, 2026-12-23]
- **IDP-7.8.** **Sign-out notice.** When a module publishes an address for the back-channel sign-out of OpenID Connect, its client has it, so the session of a person who
  signs out, is deactivated or loses its group ends in the module at once and not at the next renewal. `OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT` lists the exact
  names of those addresses and nothing else, and the provider trusts the authority of their certificates. A notice that does not arrive leaves the bound of ACS-4.1.
  A notice may come without `sid`, and then it ends every session of its `sub`. The provider tries for about 10 seconds: a module that is stopped for longer learns it at its next renewal.
- **IDP-7.9.** **A client without persons.** A module with `machine_client_id` (DLV-6.9) receives a client of its own, with the client credentials
  flow and no other: no redirect address, no group, no offline access. The module that is called names it in `machine_clients`, and gives it versions and capabilities,
  never data. It exists only when both modules declare their fields. With a company provider it is one more line of the checklist of IDP-7.2.
- **IDP-7.10.** **The addresses of a client.** The row states them for each module that signs persons in (`rows[].clients`): `redirect_paths`, `sign_out_paths`,
  `back_channel_logout_path`, or `null`, and `offline_access`. Each path begins with one `/`, never with two, has no `..`, `?`, `#`, `*` or `\`, and is joined to the `public_url`
  that `ornis` writes, so no client ever sends a person or a notice to another place. They are read from the published release of the module, and the tests of CMP-4 sign in with them.
  `ornis` knows no module by its name (ARC-2.4): one without an entry gets no client. From C6 1.3 the release sheet of the module states them (OPEN-22), and the row no longer does.
- **IDP-7.3.** Machine callers (for example Ceyx to Accipiter) use what each module publishes;
  `ornis` only configures it.

## IDP-8 One-time links

- **IDP-8.1.** Every one-time link of `ornis` (first administrator, invitation, rescue,
  re-registration) carries at least 128 random bits, in the fragment of the address, never in the
  query. Its page sends `Referrer-Policy: no-referrer` and `Cache-Control: no-store`.
- **IDP-8.2.** A link is redeemed once, atomically. It expires when either its instant of expiry by
  the system clock or its length by a monotonic clock is reached, whichever comes first, so a
  restart or a sleep never lengthens it. When the system clock goes back more than 5 minutes
  (PRC-4.4), every open link is void, with its login code and the registration that it opened. A used link
  answers `ORN_IDP_LINK_USED`; an expired one, or one that a newer link voided, `ORN_IDP_LINK_EXPIRED`.
- **IDP-8.3.** Redemption attempts are limited to 10 per minute per source [Default]. Every
  redemption is recorded (ADM-6), never with the link.
- **IDP-8.5.** **The page of a link** is `/link` on the console's name, open without a session and with no other
  content; it sends the fragment in the body of a request. Where a passkey is to be registered in the
  bundled provider, `ornis` then asks it for a login code of at most 5 minutes and sends the browser to the
  provider's own page. That second address is the one exception to IDP-8.1, and `ornis` never logs
  it. The code has 6 characters; it is accepted because it lives 5 minutes, is used once, each address may try 5 times, and it gives no role (IDP-4.5). The use of a link starts a session bound to that browser: until the passkey exists or the link expires, it asks for another
  code with "Try again", and voids the one before; before the new code is given, every session of the person ends, because somebody else may have used the first one. The provider cannot void a code, so `ornis` voids it by using it itself and ending the
  session that this opens: 30 seconds before its end, when the passkey exists, and when the person is deactivated or changes its role. A code that ended without being used works again when the clock is put back,
  so none is left so. Until it is used or voided, `ornis` keeps it in its secret folder (PRC-5.7), and voids it at its next start, or when the clock goes back (IDP-8.2), if it could not before. After that, or in another browser, the person receives a new link from an administrator.
- **IDP-8.6.** **Used only by a person.** Opening the page of a link uses nothing: it shows what the link is for and one button, and only the
  button sends the fragment. A program that opens links to look at them, as those of mail and chat do, does not spend it.
- **IDP-8.7.** **The first administrator of a module.** When a module declares `first_administrator_link` (DLV-7.9), the console offers it to an administrator, confirmed (ACS-3.5),
  and in the first start at the end of INS-6.5. The link is shown once, in the page that asked for it, with `Cache-Control: no-store`; `ornis` keeps it nowhere and IDP-8.4 holds. `ornis`
  refuses a link that does not begin with the `public_url` that it wrote itself, so that a module cannot send an administrator to another place. The record says who asked and for which module.
- **IDP-8.8.** **After a restore** every link of before is void, and every login code that the restored secret folder holds is voided before the provider answers outside loopback:
  a link that was used after the backup would otherwise be open again. A pending invitation then offers a new one (ACS-6.2).
- **IDP-8.9.** **Memory of a link.** `ornis` keeps what is left of a link, never the link, for 30 days after its end [Default], to answer "used" or "expired"; then, and for a link that it never made, the answer is
  `ORN_IDP_LINK_EXPIRED`, in the same time.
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
| 5s | A program of the provider with one byte changed, and one of another version, in the package of the row | `ORN_INS_UNVERIFIED`; nothing starts | IDP-4.3 |
| 5t | A row whose `clients` has a path `//other.example`, `/../x`, with `?`, or without its first `/`; a module without an entry | The row is refused each time; no client, and the console says so | IDP-7.10 |
| 5b | The real provider with the settings of IDP-4.7: an account created alone, a code by mail, a sign-in from another device, a setting changed with the preparation key, an own address changed by a person | Each refused, or nothing changes | IDP-4.7 |
| 5c | The real provider for 24 hours of its clock, with the network watched | No connection, but the sign-out notices to the installed modules | IDP-4.7, IDP-7.8 |
| 5d | A release with one more setting or optional part | Not admitted; the new one is named | IDP-4.7 |
| 5e | The client `ornis-administration` asks for `clients:write`, reads the clients and the settings, and creates an administrator of the provider | Refused each time | IDP-4.8 |
| 5f | An administrator of Ornis opens the administration of the provider, by its screens, its calls and its door for assistants | Refused each time | IDP-4.9 |
| 5g | The page of the first administrator, from another computer, at each step of the first start, of a restore and of a rescue; the person `ornis-setup` removed by hand | Never available; created again | IDP-4.10 |
| 5m | The client `ornis-administration` changes which groups may use a client, a claim or a group; a group outside those of `ornis` allowed by hand | Refused; severe notice of ACS-1.10 | IDP-4.8 |
| 5n | A passkey made on the own page of the provider; two made during one link; the same one after a restore | Removed within a minute and noticed; both removed and the link void; the known ones still work | IDP-4.11 |
| 5u | An open session of a person, without its passkey, asks for the page of the second passkey | `ORN_ACS_CONFIRMATION_REQUIRED`; no passkey admitted | IDP-4.11 |
| 5v | An unknown passkey found by the look of a minute, by a confirmation, by "Try again" and by the daily check | The notice each time | IDP-4.11 |
| 5o | The code of an invitation used, and no passkey made; the same with a person who had a role and another passkey | No module opens; after 5 minutes no session is left; the role is back | IDP-4.5 |
| 5q | The provider ended by force with the clock a year ahead, and the clock then corrected; the same with 10 minutes; `ornis` ended by force at each step of the new start | It starts in a new folder, with the same persons, subjects, passkeys and sessions; the folder of before is in use until then, and no copy is left | IDP-4.7 |
| 5r | The new start fails too, with the clock behind | The cause is the clock, with what to do | IDP-4.7 |
| 5p | The provider ended by force, and its `CLUSTER_PORT` taken | Started again alone, with the text meanwhile; another port chosen | IDP-4.7 |
| 5h | A client of the installation used with the device code flow, and without PKCE | Refused | IDP-7.4 |
| 5i | A sign-in of Ceyx with the bundled provider, with `resource` and without it | A token whose audience has Accipiter and no other module; `invalid_scope` | IDP-7.5 |
| 5j | The configuration that `ornis` writes in each module | No introspection with the bundled provider | IDP-7.6 |
| 5k | A person signs in to Ceyx with the clients that `ornis` registers | The ID token has `groups`, the access token has `ornis_scopes`, and Ceyx opens with the role of the group | IDP-7.7 |
| 5l | That person signs out at the provider, is deactivated, or is moved to no group; again with Ceyx stopped for the notice | The session ends in Ceyx within 5 seconds; the second time, at the next renewal | IDP-7.8 |
| 6 | New provider token with `email_verified` false | Not joined | IDP-6.1 |
| 7 | Join of a Reader | Pending until confirmed; no role meanwhile | IDP-6.1 |
| 8 | Old provider after the switch | Every sign-in refused | IDP-6.1 |
| 9 | A module without the alias mechanism | Change not offered | IDP-6.3 |
| 10 | Link opened twice; second at the same instant | One redemption | IDP-8.2 |
| 10b | A link opened, and the registration left for 6 minutes | The code of the provider is refused; "Try again" works in that browser, and in no other | IDP-8.5 |
| 10d | The first of two codes of one person used after the second was made; a code used after the passkey exists; and after the person is deactivated and activated | Refused each time | IDP-8.5 |
| 10h | The first code used by somebody else, who stays signed in; the person presses "Try again" and makes its passkey | That session is closed before the second code; it never has a role | IDP-8.5 |
| 10i | A link used, and the clock put back 10 minutes before the passkey is made; a cut just after the passkey is admitted, and "Try again" in that browser | Code and registration void at once; no code is given to who already registered | IDP-8.2, IDP-8.5 |
| 10e | A code left unused until its end, `ornis` stopped by force before it voids it, and the clock put back 10 minutes | Voided at the next start; refused | IDP-8.5 |
| 10c | The page of a link opened ten times by a program that runs its scripts, then by the person | The person's use works | IDP-8.6 |
| 10f | A backup made with an open invitation, the link used, and the backup restored | `ORN_IDP_LINK_EXPIRED`; the invitation offers a new one | IDP-8.8 |
| 10g | A link that never existed, and one that ended 31 days ago | `ORN_IDP_LINK_EXPIRED` both | IDP-8.9 |
| 11 | Link in the query string | Refused | IDP-8.1 |
| 12 | Eleven redemptions in a minute | The eleventh refused | IDP-8.3 |
| 13 | Company path, client of Ceyx missing | `ORN_IDP_CLIENT_FAILED`; checklist shown | IDP-7.2 |
| 14 | A link of 24 hours; restart, sleep, and a clock set back one day | Expired in time after the first two; void after the third | IDP-8.2 |
| 15 | A join that one of three modules does not do | Pending; undone in the other two | IDP-6.6 |
| 16 | The client without persons asks for data, and signs in a person | Refused both | IDP-7.9 |
| 17 | A module that gives a link to another host; the logs, the record and the files after a good one | Not shown; no link in any | IDP-8.7 |
