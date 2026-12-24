/** The name of a task inside a sentence, `{task}` of `texts.md`. */

import type { Texts } from "./texts";

const NAMED = ["backup", "devices", "service_start", "uninstall"] as const;

/** The name; a general one for a kind of a later version. */
export function taskName(kind: string, texts: Texts): string {
  return texts.say(`task.name.${NAMED.find((one) => one === kind) ?? "other"}`);
}
