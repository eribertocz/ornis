// The check `messages` in the code (ENG-1.9): a sentence that a person reads is a key of the catalog,
// never a literal. In the markup no text has letters, but for what is marked `translate="no"`; in
// the code no text has two words, but for the media queries.
import { lineAt, treeOf, walk } from "./syntax.mjs";

const READ_ALOUD = new Set(["aria-label", "aria-description", "aria-roledescription", "aria-valuetext", "title", "alt", "placeholder", "label"]);
const LETTERS = /\p{L}/u;
const WORDS = /\p{L}{2,}[,.;:]? \p{L}{2,}/u;
const MEDIA = /^\(prefers-/;

const untranslated = (node) => node.attributes?.some((one) => one.name === "translate" && one.value?.[0]?.data === "no");

/** The texts of the markup that no catalog holds. */
function markupTexts(fragment) {
  const found = [];
  const enter = (node) => {
    if (Array.isArray(node)) node.forEach(enter);
    if (node === null || typeof node !== "object" || Array.isArray(node) || node.type === "StyleDirective" || untranslated(node)) return;
    if (node.type === "Attribute") {
      if (READ_ALOUD.has(node.name) && Array.isArray(node.value)) found.push(...node.value.filter((part) => part.type === "Text"));
      return;
    }
    if (node.type === "Text") found.push(node);
    for (const [key, child] of Object.entries(node)) if (key !== "expression" && key !== "loc") enter(child);
  };
  enter(fragment);
  return found.filter(({ data }) => LETTERS.test(data));
}

/** The texts of the code with two words or more. */
function codeTexts(tree) {
  const found = [];
  walk([tree.instance, tree.fragment], (node, parent) => {
    const text = node.type === "Literal" ? node.value : node.type === "TemplateElement" ? node.value.cooked : null;
    if (typeof text !== "string" || !WORDS.test(text) || MEDIA.test(text)) return;
    if (parent?.type !== "ImportDeclaration") found.push({ start: node.start, data: text });
  });
  return found;
}

/** The sentences of one source file. */
export function sentenceProblems(path, source) {
  const tree = treeOf(path, source);
  const markup = path.endsWith(".svelte") ? markupTexts(tree.fragment) : [];
  return [...markup, ...codeTexts(tree)].map(({ start, data }) => `${path}:${lineAt(path, source, start)}: "${data.trim()}" is not in the catalog`);
}
