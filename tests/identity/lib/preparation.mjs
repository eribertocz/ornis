// The preparation of IDP-4.4 against the real provider: the groups with their scopes (ACS-1.8,
// ACS-1.9), the interface of an invented Accipiter, the clients of IDP-7.1 and the client
// `ornis-administration` (IDP-4.8).

import assert from "node:assert/strict";
import { CONSOLE_HOST } from "./authority.mjs";
import { freePort } from "./ports.mjs";
import { Receiver } from "./receiver.mjs";
import { secret } from "./evidence.mjs";
import { Site } from "./site.mjs";

/** The scopes of each group (ACS-1.4, ACS-1.9). */
const READER = ["accipiter:discover", "accipiter:query", "accipiter:export"];
const AUTHOR = [...READER, "accipiter:background"];
const ADMINISTRATOR = [...AUTHOR, "accipiter:operate", "accipiter:admin"];
export const GROUPS = {
  "ornis-reader": READER,
  "ornis-author": AUTHOR,
  "ornis-administrator": ADMINISTRATOR,
  "ornis-auditor": ["accipiter:discover", "accipiter:audit"],
  "ornis-reader-auditor": [...READER, "accipiter:audit"],
  "ornis-author-auditor": [...AUTHOR, "accipiter:audit"],
  "ornis-administrator-auditor": [...ADMINISTRATOR, "accipiter:audit"],
};

export const ACCIPITER = "https://accipiter.ornis.test";
export const ACCIPITER_SCOPES = [...new Set(Object.values(GROUPS).flat())];

/** The permissions of the client `ornis-administration` (IDP-4.8). */
export const ADMINISTRATION_SCOPES = ["users:read", "users:write", "users:login-codes", "groups:read", "audit-logs:read"];

/** The answer of a call that must have worked. */
export function done(answer, what) {
  assert.ok(answer.status >= 200 && answer.status < 300, `${what}: ${answer.status} ${answer.status === 0 ? answer.text : (answer.body?.error ?? answer.body?.detail ?? "")}`);
  return answer.body;
}

/** The first person, `ornis-setup`, which closes the page of the first administrator (IDP-4.10). */
export async function closeSetup(provider) {
  return done(await provider.prepare("POST", "/api/admin/users", { username: "ornis-setup", firstName: "ornis-setup", isAdmin: false, disabled: true }), "ornis-setup").id;
}

const mapping = (claimName, sourceType, target) => ({ claimName, sourceType, sourceValue: claimName, scope: ["openid"], accessToken: false, idToken: false, userInfo: false, [target]: true });

/** Everything that the preparation wrote. */
export class Installation {
  constructor(provider) {
    this.provider = provider;
    this.groups = {};
    this.clients = {};
  }

  /** Prepare a running provider that has no person. */
  static async prepare(provider) {
    const installation = new Installation(provider);
    installation.setupPerson = await closeSetup(provider);
    for (const [name, scopes] of Object.entries(GROUPS)) {
      const group = done(await provider.prepare("POST", "/api/admin/user-groups", { name, friendlyName: name }), name);
      done(await provider.prepare("PUT", `/api/admin/custom-claims/user-group/${group.id}`, [{ key: "ornis_scopes", value: scopes.join(" ") }]), "the claim of a group");
      installation.groups[name] = group.id;
    }
    await installation.#interfaces();
    const claimMappings = [mapping("groups", "user_field", "idToken"), mapping("ornis_scopes", "custom_claim", "accessToken")];
    installation.policy = done(await provider.prepare("POST", "/api/admin/claim-mapping-policies", { name: "ornis", claimMappings }), "the policy").id;
    installation.receiver = new Receiver(provider.authority, await freePort());
    await installation.receiver.open();
    installation.site = new Site(provider.authority, await freePort());
    await installation.site.open();
    await installation.addClient("ceyx", { backchannelLogoutURL: installation.receiver.address });
    await installation.addClient("ornis-console", { host: CONSOLE_HOST, module: false });
    await installation.#administration();
    return installation;
  }

