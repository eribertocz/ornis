# Report: a module that acts for a person

## Purpose

The proof that issue #232 asks for: with the real Pocket ID, can a module ask another one in the name of a
person, with a short token, few scopes, also while the person is away. Written on 2026-12-23.

**How it was tried.** The published program of Pocket ID 3.3.0 on Linux, with new state and the main settings of
IDP-4.7, its rate limit off. An invented person signed in with a passkey in a real browser with a virtual
authenticator. What is known only from the code of the same version says so. The modules were
not run: what Accipiter (`5b9baa0`) and Ceyx (`7c0d4441`) accept is read in their published rules.

## Result

**Nucifraga 0.1 can start with Pocket ID, without a token exchange**, if each module has one client per level of
permission. Two rules of today do not work and must change first (findings 1 and 2).

| # | Point | Result | In one line |
|---|---|---|---|
| 1a | A token for one module, 5 minutes, subject of the person | PROVED | One `resource` for each authorization; 1 minute is the shortest life |
| 1b | It names who acts | PROVED | `client_id` always; `act` as a fixed claim of the client |
| 1c | Exchange of a token (RFC 8693) | NOT POSSIBLE | No such grant |
| 2a | Only the scopes asked | PROVED | In `scope`, at authorization. Never at renewal |
| 2b | Never more than the role | PROVED, with a condition | Only by the claim of the group, which ignores the scopes asked |
| 3a | Renewal while the person is away | PROVED | `offline_access` survives the sign-out of the person |
| 3b | Cut at once | PROVED for renewals | A live token is accepted until it expires |
| 4a | A new act of the person | PROVED | `max_age`, `prompt=login`, or a client that always asks for the passkey |
| 4b | The access token says it | NOT POSSIBLE | `auth_time` and `amr` are only in the ID token |
| 5 | One token for Ceyx and Accipiter | NOT POSSIBLE | One audience for each token |

## 1. A token for one module

All the grants are registered in `backend/internal/oidc/provider.go:105-115` and published in
`discovery_handler.go:99`: authorization code, refresh, device code, client credentials.

| Request | Answer |
|---|---|
| `GET /authorize`: `client_id=nucifraga`, `resource=https://accipiter.example`, `scope=offline_access ornis accipiter:discover accipiter:query`, PKCE; then `POST /api/oidc/token` with the code | 200, `expires_in` 299, `typ` `at+jwt`, `aud` `["https://accipiter.example"]`, `sub` the person, `client_id` `nucifraga`, `act` `{"sub":"nucifraga"}` |
| The same with `resource=https://ceyx.example`, `scope=… ceyx:read` | 200, `aud` `["https://ceyx.example"]` |
| `grant_type=urn:ietf:params:oauth:grant-type:token-exchange` with a valid subject token | 400 `invalid_request` |
| `grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer` | 400 `invalid_request` |
| `grant_type=client_credentials`, no access as itself | 403 `access_denied` |
| A code or a refresh token of Accipiter used with `resource=https://ceyx.example` | 200, but the audience is still Accipiter: the parameter is ignored |

- Each module is an "API" of the provider with its own address and permissions. A module that calls two others needs
  **two authorizations and two refresh tokens**. The second one is silent while the person has a session.
- `act` is not one of the claims that Pocket ID reserves (`common/claims.go:17-38`): `aud`, `scope`, `auth_time` and
  `acr` were refused with 400 and `act` was accepted. It is a fixed value of the client, not proof of a delegation.
  Accipiter does not need it: without `act` its actor is `client_id` (its IDN-8.1).
- With `openid` in the request the token also has the provider as audience. Without it, only the module. The claims
  of the group then need a scope of their own (here, `ornis`).

## 2. Only the scopes asked, never more than the role

| Case | Answer |
|---|---|
| `nucifraga` asks only `accipiter:discover` | `scope` is `ornis accipiter:discover` |
| A client without the permission `accipiter:admin` asks for it | 200, the scope is dropped |
| The person approves one of two scopes on the consent screen | `scope` has only that one, and no offline access |
| Renewal with `scope=accipiter:discover` | 200, **all** the scopes of the grant: the parameter is ignored |
| One permission taken from the client | The next renewal no longer has it |

- Groups and claims never limit `scope`. `HeldScopes` does it only for the provider's own interface
  (`api/service.go:1274`). A group can only open or close a whole client (`claims_service.go:205`).
- **Finding 1. With ACS-1.8 as written, a token asked only to read is worth the whole role.** An administrator whose
  token was asked with `accipiter:discover` got `scope` = `ornis accipiter:discover`, but `ornis_scopes` = all the
  scopes of an administrator. Accipiter reads only the second (`scope_claim`, its IDN-6.2). The third
  condition of the issue fails.
