# Report of the practical test

## Purpose

The one-page report of RDM-3.4: each assumption and each item of IDP-5, green, yellow or red. The
devices were tested by the maintainer on 2026-12-22 with `ornis` 0.2.1 and Pocket ID 3.3.0.

## Result

**0.3.0 can start.** No item of Pocket ID is red. Three mandatory items are yellow (M4, M6, M13),
and M18 is not fully confirmed. M4 needs a proof before the rules of roles are coded.

| Assumption (RDM-3.3) | Result | What was seen |
|---|---|---|
| Phones resolve the internal name | Green | Android phone and tablet, and two Windows computers, with the own responder. With 0.2.0 it failed |
| A person installs the local authority on a phone | Green | Phone and tablet, guided step by step, fingerprint identical. Not tried without help |
| A Sigstore bundle verifies offline | Green | In CI and in the releases since 0.1.0 |
| Pocket ID passes IDP-5 | Yellow | The items below |

## On the devices

| Point | Result | Note |
|---|---|---|
| P1, P2, P3 | Green | The four devices; Edge and Chrome on Windows, Chrome and Samsung Internet on Android. Firefox was not tried; macOS, iOS and Linux were not part of the test |
| P5 | Green | Own responder, beside the one of Windows |
| M14 | Green | The four devices, one subject. The tablet used the passkey of the phone, synchronized by its account |
| M6 | Yellow | Green on the server: new root, new passkey, same subject. Not tried on the other three, because repeating the root and the passkey on each is tedious |
| Languages, screens, five-minute task | Green | A person who did not know the program did the task in seconds, not timed exactly |
| Brand | Yellow | The screens say Pocket ID. Its settings offer the name of the application and its images; not tried |

## In CI (Linux and Windows)

Green: M1, M2, M3, M5, M7, M8, M9, M10, M11, M15, M16, M17, M19 and P4. The rest:

| Item | Result | Note |
|---|---|---|
| M4 | Yellow | The groups are in the token, but `scope` does not follow them: Pocket ID grants a permission to a client, not to a group |
| M12 | Green, corrected | The job said red: it opened an address that Pocket ID 3 no longer has. Repeated by the specification author with the program of 3.3.0 on Linux: a key limited to people, groups, login codes and the audit log invited, changed a group, deactivated and read changes, and was refused (403) a client, an administrator, a login code for an administrator and the settings |
| M13 | Yellow | Introspection did not answer active for the public client; modules verify the token with the published keys |
| M18 | Yellow | Its release files carry an attestation of their build. A published advisory process was not confirmed |

Rauthy, the reserve, publishes no program without containers: red in M7, the rest not tried. There
is no tested plan B for the provider.

## Findings

1. **Roles in Accipiter (M4).** Without another measure, a reader could ask for the scopes of an
   administrator, up to the ceiling of the issuer (ACS-1.4). Proposed: `ornis` writes, for each
   person, a
   claim with the scopes of its roles, and Accipiter reads it through `scope_claim` (its
   IDN-6.2). To be proved first in #158; if it fails, no installation gives Accipiter's
   administrator scopes to this issuer.
2. **Where a passkey is stored.** Edge offers first the cloud of its maker, with a new PIN. The
   registration guide must say which option to choose.
3. **The clock.** The server was about 80 seconds ahead of the phone. Certificates allow 5 minutes
   (NET-2.3, NET-2.7), so nothing failed; the first start should warn about a clock that is wrong.
4. **Stopping.** The program stops, but slowly and in silence, so the person pressed Ctrl+C twice.
   A service must say that it is stopping.
5. **Changing the name** costs a new root and a new passkey on every device: the first start must
   say it when the name is chosen (NET-1.1).

## Decision

The own domain is offered and never required; the local authority stays a normal path, set up by
whoever installs [Maintainer, decision 58]. M14 is green, so NET-1.3 already says so.
