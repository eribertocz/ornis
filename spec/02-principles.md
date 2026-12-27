# 2. Principles

Every implementer reads this page. Each principle is a rule of its own, approved by the
maintainer as rules R10 to R18 of the platform architecture (2026-12-17), and PRI-13 by decision 89. The last column names
the files that refine it; "—" means no file refines it yet.

| ID | Principle | Rule | Refined in |
|---|---|---|---|
| **PRI-1** | Know the modules; be needed by none | `ornis` MUST use only what each module publishes: its release files, its contracts and its own compatibility statements. It MUST NOT rebuild, patch, repackage or replace any of them. No module MAY depend on `ornis`: every module keeps working installed on its own. | DLV-1, CMP-1, CMP-6 |
| **PRI-2** | No business or data logic | `ornis` MUST NOT query, transform or compile data. It installs, configures, backs up, upgrades and tests the whole. | PRC-1.3, NET-4.2 |
| **PRI-3** | The bundled identity provider is optional, apart and replaceable | The bundled provider is one more OIDC issuer for Accipiter, under the same rules as any company's. It MUST NOT be active when the path chosen is a company provider or the bridge. | IDP-1, IDP-4 |
| **PRI-4** | Standard identity only | No module MAY depend on a particular identity provider: every one uses identity only through OpenID Connect, and replacing the provider is a configuration change. `ornis` reaches the bundled provider only through one adapter (IDP-4.4). | DLV-12 |
| **PRI-5** | No factory secrets | No file, image or installer of `ornis` MAY contain a password, key or secret. The first administrator is created through a one-time link that is unique to each installation. | INS-6.6, SEC-2 |
| **PRI-6** | Secrets are never shown | Secrets, access tokens, one-time links and business values MUST NOT appear in logs, errors, reports or files outside the declared secret places. | DLV-6, SEC-2.2 |
| **PRI-7** | One way of working: always with credentials | There is no mode without sign-in and no "small" or "large" edition. One person uses the bundled provider, configured by the installer, with the same programs as a large company. | INS-3.4, ACS-2 |
| **PRI-8** | Grow without reinstalling and without losing anything | Growing from one person to a large company keeps the data, the model and the whole history (audit, receipts and the keys that sign them). Every step is a guided assistant that can be undone. | GRW, IDP-6, INS-1.4 |
| **PRI-9** | Only `ornis` publishes an installer | Each module publishes a package that meets the delivery contract C6. `ornis` MUST NOT install a module version that fails the contract check, and that version does not enter the platform compatibility table. | DLV-14, CMP-3 |
| **PRI-10** | What is undefined is not invented | A behavior this specification does not define is a specification defect: it is reported and decided, never settled in code. | FLU-7.2 |
| **PRI-11** | Moving is restoring a backup | Moving an installation from one computer to a server uses the same mechanism as the daily backup, which includes the database of the bundled provider. What is tested every day is what is used to move. | DLV-10, BKP-5 |
| **PRI-12** | The consumer writes the delivery contract | C6 is written here, in English, with a version number. A module is asked for something new only through a new version of C6, never outside it. | DLV-1 |
| **PRI-13** | One form before 1.0.0, compatibility from 1.0.0 | Before its 1.0.0, `ornis` MUST NOT keep, read, convert or warn about a form that it replaced: the version that replaces it removes it, with all its code. From 1.0.0, a replaced form MUST work, with a warning, until the next major version, which removes it. In both, the data of the user are never lost and a contract never breaks without its own new version. | RDM-4.14 to RDM-4.17, CFG-1.5, UPG-1.23 |

- **PRI-0.** If a rule in another file seems to contradict a principle, that is a specification
  defect: the implementer stops and reports it (FLU-7.2).
