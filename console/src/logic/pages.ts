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
  assistant: "/address/assistant",
  backups: "/backups",
  backupSettings: "/backups/settings",
  seals: "/backups/seals",
  restore: "/restore",
  record: "/record",
  versions: "/versions",
  other: "/other-tasks",
  report: "/other-tasks/report",
  keys: "/keys",
  pause: "/pause",
  people: "/people",
  invite: "/people/invite",
  passkey: "/account/passkey",
} as const;

/** An address of the console. */
export type Path = (typeof PATHS)[keyof typeof PATHS] | `/tasks/${string}`;

const DRAWN = ["home", "services", "address", "devices", "backups", "record", "versions", "other", "report"] as const;
const TASK = /^\/tasks\/([0-9a-f]{32})$/;

/** Which pages exist in this version (ADM-2.5). */
export class Pages {
  constructor(private readonly available: readonly string[]) {}

  /** Whether a button, a row or a link to this address may be shown. */
  has(path: Path): boolean {
    return TASK.test(path) || this.available.includes(path);
  }
}

/** The address of a task. */
export const taskPath = (task: string): Path => `/tasks/${task}`;

/** The page of an address. An address that is not of the console is `absent`, never an error. */
export function pageOf(path: string): Page {
  const plain = path.length > 1 ? path.replace(/\/$/, "") : path;
  const name = DRAWN.find((candidate) => PATHS[candidate] === plain);
  if (name !== undefined) return { name };
  const task = TASK.exec(plain)?.[1];
  return task === undefined ? { name: "absent" } : { name: "task", task };
}

/** The address of the page where a notice is solved (NTC-1.3), by its place of `texts.md`. */
export function pathOfPlace(place: string): Path {
  switch (place) {
    case "backups":
    case "people":
    case "address":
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