- **It has a way without changing any program (PROVED).** The group carries a second claim, `ornis_scopes_read`, and
  the claim policy of the client `nucifraga-read` publishes it with the name `ornis_scopes`. The token of the same
  administrator then said `accipiter:discover accipiter:query`, at sign-in and at each renewal.

## 3. Renewal while the person is away

| What happened | Next renewal | Live access token |
|---|---|---|
| The person signs out of the provider | With `offline_access`: 200. Without: 400 `invalid_grant` | Introspection: inactive without `offline_access` |
| Administrator lowered to reader | 200, with the claim of a reader | Keeps the old claim until it expires |
| Taken out of every group of the client | 403 `access_denied`; works again if put back | Introspection: inactive |
| Deactivated | 400 `invalid_grant`; still refused after activating the person again | Introspection: inactive |
| Removed | 400 `invalid_grant` | Introspection: inactive |
| An administrator ends every session of the person | 400 `invalid_grant`, `offline_access` included | Introspection: inactive |
| The person removes the module from its account | 400 `invalid_grant` for that module; Ceyx keeps working | Introspection: inactive |
| The client is disabled | 401 `invalid_client`; works again if enabled | The client can no longer ask |
| The client loses its access to the module | 400 `invalid_request`; works again if given back | Not tried |
| The refresh token of one client used by another | 400 `invalid_grant` | — |

- Where the token was looked at, its **signature and expiry stayed valid**: a module that checks only
  those accepts it until it expires, at most 5 minutes and the 60 seconds of tolerance (Accipiter IDN-3.8).
- **Rotation (PROVED).** Each renewal gives a new refresh token. The old one still works for 60 seconds
  (`store.go:38`) and gives a second valid token. After that, its use is refused and ends the whole grant: the valid
  successor was refused too.
- **Lifetimes.** 30 days by default and from 1 minute to 365 days (`model/client.go:31-38`). Each renewal starts the
  count again and no grant has a last day (READ IN CODE, `flow_refresh.go:127-130` of its library).
- A refresh token is given **always**, also without `offline_access`; then it dies with the session of the person.
- **There is no revocation endpoint** (RFC 7009). `ornis` can end everything of a person, but one module of one person
  only that person can cut, from its account.
- **Finding 3. Introspection does not serve the modules.** A client may only ask for its own tokens
  (`introspection_handler.go:57`): the client `accipiter` got `{"active": false}` for a good token of `nucifraga`.
  If Accipiter were given `introspection` (its IDN-9.1), it would refuse every request. This explains M13.

## 4. More permission only with an act of the person

| Request, with a session of a few seconds | Passkey asked | ID token |
|---|---|---|
| Nothing special, `prompt=none`, `max_age=3600` | No | `auth_time` of the sign-in, `amr` `["phr"]` |
| `max_age=0`; `prompt=login` | Yes | New `auth_time` |
| `prompt=none` with `max_age=0` | — | Error `login_required` |
| `acr_values=phr` | No: ignored | `acr` `0` |
| A client with `requiresReauthentication` | Yes, each time, whatever the module asks | Not asked |

- The access token had no `auth_time`, `amr` or `acr` in any case, so Accipiter and Ceyx cannot check by themselves
  that the person has just acted. RFC 9068 and RFC 9470 give those claims for this use.
- **A way with what exists (PROVED).** A client `nucifraga-change`, only for the groups that may change, without
  offline access, that always asks for the passkey, with an access token and a refresh token of 1 minute. A reader was
  refused; an administrator was asked for the passkey twice in a row; after 65 seconds the renewal was refused.
- Its limit: refresh cannot be turned off (`client.go:51-54`), so a module that renews each minute goes on while the
  session of the person lasts, one day at most. This protects from a thief of the token, not from a module that lies.

## 5. One token for Ceyx and Accipiter

| Request | Answer |
|---|---|
| `resource` twice | `invalid_target`, "Only a single 'resource' parameter is supported" |
| `audience` added | Ignored |
| Scopes of both with one `resource` | `invalid_request` |
| One "API" of the whole platform with the scopes of both | 200, `aud` `["https://platform.example"]` |

- Accipiter (IDN-3.7) and Ceyx (SGN-8.14) would each accept a list with their address in it. Pocket ID does not give
  that list, so Ceyx's SGN-8.4 (the same token for both) cannot be met.
- The last row would pass in Accipiter with `expected_audience` (its IDN-2.2). It is **not recommended**: a token
  for one module would be good for all of them, which is the opposite of point 1.
- **Better for a draft.** Ceyx checks the document with the token for Ceyx and gives back the queries to check;
  Nucifraga checks them in Accipiter with its token for Accipiter. No module forwards a token.
