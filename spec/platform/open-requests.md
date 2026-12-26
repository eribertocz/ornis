# Open requests to the modules

## Purpose

Each rule that needs something a module has not published names an open request here. A request
is closed when the module publishes it in a release; the specification author reads that release
(FLU-8.4) and updates the rule. The texts sent are in [`../requests/`](../requests/).

| ID | To | What | Rules that wait |
|---|---|---|---|
| OPEN-1 | Ceyx | A role for auditors, or how an Auditor is shown | ACS-1.7 |
| OPEN-2 | Ceyx, Nucifraga | Ending another person's open sessions at once: C6 1.2, `commands.end_sessions` and `commands.remove_persons` (DLV-7.9) | ACS-4.4, BKP-5.9 |
| OPEN-3 | Accipiter, Ceyx, Nucifraga | Receiving the list of aliases old → new and undoing one: C6 1.2, `commands.apply_aliases` and `commands.undo_aliases` (DLV-7.9) | IDP-6.3, IDP-6.6 |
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
| OPEN-15 | Accipiter, Ceyx, Nucifraga | C6 1.1, `loopback_http`: accepting `http://localhost:<port>` for its own address and its issuer while it listens only on loopback, outside its development mode (DLV-6.8) | INS-2.2, DLV-12.2 |
| OPEN-16 | Accipiter, Mergus | C6 1.1, `peer_places`: Accipiter names the key that takes the place where Mergus publishes, and Mergus lists that place in `state[]` (DLV-6.8, accipiter#348). Accipiter answered in its 0.7.0: the place `gold` of `mergus`, in the key `mergus.location`, given exactly as in Mergus. It is settled once the sheet of Mergus 0.9.0 lists that place | DLV-6.6 |
| OPEN-17 | Accipiter | C6 1.1, `issuer_keys.scope_claim`: the key with the name of the claim that carries the scopes (DLV-6.8) | ACS-1.8 |
| OPEN-18 | Every module with the method `commands` | C6 1.1, `backup.while`: whether its backup command works while the service runs, so that a backup does not pause it (DLV-10.8) | BKP-1.4 |
| OPEN-19 | Ceyx, Nucifraga | Sending `resource` (RFC 8707) with the address of Accipiter in the authorization request; for Ceyx, in 0.4.0 | IDP-7.5 |
| OPEN-20 | Nucifraga | Its eleven requests of 2026-12-23, answered in [`../requests/nucifraga.md`](../requests/nucifraga.md) | The rules of its column "Where" |
| OPEN-21 | Accipiter, Ceyx, Nucifraga | The other fields of C6 1.2 that each one uses, as in [`../requests/c6-1.2.md`](../requests/c6-1.2.md) | DLV-6.9, DLV-10.9, DLV-10.10, BKP-4.5, IDP-7.9, IDP-8.7, NET-5.8 |
| OPEN-22 | Ceyx, Nucifraga | C6 1.3: the addresses of the client of the module in its release sheet, `client`: `redirect_paths`, `sign_out_paths`, `back_channel_logout_path`, `offline_access`. Until then the row states them | IDP-7.10 |
| OPEN-23 | Accipiter | How an administrator of an installation obtains the token that the command of Accipiter needs (its ADM-1.4): whether its release sheet declares a client for its administration, which `ornis` would register as any other. How the model is put in use is of Accipiter and Ceyx, not of `ornis` | ACS-1.11 |
| OPEN-24 | Mergus | C6 1.3, `describe_import` and `import` (DLV-10.11): Mergus agreed on 2026-12-25 to make them in its 0.12 as `mergus import`. And `own_secrets` (DLV-6.10), which it proposed | The import of 0.5.0 [decision 85] |
