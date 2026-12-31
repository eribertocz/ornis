/** The roles as a person reads them (ACS-1.1). */

import type { Role } from "../../generated/interface";
import type { Fact } from "./address";
import { shown } from "./shown";
import { isTextKey, type Texts } from "./texts";

/** Who has a role, with or without that of auditor. */
export interface HasRole {
  readonly role: Role;
  readonly auditor: boolean;
}

/** The name of a role; that of a later version is shown as it is. */
export function roleName(role: string | undefined, texts: Texts): string {
  const key = `role.${role ?? ""}`;
  return isTextKey(key) ? texts.say(key) : shown(role ?? "");
}

/** `Reader · Auditor`. */
export function roleOf({ role, auditor }: HasRole, texts: Texts): string {
  const both = auditor && role !== "auditor";
  return both ? `${roleName(role, texts)} · ${roleName("auditor", texts)}` : roleName(role, texts);
}

/** What a role may do. */
export const mayOf = (role: Role, texts: Texts): string => texts.say(`people.may.${role}`);

/** What each role may do, from the least. */
export function rolesTable(texts: Texts): readonly Fact[] {
  const roles = ["reader", "author", "administrator", "auditor"] as const;
  return roles.map((role) => ({ name: roleName(role, texts), value: mayOf(role, texts), tone: "plain" }));
}