- **Finding 2. The sign-in of Ceyx fails with Pocket ID as its rule is written.** SGN-5.1 asks for
  `openid accipiter:discover accipiter:query` without `resource`: the answer was `invalid_scope`. With `resource` it
  worked. Ceyx must send it (RFC 8707) when its configuration says so.

## Ways to give what is missing

| | A. Clients per level | B. Exchange in `ornis` | C. Another provider | D. Contribution to Pocket ID |
|---|---|---|---|---|
| What | Own refresh tokens of the provider, one client per module and level | A small RFC 8693 issuer | One that has RFC 8693 | `auth_time` in the access token, introspection by the module that receives it, narrower scope at renewal; later RFC 8693 |
| Cost | Small: preparation, one more claim per group | Large: keys, rotation, record, tests, attacks | Large: IDP-5 again, packages, moving persons | Small for the first three, large for RFC 8693; the date is not ours |
| Security | Good. Two or three refresh tokens to keep for each person | A second key that can speak for everybody | Good, more surface | Best: cut and act of the person become checkable |
| Accipiter | Nothing; one improvement | A second issuer, and joining its persons | Its issuer changes | Nothing |
| Ceyx | `resource` (finding 2) | The same as Accipiter | Its issuer changes | `resource` |

**B is not right for `ornis`.** It has no business logic, but an issuer of tokens decides who is who at each request:
- Accipiter and Ceyx identify a person by issuer and subject. A token of `ornis` would be **another person** (Accipiter
  IDN-2.5), with other rows by subject, receipts and records, and two issuers cannot share an address (IDN-2.7).
- `ornis` would have to be up for every request, and whoever takes its key speaks for every person. A second issuer also
  appears with a company provider, where the company does not expect it (PRI-3, PRI-4).

**C, what was verified in their own documentation on 2026-12-23** (neither was run):

| | Keycloak | Zitadel |
|---|---|---|
| RFC 8693 | Supported since 26.2; `act` (delegation) is only a preview; no `resource` | Yes, with `act`; narrows audience and scope |
| Licence | Apache 2.0 | AGPL 3.0 since version 3 |
| Weight | Java; a download of 159 MB (26.4.7); 1,250 MB of memory as its base for sizing | About 512 MB, and a PostgreSQL apart |

Pocket ID used 89 MB of memory in this test, is one program of 94 MB with its database inside, and has the BSD 2-clause licence.

## Recommendation

**A now, with D asked in parallel. Neither B nor C.** A uses only authorization code, refresh and one audience per
token, which any serious provider has; Nucifraga keeps the same code if D or another provider arrives.

1. **`ornis`.** Two clients for Nucifraga in IDP-7.1: `nucifraga-read`, with offline access and a consent page, so
   that the person allows the work while away (an exception to IDP-7.4), and `nucifraga-change`, as in section 4. Access
   tokens of 5 minutes and 1 minute. In ACS-1.8, one claim per level (`ornis_scopes`, `ornis_scopes_read`), and in
   ACS-1.10 both are checked. For `nucifraga-read`, a refresh token of 30 days or fewer.
2. **Ceyx.** Send `resource`; review SGN-8.4 as in section 5.
3. **Accipiter.** Nothing to begin. Asked as an improvement: a claim that is the **ceiling of the person**, so that
   the effective scopes are those of `scope` that are also in it. It makes the second claim of the group needless.
   It must not be given `introspection` with Pocket ID (finding 3).
4. **Nucifraga.** Keep one refresh token for each module it calls, encrypted; never use one twice; take a refused renewal as
   the end of the permission; keep the last day of each permission.

**What a company's own provider needs:** authorization code with PKCE; one audience for each module, by `resource`, by
its own parameter or fixed in the client; signed access tokens of 5 minutes, one hour at most (Accipiter IDN-3.9);
`offline_access` with rotation, ended when the account is disabled; `max_age` and `auth_time`; and the scopes of the
role in a claim or in `scope`, for each client. The test sign-in of IDP-7.2 should check each one. A provider
that cannot limit scopes by person leaves the ceiling of Reader (ACS-1.8).

## Against the conditions of the issue

| Condition | State |
|---|---|
| Accipiter answers with the rows of the person and records Nucifraga | Follows from its rules (IDN-2.5, IDN-8.1); **not tried** |
| A token to read is refused to change | The token has only the scopes to read; the refusal by Accipiter **not tried** |
| On removing the person, the next renewal fails | Proved |

## Not tried

Accipiter and Ceyx with these tokens; Windows; a real passkey; `offline_access` for days; two renewals at the same instant;
the sign-out notice to the modules; any other provider; whether the project would accept the contribution.

Sources: keycloak.org (`securing-apps/token-exchange`, standard token exchange in 26.2, memory sizing), Maven Central (size, licence), zitadel.com (token exchange, production, licence), RFC 8693, RFC 8707, RFC 9068, RFC 9470.
