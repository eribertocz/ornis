/** What the page of the backups says (ADM-2.2, BKP-1, BKP-3, BKP-4). */

import type { Backup, BackupSummary, Backups, Folder, Seals } from "../../generated/interface";
import { command, type Action, type Weight } from "./command";
import type { Texts } from "./texts";
import { fullMoment, isTonight, plainMoment, since, upcoming, type Present } from "./time";

/** How many backups are seen before "See the other 5". */
export const FIRST_BACKUPS = 3;

/** A figure: its name, its value and its exact moment. */
export interface Figure {
  readonly name: string;
  readonly value: string;
  readonly detail: string;
  readonly tone: "plain" | "positive" | "negative";
}

/** The backup folder as a person knows it. */
export function folderName(folder: Folder, texts: Texts): string {
  return folder.label === null ? folder.place : texts.say("folder.labelled", { label: folder.label, place: folder.place });
}

/** "Back up now". A backup that pauses the platform is asked first, with its length (EXP-2.3). */
export function backUpNow(summary: BackupSummary, texts: Texts, weight: Weight): Action {
  const minutes = summary.pause_minutes;
  const given = minutes === null ? ({ do: "back-up" } as const) : ({ do: "ask-back-up", minutes } as const);
  return command(texts.say("backups.now"), given, weight);
}

/** The last good backup. */
export function lastBackup(summary: BackupSummary, present: Present, texts: Texts, name: string): Figure {
  if (summary.last !== null) {
    return { name, value: since(summary.last, present, texts), detail: fullMoment(summary.last, present.clock.zone, texts), tone: "plain" };
  }
  const tonight = summary.next !== null && isTonight(summary.next, present);
  return { name, value: texts.say("home.no-backup"), detail: tonight ? texts.say("home.first-tonight") : "", tone: "plain" };
}

/** The next backup. */
export function nextBackup(summary: BackupSummary, present: Present, texts: Texts, name: string): Figure {
  if (summary.next === null) return { name, value: texts.say("backups.test-never"), detail: "", tone: "plain" };
  return { name, value: upcoming(summary.next, present, texts), detail: fullMoment(summary.next, present.clock.zone, texts), tone: "plain" };
}

/** A backup of the list. */
export interface KeptBackup {
  readonly key: string;
  readonly when: string;
  readonly good: boolean;
  readonly detail: string;
}

function keptBackup(backup: Backup, texts: Texts): KeptBackup {
  const detail = backup.good ? texts.say("backups.good", { size: texts.size(backup.bytes) }) : texts.say("backups.bad");
  return { key: backup.at, when: plainMoment(backup.at), good: backup.good, detail };
}

function weeklyTest(backups: Backups, present: Present, texts: Texts): Figure {
  const { state, at } = backups.test;
  const tones = { passed: "positive", failed: "negative", never: "plain" } as const;
  return {
    name: texts.say("backups.test"),
    value: texts.say(`backups.test-${state}`),
    detail: at === null ? "" : fullMoment(at, present.clock.zone, texts),
    tone: tones[state],
  };
}

function folderHint(backups: Backups, texts: Texts): string {
  const values = { folder: folderName(backups.summary.folder, texts), daily: backups.keep.daily, weekly: backups.keep.weekly };
  return backups.free_bytes === null
    ? texts.say("backups.folder-hint-absent", values)
    : texts.say("backups.folder-hint", { ...values, free: texts.size(backups.free_bytes) });
}

function sealsHint(seals: Seals, texts: Texts): string {
  const state = seals.state === "on" ? texts.say("backups.seals-on", { count: seals.services }) : texts.say("backups.seals-off");
  if (seals.without.length === 0) return state;
  return texts.say("backups.seals-without", { state, modules: seals.without.join(", ") });
}

/** The page. */
export interface BackupsView {
  readonly figures: readonly Figure[];
  readonly now: Action;
  /** Why the page is empty, or null when there are backups. */
  readonly empty: string | null;
  readonly kept: readonly KeptBackup[];
  readonly folder: string;
  readonly seals: string;
}

/** The words of the empty page: when the first backup comes, or how to make it now. */
function emptyReason(summary: BackupSummary, present: Present, texts: Texts): string {
  if (summary.next === null || !isTonight(summary.next, present)) return texts.say("backups.empty-now");
  return texts.say("backups.empty-when", { moment: fullMoment(summary.next, present.clock.zone, texts) });
}

/** What the page says. */
export function backupsView(backups: Backups, present: Present, texts: Texts): BackupsView {
  const { summary } = backups;
  return {
    figures: [
      lastBackup(summary, present, texts, texts.say("backups.last")),
      nextBackup(summary, present, texts, texts.say("backups.next")),
      weeklyTest(backups, present, texts),
    ],
    now: backUpNow(summary, texts, "primary"),
    empty: backups.kept.length === 0 ? emptyReason(summary, present, texts) : null,
    kept: backups.kept.map((backup) => keptBackup(backup, texts)),
    folder: folderHint(backups, texts),
    seals: sealsHint(backups.seals, texts),
  };
}
