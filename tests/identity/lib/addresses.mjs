// Every administration address of the provider, listed from its code at the tag of the pinned
// release (`authz.Router` of each package, under `/api/admin/`), with the permission each one
// declares; the preview of a claim policy asks inside for one more, which is the one written here. A new release is read again before `RELEASE` changes.

export const RELEASE = "3.3.0";

const under = (permission, lines) => lines.trim().split("\n").map((line) => {
  const [method, path] = line.trim().split(" ");
  return { permission, method, path: `/api/admin${path}` };
});

export const ADDRESSES = [
  ...under("apis:read", `
    GET /api-access/{client}/apis
    GET /api-access/{client}/assignable-apis
    GET /apis
    GET /apis/{api}
    GET /apis/{api}/assignable-clients
    GET /apis/{api}/clients`),
  ...under("apis:write", `
    POST /apis
    DELETE /apis/{api}
    PATCH /apis/{api}
    PUT /apis/{api}
    PUT /apis/{api}/cimd-access
    DELETE /apis/{api}/clients/{client}
    PUT /apis/{api}/clients/{client}
    PUT /apis/{api}/permissions`),
  ...under("config:read", `
    GET /application-assets/default-profile-picture
    GET /application-configuration
    GET /warnings`),
  ...under("config:write", `
    DELETE /application-assets/background
    PUT /application-assets/background
    DELETE /application-assets/default-profile-picture
    PUT /application-assets/default-profile-picture
    PUT /application-assets/email
    PUT /application-assets/favicon
    DELETE /application-assets/font
    PUT /application-assets/font
    DELETE /application-assets/logo
    PUT /application-assets/logo
    PATCH /application-configuration
    PUT /application-configuration
    POST /application-configuration/sync-ldap
    POST /application-configuration/test-email`),
  ...under("claim-mapping-policies:read", `
    GET /claim-mapping-policies
    GET /claim-mapping-policies/{policy}
    GET /claim-mapping-policies/{policy}/assignable-clients
    GET /claim-mapping-policies/{policy}/clients
    POST /claim-mapping-policies/preview
    GET /custom-scopes
    GET /custom-scopes/keys`),
  ...under("claim-mapping-policies:write", `
    POST /claim-mapping-policies
    DELETE /claim-mapping-policies/{policy}
    PATCH /claim-mapping-policies/{policy}
    PUT /claim-mapping-policies/{policy}
    DELETE /claim-mapping-policies/{policy}/clients/{client}
    POST /claim-mapping-policies/{policy}/clients/{client}
    POST /custom-scopes
    DELETE /custom-scopes/{policy}
    PATCH /custom-scopes/{policy}
    PUT /custom-scopes/{policy}`),
  ...under("clients:read", `
    GET /clients
    GET /clients/{client}
    GET /clients/{client}/scim-service-provider
    GET /clients/{client}/secrets
    GET /logo-presets`),
  ...under("clients:write", `
    POST /clients
    DELETE /clients/{client}
    PATCH /clients/{client}
    PUT /clients/{client}
    PUT /clients/{client}/allowed-user-groups
    DELETE /clients/{client}/logo
    POST /clients/{client}/logo
    POST /clients/{client}/refresh
    POST /clients/{client}/secrets
    DELETE /clients/{client}/secrets/{secret}
    POST /scim/service-provider
    DELETE /scim/service-provider/{api}
    PATCH /scim/service-provider/{api}
    PUT /scim/service-provider/{api}
    POST /scim/service-provider/{api}/sync`),
  ...under("users:invite", `
    GET /signup-tokens
    POST /signup-tokens
    DELETE /signup-tokens/{api}`),
  ...under("audit-logs:read", `
    GET /audit-logs
    GET /audit-logs/filters/client-names
    GET /audit-logs/filters/users`),
  ...under("users:read", `
    GET /clients/{client}/preview/{person}
    GET /custom-claims/suggestions
    GET /users
    GET /users/{person}
    GET /users/{person}/authorized-clients
    GET /users/{person}/groups
    GET /users/{person}/sessions
    GET /users/{person}/webauthn-credentials`),
  ...under("users:login-codes", `
    POST /users/{person}/one-time-access-email
    POST /users/{person}/one-time-access-token`),
  ...under("users:write", `
    PUT /custom-claims/user/{person}
    POST /users
    PATCH /users/{person}
    PUT /users/{person}
    DELETE /users/{person}/profile-picture
    PUT /users/{person}/profile-picture
    DELETE /users/{person}/sessions
    DELETE /users/{person}/sessions/{api}
    PUT /users/{person}/user-groups
    DELETE /users/{person}/webauthn-credentials/{api}
    DELETE /users/{person}`),
  ...under("groups:read", `
    GET /user-groups
    GET /user-groups/{group}`),
  ...under("groups:write", `
    PUT /custom-claims/user-group/{group}
    POST /user-groups
    PATCH /user-groups/{group}
    PUT /user-groups/{group}
    PUT /user-groups/{group}/allowed-clients
    PUT /user-groups/{group}/users
    DELETE /user-groups/{group}`),
];

/** The door for assistants, whose tools need the permission of the address each one does. */
export const ASSISTANTS = "/api/admin/mcp";

/** The path of `address` with the names of `values` in place. */
export function fill(address, values) {
  return address.path.replace(/\{([a-z]+)\}/g, (whole, name) => encodeURIComponent(values[name]));
}
