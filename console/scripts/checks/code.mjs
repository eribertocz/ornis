// The checks of the code: strict types with no way around them (ENG-1.11), sizes (ENG-1.3), and what
// would open a door: markup from a text, storage of the browser, or a request outside the client.
import { lineAt, treeOf, walk } from "./syntax.mjs";

const FUNCTION_LINES = 50;
const FILE_LINES = 400;
const FUNCTIONS = new Set(["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"]);
const FORBIDDEN = new Set([
  "innerHTML", "outerHTML", "insertAdjacentHTML", "createContextualFragment", "write", "writeln", "eval", "Function",
  "localStorage", "sessionStorage", "indexedDB", "caches", "cookie", "cookieStore",
]);
const NETWORK = new Set(["fetch", "EventSource", "XMLHttpRequest", "WebSocket", "sendBeacon"]);
const NONDETERMINISM = new Set(["Math.random", "Date.now", "performance.now", "crypto.getRandomValues", "crypto.randomUUID"]);
const DOOR = "src/client/browser.ts";
const SILENCED = /@ts-(?:ignore|nocheck|expect-error)|eslint-disable/g;

const nameOf = (node) => (node.type === "Identifier" ? node.name : node.type === "PrivateIdentifier" ? null : node.value);

/** Why a node may not be in the console, or null. */
function refusal(path, node, parent) {
  if (node.type === "TSAnyKeyword") return "the type `any`";
  if (node.type === "TSNonNullExpression") return "a non-null assertion";
  if (node.type === "HtmlTag") return "a text read as markup";
  if (node.type === "MemberExpression") {
    const name = nameOf(node.property);
    if (FORBIDDEN.has(name)) return `\`${name}\``;
    const whole = node.object.type === "Identifier" ? `${node.object.name}.${name}` : "";
    if (NONDETERMINISM.has(whole) && path !== DOOR) return `\`${whole}\` outside ${DOOR}`;
    if (NETWORK.has(name) && path !== DOOR) return `\`${name}\` outside ${DOOR}`;
  }
  // The name of a member or of a property is not the thing of the browser with that name.
  const isLabel = (parent?.type === "MemberExpression" && parent.property === node) || (parent?.type === "Property" && parent.value !== node);
  if (node.type !== "Identifier" || isLabel) return null;
  if (NETWORK.has(node.name) && path !== DOOR) return `\`${node.name}\` outside ${DOOR}`;
  return FORBIDDEN.has(node.name) && node.name !== "write" ? `\`${node.name}\`` : null;
}

/** What one source file of the console may not have. */
export function codeProblems(path, source) {
  const found = [];
  const at = (node) => `${path}:${lineAt(path, source, node.start)}`;
  walk([treeOf(path, source).instance, treeOf(path, source).fragment], (node, parent) => {
    const why = refusal(path, node, parent);
    if (why !== null) found.push(`${at(node)}: ${why}`);
    if (node.type === "NewExpression" && node.callee.name === "Date" && node.arguments.length === 0) found.push(`${at(node)}: the clock of the device`);
  });
  for (const silenced of source.matchAll(SILENCED)) found.push(`${path}: ${silenced[0]}`);
  return [...found, ...sizeProblems(path, source)];
}

/** A file or a function that is too long (ENG-1.3). */
export function sizeProblems(path, source) {
  const found = [];
  const lines = source.split("\n").length;
  if (lines > FILE_LINES) found.push(`${path}: ${lines} lines, more than ${FILE_LINES}`);
  walk(treeOf(path, source).instance, (node) => {
    if (!FUNCTIONS.has(node.type)) return;
    const length = lineAt(path, source, node.end) - lineAt(path, source, node.start) + 1;
    if (length > FUNCTION_LINES) found.push(`${path}:${lineAt(path, source, node.start)}: a function of ${length} lines, more than ${FUNCTION_LINES}`);
  });
  return found;
}
