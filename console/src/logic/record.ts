/** What the page of the record says (ADM-6). */

import type { RecordEntry, RecordPage } from "../../generated/interface";
import type { IconName } from "../../generated/icons";
import { command, type Action } from "./command";
import { shown } from "./shown";
import { isTextKey, type Texts } from "./texts";
import { dayOf, hourOf } from "./time";

/** An entry, ready to be drawn. */
export interface EntryView {
  readonly key: number;
  readonly icon: IconName;
  readonly what: string;
  readonly who: string;
  readonly when: string;
}

/** The entries of a day. */
export interface DayView {
  readonly day: string;
  readonly entries: readonly EntryView[];
}

/** An altered record: what happened and the way to mark it as reviewed (ADM-6.5). */
export interface AlteredView {
  readonly title: string;
  readonly why: string;
  readonly action: Action;
}

/** The page. */
export interface RecordView {
  readonly complete: string;
  readonly altered: AlteredView | null;
  readonly days: readonly DayView[];
}

const ACTORS = { ornis: "record.by.ornis", rescue: "console.record.actor.rescue", installer: "console.record.actor.installer" } as const;

type Words = readonly [icon: IconName, text: string];

function roleName(role: string | undefined, texts: Texts): string {
  const key = `role.${role ?? ""}`;
  return isTextKey(key) ? texts.say(key) : shown(role ?? "");
}

function roleWords({ target }: RecordEntry, texts: Texts): Words {
  const name = target["name"];
  const [old, now] = [target["old"], target["new"]];
  if (name === undefined || now === undefined) return ["user", texts.say("console.record.role-changed")];
  if (now === "administrator") return ["shield", texts.say("record.action.administrator", { name })];
  if (old === undefined) return ["user", texts.say("console.record.role-changed")];
  return ["user", texts.say("record.action.role", { name, old: roleName(old, texts), new: roleName(now, texts) })];
}

function versionWords({ action, target }: RecordEntry, texts: Texts): Words {
  const { old = "", new: next = "" } = target;
  return ["package", texts.say(action === "upgrade" ? "console.record.upgrade" : "console.record.returned", { old, new: next })];
}

function notWantedWords({ target }: RecordEntry, texts: Texts): Words {
  const item = target["item"] ?? "";
  if (item === "second-passkey") return ["x", texts.say("record.action.second-passkey")];
  return ["x", texts.say("console.record.not-wanted", { item })];
}

/** The words of an action. One of a later version is shown by its key (ADM-6.8). */
function words(entry: RecordEntry, texts: Texts): Words {
  switch (entry.action) {
    case "backup":
      return ["database-backup", texts.say("record.action.backup")];
    case "role.changed":
      return roleWords(entry, texts);
    case "person.joined": {
      const name = entry.target["name"] ?? entry.name;
      return name === null ? ["user-plus", shown(entry.action)] : ["user-plus", texts.say("record.action.joined", { name })];
    }
    case "upgrade":
    case "returned":
      return versionWords(entry, texts);
    case "restore":
      return ["undo-2", texts.say("console.record.restore")];
    case "rescue":
      return ["key-round", texts.say("console.record.rescue")];
    case "exposure.changed":
      return ["globe", texts.say("console.record.exposure-changed")];
    case "key.rotated":
      return ["key-round", texts.say("console.record.key-rotated")];
    case "choice.not_wanted":
      return notWantedWords(entry, texts);
    case "task.settled":
      return ["wrench", texts.say("console.record.task-settled")];
    case "record.reviewed":
      return ["shield-check", texts.say("console.record.reviewed")];
    default:
      return ["file-text", shown(entry.action)];
  }
}

function entryView(entry: RecordEntry, texts: Texts): EntryView {
  const [icon, what] = words(entry, texts);
  const who = entry.actor === "person" ? shown(entry.name ?? "—") : texts.say(ACTORS[entry.actor]);
  return { key: entry.entry, icon, what, who, when: hourOf(entry.at) };
}

function altered(page: RecordPage, texts: Texts): AlteredView | null {
  if (page.altered === null) return null;
  const [title = "", ...rest] = texts.sentences("notice.record-altered", { entry: String(page.altered) });
  return {
    title: title.replace(/\.$/, ""),
    why: rest.join(" "),
    action: command(texts.say("console.record.review"), { do: "ask-review" }, "primary"),
  };
}

/** What the page says, with the entries grouped by their day. */
export function recordView(page: RecordPage, entries: readonly RecordEntry[], texts: Texts): RecordView {
  const days: { day: string; entries: EntryView[] }[] = [];
  for (const entry of entries) {
    const day = dayOf(entry.at);
    const last = days.at(-1);
    if (last?.day === day) last.entries.push(entryView(entry, texts));
    else days.push({ day, entries: [entryView(entry, texts)] });
  }
  return { complete: texts.say("record.complete", { zone: page.clock.zone }), altered: altered(page, texts), days };
}

/** The entries of two pages, the newest first, each one once: a new entry may have moved them. */
export function joinEntries(first: readonly RecordEntry[], second: readonly RecordEntry[]): readonly RecordEntry[] {
  const byNumber = new Map([...first, ...second].map((entry) => [entry.entry, entry]));
  return [...byNumber.values()].sort((a, b) => b.entry - a.entry);
}
