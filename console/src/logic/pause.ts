/** What the page of the pause says before it begins (PRC-3.2). */

import type { Installation } from "../../generated/interface";
import { command, type Action } from "./command";
import type { Effect } from "./keys";
import { PATHS } from "./pages";
import type { Texts } from "./texts";
import { hourOf } from "./time";

/** What stops, what goes on and how to come back. */
export function pauseEffects({ backups }: Installation, texts: Texts): readonly Effect[] {
  const nightly = backups.next === null ? "" : texts.say("pause.backups-hint", { time: hourOf(backups.next) });
  return [
    { icon: "users", title: texts.say("pause.notice"), hint: texts.say("pause.notice-hint") },
    { icon: "database-backup", title: texts.say("pause.backups"), hint: nightly },
    { icon: "house", title: texts.say("pause.console"), hint: texts.say("pause.console-hint") },
  ];
}

/** "Pause now", which goes to the first screen: the pause heads it. */
export const pauseNow = (texts: Texts): Action =>
  command(texts.say("pause.go"), { do: "give", order: "pauseOrnis", after: { to: PATHS.home } }, "primary");