  async #interfaces() {
    const { provider } = this;
    const listed = done(await provider.prepare("GET", "/api/admin/apis"), "the interfaces").data;
    this.ownInterface = listed.find((entry) => entry.resource === `${provider.origin}/api`);
    const made = done(await provider.prepare("POST", "/api/admin/apis", { name: "Accipiter", resource: ACCIPITER }), "the interface of Accipiter");
    const permissions = ACCIPITER_SCOPES.map((key) => ({ key, name: key }));
    this.accipiter = done(await provider.prepare("PUT", `/api/admin/apis/${made.id}/permissions`, { permissions }), "the permissions of Accipiter");
  }

  async #administration() {
    const { provider } = this;
    const made = done(await provider.prepare("POST", "/api/admin/clients", { id: "ornis-administration", name: "ornis-administration", callbackURLs: [], isPublic: false, pkceEnabled: true, deviceCodeEnabled: false, isGroupRestricted: true, accessTokenDurationMinutes: 5 }), "the client ornis-administration");
    this.administrationSecret = secret(made.createdSecret.secret);
    this.administrationSecretId = made.createdSecret.id;
    const clientPermissionIds = this.ownInterface.permissions.filter((entry) => ADMINISTRATION_SCOPES.includes(entry.key)).map((entry) => entry.id);
    done(await provider.prepare("PUT", `/api/admin/apis/${this.ownInterface.id}/clients/ornis-administration`, { userDelegatedAccess: false, clientAccess: true, userDelegatedPermissionIds: [], clientPermissionIds }), "the access of ornis-administration");
  }

  /** Add the client of a module, with the values of IDP-7.4, that only `groups` may use. */
  async addClient(id, { host = `${id}.${CONSOLE_HOST}`, module = true, groups = Object.keys(GROUPS), scopes = ACCIPITER_SCOPES, ...fields } = {}) {
    const { provider } = this;
    const origin = `https://${host}:${this.site.port}`;
    const redirect = `${origin}/signin/return`;
    const client = { id, name: id, callbackURLs: [redirect], logoutCallbackURLs: [`${origin}/`], isPublic: true, pkceEnabled: true, skipConsent: true, deviceCodeEnabled: false, isGroupRestricted: true, accessTokenDurationMinutes: 5, claimMappingPolicyId: this.policy, ...fields };
    const made = done(await provider.prepare("POST", "/api/admin/clients", client), id);
    done(await provider.prepare("PUT", `/api/admin/clients/${id}/allowed-user-groups`, { userGroupIds: groups.map((name) => this.groups[name]) }), "the groups of a client");
    if (module) {
      const userDelegatedPermissionIds = this.accipiter.permissions.filter((entry) => scopes.includes(entry.key)).map((entry) => entry.id);
      done(await provider.prepare("PUT", `/api/admin/apis/${this.accipiter.id}/clients/${id}`, { userDelegatedAccess: true, clientAccess: false, userDelegatedPermissionIds, clientPermissionIds: [] }), "the access of a client");
    }
    this.clients[id] = { id, origin, redirect, secret: secret(made.createdSecret?.secret) };
    return this.clients[id];
  }

  /** End the preparation: from here only the client `ornis-administration` changes the provider. */
  async finish() {
    await this.provider.stop();
    await this.provider.start();
  }

  /** The answer to a request of a token of `ornis-administration` for `scope`. */
  askToken(scope = ADMINISTRATION_SCOPES.join(" "), fields = {}) {
    return this.provider.form("/api/oidc/token", { grant_type: "client_credentials", client_id: "ornis-administration", client_secret: this.administrationSecret, resource: `${this.provider.origin}/api`, scope, ...fields });
  }

  /** One call of `ornis` after the preparation, as its client (IDP-4.8). */
  async ornis(method, path, body, from) {
    if (!this.token || this.token.until < Date.now()) {
      const answer = done(await this.askToken(), "the token of ornis-administration");
      this.token = { value: secret(answer.access_token), until: Date.now() + 200000 };
    }
    return this.provider.call(method, path, { body, from, headers: { authorization: `Bearer ${this.token.value}` } });
  }

  /** Create a person in `group`, as an invitation does. */
  async createPerson(username, group) {
    const userGroupIds = group ? [this.groups[group]] : [];
    const made = done(await this.ornis("POST", "/api/admin/users", { username, firstName: username, isAdmin: false, userGroupIds }), "a person");
    done(await this.ornis("PUT", `/api/admin/users/${made.id}/user-groups`, { userGroupIds }), "the group of a person");
    return made.id;
  }

  /** A login code of `seconds` for the person `id`. */
  async loginCode(id, seconds = 300) {
    return secret(done(await this.ornis("POST", `/api/admin/users/${id}/one-time-access-token`, { ttl: seconds }), "a login code").token);
  }

  /** Put the person `id` in `group` and in no other. */
  async move(id, group) {
    return done(await this.ornis("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: group ? [this.groups[group]] : [] }), "a change of group");
  }

  /** Stop everything and delete what is left. */
  async remove() {
    await this.receiver?.close();
    await this.site?.close();
    await this.provider.remove();
  }
}
