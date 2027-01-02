/**
 * What comes from outside the console, made fit to be shown: data is drawn as text and never read
 * as markup, so what is left to refuse are the characters that change how the text around them
 * reads. Nothing here changes the data that the console sends.
 */

/** The longest value shown inside a sentence. */
export const LONGEST_VALUE = 200;
/** The longest line of a terminal: with names of the longest installation it has fewer than 1000. */
export const LONGEST_LINE = 1000;

const LINE_ENDS = /\r\n?|\n/g;
const CONTROLS = /[\u0000-\u0009\u000b-\u001f\u007f-\u009f]/g;
/** Marks that turn or isolate the direction, that join, or that take no room. */
const INVISIBLE = /[\u00ad\u061c\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff\ufff9-\ufffb\ufffe\uffff]/g;
const RIGHT_TO_LEFT = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufefc]/;
const REPLACEMENT = "\ufffd";

/** A value from outside, on one line, without marks that nobody sees, and not longer than fits. */
export function shown(value: string, longest = LONGEST_VALUE): string {
  const line = value.slice(0, 2 * longest + 2).replace(LINE_ENDS, " ").replace(CONTROLS, REPLACEMENT).replace(INVISIBLE, "");
  const characters = [...line.toWellFormed()];
  const kept = characters.length > longest ? `${characters.slice(0, longest - 1).join("")}…` : characters.join("");
  // A value that reads from right to left is isolated, so that it does not move its neighbors.
  return RIGHT_TO_LEFT.test(kept) ? `\u2068${kept}\u2069` : kept;
}

/** A long text of several lines, such as the diagnostic report, whole. */
export function shownLines(text: string): string {
  return text.replace(LINE_ENDS, "\n").replace(CONTROLS, REPLACEMENT).replace(INVISIBLE, "").toWellFormed();
}

/** An address cut where it may go to the next line, without a mark that a copy would take. */
export function breakable(text: string): readonly string[] {
  return text.split(/(?<=[-./:_])(?=\w)/);
}

/** The first letters of a name, for the button of the account. */
export function initials(name: string): string {
  const words = shown(name).replaceAll(/[\u2068\u2069]/g, "").split(/\s+/).filter((word) => word !== "");
  return words.slice(0, 2).map((word) => [...word][0]?.toUpperCase() ?? "").join("");
}

/** A date of ISO 8601. */
const DATE = /\b(\d{4})-(\d{2})-(\d{2})\b/g;
/** Nobody sees it, and no line ends beside it. */
const JOINER = "\u2060";

/** A text whose dates stay in one line: some browsers end a line after each hyphen. */
export const whole = (text: string): string => text.replaceAll(DATE, `$1-${JOINER}$2-${JOINER}$3`);
