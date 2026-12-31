/** What the pages of the internal keys and of the recovery key say (SEC-5, BKP-2.5, BKP-2.11). */

import type { CheckCode, Folder, Keys } from "../../generated/interface";
import type { IconName } from "../../generated/icons";
import { fingerprintGroups } from "./address";
import { folderName } from "./backups";
import { ask, command, type Action, type Command, type Give } from "./command";
import { questionBefore } from "./dialogs";
import { PATHS } from "./pages";
import { isKey } from "./sheet";
import type { Texts } from "./texts";
import { dayOf } from "./time";

/** What will happen, with its icon. */
export interface Effect {
  readonly icon: IconName;
  readonly title: string;
  readonly hint: string;
}

/** A new check code whose sheet a person has to keep (BKP-2.6). */
export interface NewCodeView {
  readonly groups: readonly string[];
  readonly day: string;
  readonly keep: Action;
  readonly still: readonly string[];
}

/** What "Rotate keys" says before it begins. */
export function keysEffects(keys: Keys, texts: Texts): readonly Effect[] {
  const { minutes } = keys;
  const hint = texts.say("keys.stops-hint");
  return [
    { icon: "clock", title: minutes === null ? texts.say("keys.stops-unknown") : texts.say("keys.stops", { minutes }), hint },
    { icon: "log-in", title: texts.say("keys.sign-in"), hint: texts.say("keys.sign-in-hint") },
    { icon: "file-text", title: texts.say("keys.print"), hint: texts.say("keys.print-hint") },
  ];
}

/** The rotation of every key, or also of the certificate of the devices; `typed`, the recovery key in use. */
export function rotateCommand(keys: Keys, typed: string, withRoot: boolean, texts: Texts): Command {
  const body = { recovery: keys.needs_sheet ? typed : null, with_root: withRoot };
  const give: Give = { do: "give", order: "rotateKeys", body };
  const stops = keys.minutes === null ? texts.say("restore.pause-unknown") : texts.say("keys.dialog", { minutes: keys.minutes });
  if (!withRoot) return ask(questionBefore({ title: texts.say("keys.dialog-title"), effects: [stops], go: texts.say("keys.go"), give, confirms: true }, texts));
  const effects = [texts.say("keys.root-effect"), texts.say("keys.root-only"), stops];
  return ask(questionBefore({ title: texts.say("keys.root-title"), effects, go: texts.say("keys.root-go"), give, confirms: true, danger: true }, texts));
}

/** Why the key typed cannot be the one in use; empty when it can. */
export const keyProblem = (typed: string, texts: Texts): string => (isKey(typed) ? "" : texts.say("restore.key-wrong"));

/** The new check code, until a person says that its sheet is kept; null when there is none. */
export function newCodeView(keys: Keys, texts: Texts): NewCodeView | null {
  if (keys.new_code === null) return null;
  const { fingerprint, since } = keys.new_code;
  const keep: Give = { do: "give", order: "keepCheckCode", body: { fingerprint }, after: { to: PATHS.other, say: texts.say("progress.done") } };
  return {
    groups: fingerprintGroups(fingerprint),
    day: dayOf(since),
    keep: command(texts.say("keys.kept"), keep, "primary"),
    still: keys.still.map((one) => texts.say(`keys.still.${one}`)),
  };
}

/** The order for a new recovery key, asked first; `typed` is null when an administrator of the computer allowed it. */
export function newKeyCommand(keys: Keys, typed: string | null, texts: Texts): Command {
  const give: Give = { do: "give", order: "makeRecoveryKey", body: { recovery: typed } };
  const devices = typed === null && keys.lost.new_authority ? [texts.say("recovery-key.lost.devices")] : [];
  const effects = [texts.say("recovery-key.dialog"), ...devices];
  return ask(questionBefore({ title: texts.say("recovery-key.dialog-title"), effects, go: texts.say("recovery-key.create"), give, confirms: true }, texts));
}

/** The step on the computer of Ornis, for who lost the key (BKP-2.11). */
export const lostStep = ({ lost }: Keys, texts: Texts): string => texts.say(`recovery-key.lost.${lost.system}`, { command: lost.command });

/** The word once the new key is in force; it names the folders whose backups open with the earlier one (BKP-2.5). */
export function changedWord(earlier: readonly Folder[], texts: Texts): string {
  const changed = texts.say("recovery-key.changed");
  if (earlier.length === 0) return changed;
  const folders = earlier.map((folder) => folderName(folder, texts)).join(", ");
  return `${changed} ${texts.say("recovery-key.earlier-folders", { folders })}`;
}

/** The check code as the sheet shows it. */
export const codeView = ({ fingerprint, since }: CheckCode): { readonly groups: readonly string[]; readonly day: string } => ({
  groups: fingerprintGroups(fingerprint),
  day: dayOf(since),
});
