# Open requests to the modules

## Purpose

Each rule that needs something a module has not published names an open request here. A request
is closed when the module publishes it in a release; the specification author reads that release
(FLU-8.4) and updates the rule. The texts sent are in [`../requests/`](../requests/).

| ID | To | What | Rules that wait |
|---|---|---|---|
| OPEN-1 | Ceyx | A role for auditors, or how an Auditor is shown | ACS-1.7 |
| OPEN-2 | Ceyx, Nucifraga | Ending another person's open sessions at once | ACS-4.4 |
| OPEN-3 | Accipiter, Ceyx, Nucifraga | Receiving the list of aliases old → new and undoing one | IDP-6.3 |
| OPEN-4 | Ceyx | Lasting notices, a general mechanism for every module | NTC |
| OPEN-5 | Ceyx | The entry "Installation" and "People and roles" for administrators | ADM-1.2 |
| OPEN-6 | Accipiter, Ceyx, Nucifraga | Trusting extra authorities from a file (`tls_trust_bundle`) | NET-2, DLV-6.6 |
| OPEN-7 | Every module | C6 1.0: requirement 13 (image), `commands.probe`, `commands.verify_backup`, `configuration.bindings` | DLV-2.5, DLV-6.6, DLV-8.4, DLV-10.6 |
| OPEN-8 | Nucifraga | Apache-2.0 licence; C6 from its first release | DLV-1.9 |
| OPEN-9 | Accipiter, Ceyx, Nucifraga | `__Host-` cookies, strict content security policy, `Cross-Origin-Opener-Policy` | NET-4.6 |
| OPEN-10 | Accipiter | Its seals place configurable outside the computer, with RFC 3161 time stamps | BKP-4.1 |
| OPEN-11 | Every module | Protected `v*` tags and a protected release environment | DLV-14.12 |
| OPEN-12 | Every module | Announced for C6 2.0: Windows programs signed through a free signing programme for open source [Maintainer, decision 40] | INS-3.6 |
| OPEN-13 | Mergus | `commands.serve` for its scheduler | DLV-1.7 |
| OPEN-14 | Accipiter | Recording every change of issuers and scope ceilings it reads | SEC-3 T27 |
| OPEN-15 | Accipiter, Ceyx, Nucifraga | Accepting `http://localhost:<port>` for its own address and its issuer while it listens only on loopback, outside its development mode, with cookie names of its own: an optional rule that enters C6 1.1 before the request is sent (DLV-1.6) | INS-2.2, DLV-12.2 |
| OPEN-16 | Accipiter, Mergus | Who writes `mergus.catalog_url`, the place where Mergus publishes: without it Accipiter starts but has no data (accipiter#348). Proposed: a binding of C6 1.1. Settled before #162 starts | DLV-6.6 |
| OPEN-17 | Accipiter | The name of the claim that carries the scopes (`scope_claim`) as a binding of its issuers, in C6 1.1 | ACS-1.8 |
