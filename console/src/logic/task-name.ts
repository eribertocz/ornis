/** The name of a task inside a sentence, `{task}` of `texts.md`. */

import type { Texts } from "./texts";

const NAMES = {
  backup: "console.task.backup",
  devices: "console.task.exposure",
  service_start: "console.task.restart",
  uninstall: "console.task.uninstall",
} as const;

/** The name; a general one for a kind of a later version. */
export function taskName(kind: string, texts: Texts): string {
  const known = Object.entries(NAMES).find(([one]) => one === kind);
  return texts.say(known?.[1] ?? "console.task.other");
}
