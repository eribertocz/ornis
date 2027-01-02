/** What the pages of a restore say: the file and its sheet, the effect, the undo and the outcome (BKP-5). */

import type { CheckedFile, Restore, RestoreFile, RestoreOutcome, RestoreUndo } from "../../generated/interface";
import type { Fact } from "./address";
import { ask, command, lead, type Action, type Command, type Give } from "./command";
import { questionBefore } from "./dialogs";
import { PATHS } from "./pages";
import { problemView, type ProblemView } from "./problem";
import { shown } from "./shown";
import { isCheckCode, isKey } from "./sheet";
import { isTextKey, type Texts } from "./texts";
import { fullMoment, type Present } from "./time";

/** The steps that a person sees of the whole restore. */
export const FLOW = ["file", "confirm", "people", "ready"] as const;
export type FlowStep = (typeof FLOW)[number];

/** A step of the rail. */
export interface RailStep {
  readonly key: FlowStep;
  readonly title: string;
  readonly state: "done" | "now" | "todo";
  readonly word: string;
}

/** How far the restore is; `all`, whether nothing is left. */
export function railSteps(now: FlowStep, all: boolean, texts: Texts): readonly RailStep[] {
  const at = FLOW.indexOf(now);
  return FLOW.map((key, index) => {
    const state = all || index < at ? "done" : index === at ? "now" : "todo";
    return { key, title: texts.say(`restore.step.${key}`), state, word: texts.say(`restore.step.${state}`) };
  });
}

/** A file, before anything of it is known but its name, its size and its place. */
export interface FileView {
  readonly key: string;
  readonly file: string;
  readonly detail: string;
}

/** What is said of a file before anything is asked. */
export function fileView({ folder, file, kind, at, bytes }: RestoreFile, zone: string, texts: Texts): FileView {
  const values = { size: texts.size(bytes), moment: fullMoment(at, zone, texts) };
  return { key: `${folder}/${file}`, file, detail: texts.say(kind === "archive" ? "restore.file-of-archive" : "restore.file-of", values) };
}

/** The backups, and apart what a restore kept before it began, each with the newest first as they came (BKP-5.1). */
export const offered = (files: readonly RestoreFile[]): readonly (readonly RestoreFile[])[] =>
  (["backup", "archive"] as const).map((kind) => files.filter((file) => file.kind === kind)).filter((group) => group.length > 0);

/** A folder where `ornis` always sees the backups, as the computer of the folder `known` writes it: always the same, whatever was typed. */
export const copiesFolder = (known: string): string => (known.startsWith("/") ? "/srv/ornis-copies" : "C:\\ornis-copies");

/** The one that is already chosen: the latest backup, and without one the latest archive. */
export const latest = (files: readonly RestoreFile[]): RestoreFile | null => offered(files)[0]?.[0] ?? null;

/** What a person typed of the sheet, and what is wrong in it. */
export const sheetProblems = (key: string, code: string, texts: Texts): { readonly key: string; readonly code: string } => ({
  key: isKey(key) ? "" : texts.say("restore.key-wrong"),
  code: isCheckCode(code) ? "" : texts.say("restore.code-wrong"),
});

/** The order to read a file whole. */
export const checkCommand = ({ folder, file }: RestoreFile, recovery: string, code: string): Give => ({
  do: "give",
  order: "checkBackupFile",
  body: { folder, file, recovery, check_code: code },
});

/** The effect of the restore, before the last question (BKP-5.2, EXP-2.3). */
export interface EffectView {
  readonly facts: readonly Fact[];
  readonly pause: string;
  readonly over: boolean;
  readonly go: Action;
}

const pauseOf = (minutes: number | null, texts: Texts): string =>
  minutes === null ? texts.say("restore.pause-unknown") : texts.say("restore.pause", { minutes });

/** What the page says once the file was read; null until then. */
export function effectView({ found, file }: CheckedFile, present: Present, texts: Texts): EffectView | null {
  if (found === null) return null;
  const fact = (name: string, value: string): Fact => ({ name, value, tone: "plain" });
  const address = found.same_address ? texts.say("restore.address-same", { address: found.address }) : found.address;
  return {
    facts: [
      fact(texts.say("restore.moment"), fullMoment(found.at, present.clock.zone, texts)),
      fact(texts.say("restore.version"), texts.say("home.versions-hint", { version: found.version })),
      fact(texts.say("restore.address"), address),
      ...(found.same_address ? [fact(texts.say("restore.passkeys"), texts.say("restore.passkeys-same"))] : []),
    ],
    pause: pauseOf(found.minutes, texts),
    over: found.over,
    go: command(texts.say("restore.go"), { do: "give", order: "startRestore", body: { file: file.file, without: null } }, "primary"),
  };
}

