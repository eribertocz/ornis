/** The addresses of the console, and what each names. */

/** The pages of the console that this version draws. */
export type Page =
  | { readonly name: "home" }
  | { readonly name: "services" }
  | { readonly name: "address" }
  | { readonly name: "devices" }
  | { readonly name: "backups" }
  | { readonly name: "record" }
  | { readonly name: "versions" }
  | { readonly name: "other" }
  | { readonly name: "report" }
  | { readonly name: "guide" }
  | { readonly name: "names" }
  | { readonly name: "namesComputer" }
  | { readonly name: "namesRouter" }
  | { readonly name: "backupSettings" }
  | { readonly name: "checkCode" }
  | { readonly name: "seals" }
  | { readonly name: "restore" }
  | { readonly name: "keys" }
  | { readonly name: "recoveryKey" }
  | { readonly name: "pause" }
  | { readonly name: "people" }
  | { readonly name: "invite" }
  | { readonly name: "passkey" }
  | { readonly name: "person"; readonly person: string }
  | { readonly name: "invitation"; readonly person: string }
  | { readonly name: "task"; readonly task: string }
  | { readonly name: "absent" };

/**
 * Every address that a screen of the sketch leads to. `available.ts` says which have a page in this
 * version; any other address answers the page `absent`, with its way back.
 */
export const PATHS = {
  home: "/",
  services: "/services",
  address: "/address",
  devices: "/address/devices",
  guide: "/address/guide",
  names: "/address/names",
  namesComputer: "/address/names/computer",
  namesRouter: "/address/names/router",
  backups: "/backups",
  backupSettings: "/backups/settings",
  checkCode: "/backups/check-code",
  seals: "/backups/seals",
  restore: "/restore",
  record: "/record",
  versions: "/versions",
  other: "/other-tasks",
  report: "/other-tasks/report",
  keys: "/keys",
  recoveryKey: "/keys/recovery",
  pause: "/pause",
  people: "/people",
  invite: "/people/invite",
  passkey: "/account/passkey",
} as const;

/** An address of the console. */
export type Path = (typeof PATHS)[keyof typeof PATHS] | `/tasks/${string}` | `/people/${string}`;

const DRAWN = [
  "home", "services", "address", "devices", "guide", "names", "namesComputer", "namesRouter", "backups", "backupSettings", "checkCode", "seals", "restore", "record",
  "versions", "other", "report", "keys", "recoveryKey", "pause", "people", "invite", "passkey",
] as const;
const TASK = /^\/tasks\/([0-9a-f]{32})$/;
/** The page of a person, and that of the link just made for it. An identifier is no secret; the link is in no address. */
const PERSON = /^\/people\/([A-Za-z0-9-]{1,64})(\/invitation)?$/;

/** Which pages exist in this version (ADM-2.5). */
export class Pages {
  constructor(private readonly available: readonly string[]) {}

  /** Whether a button, a row or a link to this address may be shown. */
  has(path: Path): boolean {
    return TASK.test(path) || this.available.includes(path) || (PERSON.test(path) && this.available.includes(PATHS.people));
  }
}

/** The address of a task. */
export const taskPath = (task: string): Path => `/tasks/${task}`;

/** The address of a person. */
export const personPath = (person: string): Path => `/people/${person}`;

/** The address of the page of the link just made for a person. */
export const invitationPath = (person: string): Path => `/people/${person}/invitation`;

/** The page of an address. An address that is not of the console is `absent`, never an error. */
export function pageOf(path: string): Page {
  const plain = path.length > 1 ? path.replace(/\/$/, "") : path;
  const name = DRAWN.find((candidate) => PATHS[candidate] === plain);
  if (name !== undefined) return { name };
  const task = TASK.exec(plain)?.[1];
  if (task !== undefined) return { name: "task", task };
  const [, person, link] = PERSON.exec(plain) ?? [];
  if (person === undefined) return { name: "absent" };
  return { name: link === undefined ? "person" : "invitation", person };
}

/** The address of the page where a notice is solved (NTC-1.3), by its place of `texts.md`. */
export function pathOfPlace(place: string): Path {
  switch (place) {
    case "backups":
    case "people":
    case "address":
    case "names":
    case "versions":
    case "record":
    case "seals":
      return PATHS[place];
    case "devices":
      return PATHS.address;
    case "account":
      return PATHS.passkey;
    default:
      return PATHS.services;
  }
}
