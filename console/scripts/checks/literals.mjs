// The check `tokens` (ENG-1.12, EXP-7.1): a color, a size, a typeface or a duration of the console is
// a design token, never a literal; every token named exists, and none is of the chart palette.

const COLOR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/gi;
const NAMED_COLOR = /:\s*[^;{]*\b(?:white|black|red|green|blue|gr[ae]y|orange|yellow|purple|pink|silver|navy|teal)\b/gi;
const MEASURE = /(?<![\w#.-])\d*\.?\d+(?:px|r?em|ch|ex|pt|pc|cm|mm|in|vw|vh|ms|s)\b/gi;
const TYPEFACE = /font-family:(?!\s*(?:var\(|inherit))[^;]*/gi;
const WEIGHT = /(?:font-weight|z-index):\s*\d+/gi;
const PROPERTY = /var\((--[a-z0-9-]+)/g;
const CODE = /(["'`])(?:#[0-9a-f]{3,8}|\d+(?:px|rem|em|ms))\1/gi;
const STYLE = /\sstyle=/g;

const withoutComments = (text) => text.replaceAll(/\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->/g, (found) => found.replaceAll(/[^\n]/g, " "));

const lineOf = (text, index) => text.slice(0, index).split("\n").length;

function found(path, text, patterns) {
  return patterns.flatMap((pattern) => [...text.matchAll(pattern)].map((one) => `${path}:${lineOf(text, one.index)}: ${one[0].trim()}`));
}

/** The literals of one source file; `tokens` is the generated stylesheet of the tokens. */
export function literalProblems(path, source, tokens) {
  const text = withoutComments(source);
  if (!path.endsWith(".css")) return found(path, text, [CODE, ...(path.endsWith(".svelte") ? [STYLE] : [])]);
  const unknown = [...text.matchAll(PROPERTY)]
    .filter(([, name]) => !tokens.includes(`${name}:`) || name.startsWith("--color-chart-"))
    .map((one) => `${path}:${lineOf(text, one.index)}: ${one[1]} is not a token of the console`);
  return [...found(path, text, [COLOR, NAMED_COLOR, MEASURE, TYPEFACE, WEIGHT]), ...unknown];
}