/** Why the file cannot be restored; null when it can. */
export const refusal = (checked: CheckedFile | null, texts: Texts): ProblemView | null =>
  checked?.state === "refused" ? problemView(checked.problem, null, texts) : null;

/** The name of a part of an installation, as a person knows it (BKP-5.11, BKP-5.13). */
export function partName(part: string, texts: Texts): string {
  const key = `restore.part.${part}`;
  // A module has its own name: `ceyx` is Ceyx.
  return isTextKey(key) ? texts.say(key) : shown(part.charAt(0).toUpperCase() + part.slice(1));
}

/** The question before a restore or an undo that keeps everything but `part`, which nobody can read (BKP-5.13). */
function askWithout(part: string, give: Give, texts: Texts): Command {
  const effects = [texts.say("restore.partial-question", { item: partName(part, texts) })];
  return ask(questionBefore({ title: texts.say("restore.partial-title"), effects, go: texts.say("restore.partial-go"), give, confirms: true, danger: true }, texts));
}

/** The way to go on without a part that nobody can read, only after a try of `kind` stopped because of it (BKP-5.13). */
export function partialCommand({ unreadable, checked, undo }: Restore, kind: string, texts: Texts): Action | null {
  if (unreadable === null) return null;
  const label = texts.say("restore.partial-go");
  if (kind === "restore_undo") {
    if (undo === null) return null;
    // The sheet was typed on that page, and is nowhere else.
    return undo.needs_sheet ? lead(texts.say("restore.undo"), PATHS.restore) : command(label, undoWithout(unreadable, null, texts));
  }
  if (checked?.state !== "ready") return null;
  return command(label, askWithout(unreadable, { do: "give", order: "startRestore", body: { file: checked.file.file, without: unreadable } }, texts));
}

/** The undo of the last restore (BKP-5.5). */
export interface UndoView {
  readonly hint: string;
  readonly file: string;
  readonly needsSheet: boolean;
  readonly remove: Action;
}

/** What is said of the undo. */
export function undoView(undo: RestoreUndo, present: Present, texts: Texts): UndoView {
  const asked = {
    title: texts.say("restore.archive-delete-title"),
    effects: [texts.say("restore.archive-delete-effect")],
    go: texts.say("restore.archive-delete"),
    give: { do: "give", order: "deleteArchive", after: { say: texts.say("restore.archive-deleted") } },
    confirms: true,
    danger: true,
  } as const;
  return {
    hint: texts.say("restore.undo-hint", { moment: fullMoment(undo.at, present.clock.zone, texts) }),
    file: undo.file,
    needsSheet: undo.needs_sheet,
    remove: command(texts.say("restore.archive-delete"), ask(questionBefore(asked, texts)), "ghost"),
  };
}

/** What a person typed of the sheet of then, when it is asked. */
export type TypedSheet = { readonly key: string; readonly code: string } | null;

const undoOrder = (sheet: TypedSheet, without: string | null): Give => ({
  do: "give",
  order: "undoRestore",
  body: { recovery: sheet?.key ?? null, check_code: sheet?.code ?? null, without },
});

/** The question before an undo that leaves `part` out. */
export const undoWithout = (part: string, sheet: TypedSheet, texts: Texts): Command => askWithout(part, undoOrder(sheet, part), texts);

/** The question before the undo: what is lost, and the pause. */
export function undoCommand(undo: RestoreUndo, sheet: TypedSheet, present: Present, texts: Texts): Command {
  const effects = [texts.say("return.restore", { time: fullMoment(undo.at, present.clock.zone, texts), new: undo.version }), pauseOf(undo.minutes, texts)];
  return ask(questionBefore({ title: texts.say("restore.undo-title"), effects, go: texts.say("restore.undo"), give: undoOrder(sheet, null), confirms: true, danger: true }, texts));
}

/** How a restore ended (BKP-5.11 to BKP-5.13). */
export interface OutcomeView {
  readonly address: string;
  /** Where what was here before is kept, or that a part of it could not be. */
  readonly kept: string;
  readonly partial: boolean;
  readonly notGiven: readonly string[];
  readonly fromBackup: readonly string[];
}

/** What the outcome names. */
export function outcomeView(outcome: RestoreOutcome, texts: Texts): OutcomeView {
  const { archive, partial } = outcome;
  return {
    address: outcome.address,
    kept: archive === null ? "" : texts.say(partial ? "restore.partial-kept" : "restore.archive-kept", { file: archive }),
    partial,
    notGiven: outcome.not_given.map((name) => shown(name)),
    fromBackup: outcome.from_backup.map((part) => partName(part, texts)),
  };
}
