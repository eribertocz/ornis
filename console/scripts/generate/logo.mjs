// The bird in one ink, for the two themes of high contrast, the colors of the system and paper
// (EXP-7.7): it takes the color of the text, so it is placed in the page and not as an image. The
// file of the brand is read when the console is built, and its shapes go as they are, as data.
import { readFromRepository } from "../files.mjs";

const FILES = { small: "ornis-mark-ink-small.svg", large: "ornis-mark-ink.svg" };

/** The box and the shapes of a file of the brand; it stops when the file has anything else. */
export function inkOf(svg) {
  const box = /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" viewBox="([\d ]+)" role="img" aria-label="Ornis"><title>Ornis<\/title>/.exec(svg);
  const shapes = [...svg.matchAll(/<path fill="currentColor"( fill-rule="evenodd")? d="([^"]+)"\/>/g)];
  const rest = svg.replace(box?.[0] ?? "", "").replaceAll(/<path [^>]+\/>/g, "").trim();
  if (box === null || shapes.length === 0 || rest !== "</svg>") throw new Error("the ink of the brand has another form");
  return { box: box[1], shapes: shapes.map(([, rule, d]) => ({ d, evenOdd: rule !== undefined })) };
}

/** The source of the generated module. */
export function moduleOf() {
  const inks = Object.fromEntries(Object.entries(FILES).map(([size, file]) => [size, inkOf(readFromRepository(`spec/behavior/brand/${file}`))]));
  return [
    "// Generated from spec/behavior/brand/. Do not edit.\n",
    "/** The bird in one ink: its box and its shapes. */",
    "export interface Ink { readonly box: string; readonly shapes: readonly { readonly d: string; readonly evenOdd: boolean }[] }\n",
    "/** The drawing below 40 px, and that from 40 px. */",
    `export const INK: Readonly<Record<"small" | "large", Ink>> = ${JSON.stringify(inks)};\n`,
  ].join("\n");
}
