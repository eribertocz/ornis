// The stylesheet of the design tokens of Ceyx (EXP-7.1, EXP-7.2): each token is one custom
// property, or one for each part of a typography. The groups that are the same in every theme go
// on `:root`, and those of a theme on `[data-theme="<theme>"]`. The chart palette and the maps are
// left out, because the console never uses them. A page without its script has no `data-theme`: there
// the device chooses the theme by itself.
import { createHash } from "node:crypto";

export const THEMES = ["light", "dark", "high-contrast-light", "high-contrast-dark"];

/** What the device asks for each theme. Paper is always light, as in `theme.ts`. */
const ASKED = {
  light: "",
  dark: "screen and (prefers-color-scheme: dark)",
  "high-contrast-light": "(prefers-contrast: more)",
  "high-contrast-dark": "screen and (prefers-contrast: more) and (prefers-color-scheme: dark)",
};

const LEFT_OUT = [/^color-chart-/, /^map-/];

/** The custom property of a path; the name of a theme is not part of it. */
const nameOf = (path) => `--${(THEMES.includes(path[0]) ? path.slice(1) : path).join("-")}`;

const alias = (text) => `var(${nameOf(text.slice(1, -1).split("."))})`;

const measure = ({ value, unit }) => `${value}${unit}`;

const family = (name) => (/^[A-Za-z][A-Za-z0-9-]*$/.test(name) ? name : JSON.stringify(name));

function color({ hex, alpha, components }) {
  if (alpha === undefined) return hex;
  return `rgb(${components.map((part) => Math.round(part * 255)).join(" ")} / ${alpha})`;
}

function typography(value) {
  return [
    ["font-family", text(value.fontFamily)],
    ["font-size", measure(value.fontSize)],
    ["font-weight", String(value.fontWeight)],
    ["letter-spacing", measure(value.letterSpacing)],
    ["line-height", String(value.lineHeight)],
  ];
}

/** The CSS text of a value that has one part. */
function text(value) {
  if (typeof value === "string") return alias(value);
  if (typeof value === "number") return String(value);
  if (Array.isArray(value)) {
    return typeof value[0] === "number"
      ? `cubic-bezier(${value.join(", ")})`
      : value.map(family).join(", ");
  }
  return "hex" in value ? color(value) : measure(value);
}

/** The `[property, value]` pairs of every token below a node. */
export function declarations(node, path = []) {
  if ("$value" in node) {
    const value = node.$value;
    if (typeof value === "object" && "fontSize" in value) {
      return typography(value).map(([part, css]) => [`${nameOf(path)}-${part}`, css]);
    }
    return [[nameOf(path), text(value)]];
  }
  return Object.entries(node)
    .filter(([key]) => !key.startsWith("$"))
    .flatMap(([key, child]) => declarations(child, [...path, key]));
}

const kept = ([name]) => !LEFT_OUT.some((pattern) => pattern.test(name.slice(2)));

const rule = (selector, pairs) =>
  `${selector} {\n${pairs.filter(kept).map(([name, css]) => `  ${name}: ${css};\n`).join("")}}\n`;

/** The stylesheet of a tokens document. */
export function stylesheet(document) {
  const shared = Object.entries(document).filter(([key]) => !THEMES.includes(key) && !key.startsWith("$"));
  const rules = [rule(":root", shared.flatMap(([key, node]) => declarations(node, [key])))];
  for (const theme of THEMES) {
    rules.push(rule(`[data-theme="${theme}"]`, declarations(document[theme], [theme])));
  }
  for (const [theme, asked] of Object.entries(ASKED)) {
    const own = rule(":root:not([data-theme])", declarations(document[theme], [theme]));
    rules.push(asked === "" ? own : `@media ${asked} {\n${own}}\n`);
  }
  return rules.join("\n");
}

/** Stops when the copy is not the document that Ceyx published. */
export function verify(bytes, source) {
  const found = createHash("sha256").update(bytes).digest("hex");
  if (found !== source.sha256) {
    throw new Error(`tokens/${source.document} is not that of Ceyx ${source.version}: ${found}`);
  }
}

/**
 * The conditions that a stylesheet may name in `@media`, because `@media` accepts no custom
 * property: `--from-medium` is "as wide as the token breakpoint-medium, or wider".
 */
export function mediaConditions(document) {
  const conditions = {};
  for (const [name, node] of Object.entries(document.breakpoint)) {
    if (name.startsWith("$")) continue;
    conditions[`(--from-${name})`] = `(width >= ${measure(node.$value)})`;
    conditions[`(--below-${name})`] = `(width < ${measure(node.$value)})`;
  }
  return conditions;
}
