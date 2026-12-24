/**
 * The subset of ICU MessageFormat of the catalog: literal text, `{name}`, `{name, plural, …}` with
 * the exact cases `=0` and the categories `one` and `other`, `#` for its count, and `<b>…</b>` for
 * words with more weight. An apostrophe is a literal character. A message gives runs of text and
 * never markup: a value cannot open a tag, because tags are read before the values enter.
 */

/** A stretch of text, with more weight or not. */
export interface Run {
  readonly text: string;
  readonly strong: boolean;
}

/** The value of a placeholder. A plural needs a number. */
export type Value = string | number;

/** The values of the placeholders of a message. */
export type Values = Readonly<Record<string, Value>>;

/** One part of a message. */
export type Part =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "value"; readonly name: string }
  | { readonly kind: "count" }
  | { readonly kind: "strong"; readonly parts: readonly Part[] }
  | { readonly kind: "plural"; readonly name: string; readonly cases: ReadonlyMap<string, readonly Part[]> };

/** A text of the catalog that is not a message of the subset. */
export class MessageError extends Error {}

const OPEN = "<b>";
const CLOSE = "</b>";

/** Reads a message from left to right. */
class Reader {
  private at = 0;
  constructor(private readonly text: string) {}

  /** Every part up to the end, or up to one of the endings, which stays unread. */
  parts(endings: readonly string[], inPlural: boolean): Part[] {
    const parts: Part[] = [];
    let literal = "";
    const flush = (): void => {
      if (literal !== "") parts.push({ kind: "text", text: literal });
      literal = "";
    };
    while (this.at < this.text.length && !endings.some((ending) => this.text.startsWith(ending, this.at))) {
      const part = this.special(inPlural);
      if (part === null) {
        literal += this.text.charAt(this.at);
        this.at += 1;
      } else {
        flush();
        parts.push(part);
      }
    }
    flush();
    return parts;
  }

  /** Whether everything was read. */
  ended(): boolean {
    return this.at === this.text.length;
  }

  private special(inPlural: boolean): Part | null {
    const next = this.text.charAt(this.at);
    if (next === "{") return this.argument();
    if (next === "}" || this.text.startsWith(CLOSE, this.at)) throw this.error("closes nothing");
    if (next === "#" && inPlural) {
      this.at += 1;
      return { kind: "count" };
    }
    if (!this.text.startsWith(OPEN, this.at)) return null;
    this.at += OPEN.length;
    const parts = this.parts([CLOSE], inPlural);
    this.take(CLOSE);
    return { kind: "strong", parts };
  }

  private argument(): Part {
    this.take("{");
    const name = this.match(/[a-z][a-z_]*/y);
    if (this.text.charAt(this.at) === "}") {
      this.at += 1;
      return { kind: "value", name };
    }
    this.match(/, plural, /y);
    const cases = new Map<string, readonly Part[]>();
    while (this.text.charAt(this.at) !== "}") {
      const label = this.match(/=\d+|one|other/y);
      this.match(/ \{/y);
      cases.set(label, this.parts(["}"], true));
      this.take("}");
      this.match(/ ?/y);
    }
    this.take("}");
    if (!cases.has("other")) throw this.error("has no case `other`");
    return { kind: "plural", name, cases };
  }

  private take(expected: string): void {
    if (!this.text.startsWith(expected, this.at)) throw this.error(`lacks ${expected}`);
    this.at += expected.length;
  }

  private match(pattern: RegExp): string {
    pattern.lastIndex = this.at;
    const found = pattern.exec(this.text)?.[0];
    if (found === undefined) throw this.error("is not of the subset");
    this.at += found.length;
    return found;
  }

  private error(why: string): MessageError {
    return new MessageError(`"${this.text}" ${why}, at ${this.at}`);
  }
}

/** Reads a message, or throws a `MessageError`. */
export function parseMessage(text: string): readonly Part[] {
  const reader = new Reader(text);
  const parts = reader.parts([], false);
  if (!reader.ended()) throw new MessageError(`"${text}" ends too early`);
  return parts;
}

/** The names of the placeholders of a message, each with whether it is a count. */
export function placeholders(parts: readonly Part[]): ReadonlySet<string> {
  const names = new Set<string>();
  for (const part of parts) {
    if (part.kind === "value") names.add(part.name);
    if (part.kind === "strong") placeholders(part.parts).forEach((name) => names.add(name));
    if (part.kind === "plural") {
      names.add(`${part.name}#`);
      part.cases.forEach((inside) => placeholders(inside).forEach((name) => names.add(name)));
    }
  }
  return names;
}

function caseOf(part: Part & { kind: "plural" }, count: number, language: string): readonly Part[] {
  const exact = part.cases.get(`=${count}`);
  const category = new Intl.PluralRules(language).select(count);
  return exact ?? part.cases.get(category) ?? part.cases.get("other") ?? [];
}

/** The runs of a message with its values. A value that is missing shows its name, never fails. */
export function formatMessage(
  parts: readonly Part[],
  values: Values,
  language: string,
  strong = false,
  count = 0,
): Run[] {
  return parts.flatMap((part): Run[] => {
    switch (part.kind) {
      case "text":
        return [{ text: part.text, strong }];
      case "count":
        return [{ text: String(count), strong }];
      case "value":
        return [{ text: String(values[part.name] ?? part.name), strong }];
      case "strong":
        return formatMessage(part.parts, values, language, true, count);
      case "plural": {
        const number = Number(values[part.name] ?? 0);
        return formatMessage(caseOf(part, number, language), values, language, strong, number);
      }
    }
  });
}
