# 1. Vision

Today each module of Ornis installs on its own, and nobody answers for the whole. `ornis` is the
product the customer sees: it brings the modules together, installs them at once and guarantees
that they work together. It owns everything that belongs to the platform and not to one module.

**Where something goes.** If one module uses it, it goes in that module. If two or more modules
use it, or it belongs to the customer at installation, it goes in `ornis`. No new repository is
created for a capability.

## What `ornis` is in charge of

| # | Duty | Specified in |
|---|---|---|
| 1 | The installer of the whole platform, with one installation folder | Planned (`INS`) |
| 2 | The first start: asks once whether the customer already has an identity provider, and connects everything according to the answer | Planned (`INS`) |
| 3 | The optional bundled identity provider: chosen, packaged, configured and updated by `ornis` | Planned (`IDP`) |
| 4 | Factory roles, already connected to the permissions of Accipiter | Planned (`IDP`) |
| 5 | Security fixes of the bundled provider, under a written commitment with a fixed deadline | Planned (`IDP`) |
| 6 | Backup and upgrade of the whole, the bundled provider included | Planned (`BKP`) |
| 7 | The platform compatibility table | [`platform/compatibility-table.md`](platform/compatibility-table.md) |
| 8 | The getting-started guide, from first start to first query | Planned (`GDE`) |
| 9 | Guides per kind of customer: connecting the company's provider; the bridge recipe for old directories; the bundled provider | Planned (`GDE`) |
| 10 | Cross-module conformance C2: the same query gives the same result and the same refusal through every channel | Planned (`XMC`) |
| 11 | One person, and growing: the bundled provider alone for one person; the assistants for moving and for changing identity provider | Planned (`INS`, `BKP`) |
| 12 | The delivery contract C6: written here, requested from each module, checked by a published program | [`delivery/`](delivery/) |

## What `ornis` is not in charge of

| It does not | Who does |
|---|---|
| Validate tokens, apply permissions, audit | Accipiter |
| Send a person to sign in, show screens | Ceyx |
| Compile, transform or query data | Menura, Mergus, Accipiter |
| Operate a bridge to an old directory | The customer or its partner, with the guide of `ornis` |
| Keep the users of a customer that has its own provider | The customer's provider |
