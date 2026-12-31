/** What the pages of the folder of the backups and of the seals say (BKP-1.8, BKP-4). */

import type { BackupSettings, FolderChoice, SealChange, SealSettings } from "../../generated/interface";
import type { Fact } from "./address";
import { folderName } from "./backups";
import { ask, type Command, type Give } from "./command";
import { questionBefore } from "./dialogs";
import { doneWord } from "./orders";
import { PATHS } from "./pages";
import type { Texts } from "./texts";
import { fullMoment, type Present } from "./time";

/** The value of the choice of a folder that is typed. */
export const OTHER = "";
const DAILY = [7, 14, 31];
const WEEKLY = [0, 4, 12, 52];

/** A choice of a list. */
export interface ChoiceView {
  readonly value: string;
  readonly title: string;
  readonly hint: string;
  readonly recommended?: boolean;
}

/** What the person has chosen on the page. */
export interface Chosen {
  readonly folder: string;
  readonly daily: number;
  readonly weekly: number;
}

function folderTitle({ folder, kind }: FolderChoice, texts: Texts): string {
  if (kind === "system") return texts.say("folder.system", { place: folder.place });
  return kind === "disk" ? texts.say("folder.disk", { folder: folderName(folder, texts) }) : folderName(folder, texts);
}

function folderChoice(choice: FolderChoice, inUse: string, texts: Texts): ChoiceView {
  const free = choice.free_bytes === null ? texts.say("folder.absent-now") : texts.say("folder.free", { size: texts.size(choice.free_bytes) });
  const risk = choice.kind === "system" ? texts.say("folder.system-risk", { free }) : free;
  return { value: choice.path, title: folderTitle(choice, texts), hint: choice.path === inUse ? texts.say("folder.in-use", { free: risk }) : risk };
}

/** The place of a folder that is typed, after those that are there. */
const typedFolder = (texts: Texts): ChoiceView => ({ value: OTHER, title: texts.say("folder.other"), hint: texts.say("folder.other-hint") });

/** The folders to choose from: the one in use first. */
export const folderChoices = (settings: BackupSettings, texts: Texts): readonly ChoiceView[] => [
  ...settings.folders.map((choice) => folderChoice(choice, settings.in_use, texts)),
  typedFolder(texts),
];

/** The numbers to choose from, with the one in use wherever it falls. */
const numbers = (known: readonly number[], inUse: number): readonly number[] => [...new Set([...known, inUse])].sort((one, other) => one - other);

/** How many daily and weekly backups may be chosen. */
export const amounts = ({ keep }: BackupSettings): { readonly daily: readonly number[]; readonly weekly: readonly number[] } => ({
  daily: numbers(DAILY, keep.daily),
  weekly: numbers(WEEKLY, keep.weekly),
});

/** The room that they need, by the size of the last good one (BKP-1.8). */
export function roomOf(settings: BackupSettings, chosen: Chosen, texts: Texts): string {
  if (settings.backup_bytes === null) return "";
  return texts.say("keep.room", { size: texts.size((chosen.daily + chosen.weekly) * settings.backup_bytes) });
}

/** The folders of before, which keep their backups. */
export const earlierFolders = (settings: BackupSettings, texts: Texts): readonly string[] =>
  settings.earlier.map((folder) => texts.say("backups.earlier-folder", { folder: folderName(folder, texts) }));

/** Whether nothing is another than it was. */
export const isSame = ({ in_use: inUse, keep }: BackupSettings, { folder, daily, weekly }: Chosen): boolean =>
  folder === inUse && daily === keep.daily && weekly === keep.weekly;

/** Whether fewer are kept: only then `ornis` says how many it will delete. */
export const isFewer = ({ keep }: BackupSettings, { daily, weekly }: Chosen): boolean => daily < keep.daily || weekly < keep.weekly;

/** The order that saves the change; `deleted`, how many the next good backup deletes. */
export function changeCommand(settings: BackupSettings, chosen: Chosen, deleted: number, texts: Texts): Command {
  const another = chosen.folder !== settings.in_use;
  const parameters: Readonly<Record<string, string>> = another ? { folder: chosen.folder } : {};
  const say = doneWord({ operation: "changeBackupSettings", parameters }, texts);
  const give: Give = { do: "give", order: "changeBackupSettings", body: chosen, after: { to: PATHS.backups, say } };
  const fewer = isFewer(settings, chosen);
  const deletes = fewer ? [texts.say("keep.fewer-effect", { count: deleted })] : [];
  if (another) {
    const effects = [texts.say("keep.folder-effect"), ...deletes];
    return ask(questionBefore({ title: texts.say("keep.folder-title"), effects, go: texts.say("keep.folder-go"), give, confirms: true }, texts));
  }
  if (!fewer) return give;
  return ask(questionBefore({ title: texts.say("keep.fewer-title"), effects: deletes, go: texts.say("keep.fewer-go"), give, confirms: true, danger: true }, texts));
}

/** Where the seals may be kept. */
export const sealChoices = (texts: Texts): readonly ChoiceView[] => [
  { value: "services", title: texts.say("seals.services"), hint: texts.say("seals.services-hint"), recommended: true },
  { value: "folder", title: texts.say("seals.folder"), hint: texts.say("seals.folder-hint") },
  { value: "off", title: texts.say("console.seals.off"), hint: texts.say("seals.off-hint") },
];

/** The disks for the seals, and a folder that is typed. */
export const sealFolders = (settings: SealSettings, texts: Texts): readonly ChoiceView[] => [
  ...settings.folders.map((choice) => folderChoice(choice, settings.path ?? "", texts)),
  typedFolder(texts),
];

/** The state of the outside copy. */
export function sealFacts(settings: SealSettings, present: Present, texts: Texts): readonly Fact[] {
  const { choice, folder, last } = settings;
  const on = folder === null ? texts.say("seals.on") : texts.say("seals.in-folder", { folder: folderName(folder, texts) });
  const now: Fact = { name: texts.say("seals.now"), value: choice === "off" ? texts.say("console.seals.off") : on, tone: choice === "off" ? "plain" : "positive" };
  if (choice === "off") return [now];
  const stamped = last === null ? texts.say("seals.no-stamp") : fullMoment(last, present.clock.zone, texts);
  return [now, { name: texts.say("seals.last"), value: stamped, tone: "plain" }];
}

/** The order that saves where the seals are kept, asked first when the proof is lost. */
export function sealCommand(change: SealChange, texts: Texts): Command {
  const say = doneWord({ operation: "chooseSeals", parameters: { choice: change.choice } }, texts);
  const give: Give = { do: "give", order: "chooseSeals", body: change, after: { to: PATHS.backups, say } };
  if (change.choice === "services") return give;
  const off = change.choice === "off";
  return ask(questionBefore({
    title: texts.say(off ? "seals.off-title" : "seals.folder-title"),
    effects: [texts.say(off ? "seals.off-effect" : "seals.folder-effect")],
    go: texts.say(off ? "seals.off-go" : "app.save-change"),
    give,
    confirms: true,
    danger: off,
  }, texts));
}
