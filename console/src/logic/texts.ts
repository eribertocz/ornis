/** The texts of the console in one language (ENG-1.9). */

import { CATALOG, type TextKey } from "../../generated/texts";
import { formatMessage, parseMessage, placeholders, type Part, type Run, type Values } from "./message";
import { shown, whole } from "./shown";

export type { TextKey } from "../../generated/texts";
export type { Run } from "./message";

const FALLBACK = "en";
const GIGABYTE = 1e9;
const MEGABYTE = 1e6;

/** The languages that have a catalog, by their two letters. */
export const LANGUAGES: readonly string[] = Object.keys(CATALOG);

/** The first language of the person that has a catalog; English when none has. */
export function chooseLanguage(preferred: readonly string[]): string {
  const codes = preferred.map((tag) => tag.slice(0, 2).toLowerCase());
  return codes.find((code) => LANGUAGES.includes(code)) ?? FALLBACK;
}

/** Whether the catalog has a text: a later `ornis` may send a key that this console lacks. */
export function isTextKey(key: string): key is TextKey {
  return Object.hasOwn(CATALOG[FALLBACK] ?? {}, key);
}

/** The texts of one language. */
export class Texts {
  readonly language: string;
  private readonly entries: Readonly<Record<string, string>>;
  private readonly parsed = new Map<string, readonly Part[]>();

  constructor(language: string) {
    this.language = LANGUAGES.includes(language) ? language : FALLBACK;
    this.entries = CATALOG[this.language] ?? {};
  }

  /** The runs of a text, for one that gives more weight to some words. */
  runs(key: TextKey, values: Values = {}): readonly Run[] {
    return this.format(this.message(key, this.entries[key] ?? key), values);
  }

  /** A text. */
  say(key: TextKey, values: Values = {}): string {
    return this.runs(key, values).map((run) => run.text).join("");
  }

  /** The names of the placeholders of a text. */
  names(key: TextKey): readonly string[] {
    const names = placeholders(this.message(key, this.entries[key] ?? key));
    return [...names].map((name) => name.replace(/#$/, ""));
  }

  /** The sentences of a text, cut before the values enter, so that no value adds one. */
  sentences(key: TextKey, values: Values = {}): readonly string[] {
    const cut = (this.entries[key] ?? key).split(/(?<=\.) (?=[\p{Lu}{])/u);
    return cut.map((sentence, index) =>
      this.format(this.message(`${key}/${index}`, sentence), values)
        .map((run) => run.text)
        .join(""),
    );
  }

  /** A size, such as 5,9 GB. */
  size(bytes: number): string {
    const [unit, key] = bytes >= GIGABYTE ? [GIGABYTE, "size.gigabytes" as const] : [MEGABYTE, "size.megabytes" as const];
    const value = bytes / unit;
    const digits = value < 100 ? 1 : 0;
    const size = new Intl.NumberFormat(this.language, { maximumFractionDigits: digits }).format(value);
    return this.say(key, { size });
  }

  private format(parts: readonly Part[], values: Values): readonly Run[] {
    return formatMessage(parts, this.fit(values), this.language).map((run) => ({ ...run, text: whole(run.text) }));
  }

  private message(name: string, text: string): readonly Part[] {
    const known = this.parsed.get(name);
    if (known !== undefined) return known;
    const parts = parseMessage(text);
    this.parsed.set(name, parts);
    return parts;
  }

  /** Every value goes through `shown`, so that no screen can forget it. */
  private fit(values: Values): Values {
    return Object.fromEntries(
      Object.entries(values).map(([name, value]) => [name, typeof value === "string" ? shown(value) : value]),
    );
  }
}
