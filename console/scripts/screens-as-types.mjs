// The checks of types of the screens. `tsc` does not read Svelte, so each component becomes a file
// of TypeScript in `types/` with its script, its attributes and the values of its markup: strict
// mode then holds there too (ENG-1.11). Nothing of `types/` is part of the console, and `tsc`
// reads only the files that `src/main.ts` reaches, so an old one does no harm.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "svelte/compiler";
import { CONSOLE, filesBelow, read } from "./files.mjs";

/** The attributes whose type is a number, which the markup writes as text. */
const NUMBERS = /^(?:tabindex|aria-value(?:min|max|now)|rows|maxlength)$/;

const RUNES = new Set(["$state", "$derived", "$effect", "$props", "$bindable", "$inspect"]);

const HELPERS = `
import type { Component as SvelteComponent } from "svelte";
import type { SvelteHTMLElements } from "svelte/elements";
declare function check_element<Name extends string>(name: Name, attributes: Name extends keyof SvelteHTMLElements ? SvelteHTMLElements[Name] : object): void;
declare function check_boundary(parts: { failed: (error: unknown, reset: () => void) => never; children: () => never }): void;
declare function check_store<Value>(from: { subscribe: (reader: (value: Value) => void) => () => void }): Value;
declare function check_each<Value>(from: Iterable<Value>): Iterable<[number, Value]>;
`;

/** Writes the values of a tree of markup as statements of TypeScript. */
class Writer {
  constructor(source) {
    this.source = source;
  }

  text(node) {
    return this.source.slice(node.start, node.end);
  }

  fragment(fragment) {
    const nodes = fragment?.nodes ?? [];
    const snippets = nodes.filter((node) => node.type === "SnippetBlock");
    return [...snippets, ...nodes.filter((node) => node.type !== "SnippetBlock")].map((node) => this.node(node)).join("\n");
  }

  node(node) {
    const writers = {
      Text: () => "",
      Comment: () => "",
      ExpressionTag: () => `void (${this.text(node.expression)});`,
      RenderTag: () => `void (${this.text(node.expression)});`,
      ConstTag: () => `${this.text(node.declaration)};`,
      IfBlock: () => this.condition(node),
      EachBlock: () => this.loop(node),
      KeyBlock: () => `void (${this.text(node.expression)});\n${this.fragment(node.fragment)}`,
      SnippetBlock: () => `const ${this.text(node.expression)} = ${this.snippet(node)};`,
      Component: () => this.component(node),
      SvelteBoundary: () => `check_boundary({ ${this.parts(node).join(", ")} });`,
    };
    if (node.fragment && !writers[node.type]) return this.element(node);
    // `{@html}` among them: no text is ever read as markup.
    if (!writers[node.type]) throw new Error(`${node.type} is not for the console`);
    return writers[node.type]();
  }

  condition(node) {
    const otherwise = node.alternate ? ` else {\n${this.fragment(node.alternate)}\n}` : "";
    return `if (${this.text(node.test)}) {\n${this.fragment(node.consequent)}\n}${otherwise}`;
  }

  loop(node) {
    const names = `[${node.index ?? "position"}, ${this.text(node.context)}]`;
    const key = node.key ? `void (${this.text(node.key)});` : "";
    const position = node.index ? "" : "void position;";
    return `for (const ${names} of check_each(${this.text(node.expression)})) {\n${position}${key}\n${this.fragment(node.body)}\n}`;
  }

  /** A function with the parameters of a snippet. */
  snippet(node) {
    const parameters = node.parameters.map((one) => this.text(one)).join(", ");
    return `(${parameters}): never => {\n${this.fragment(node.body)}\nthrow new Error();\n}`;
  }

  value(value) {
    if (value === true) return "true";
    const written = (part) => (part.type === "Text" ? JSON.stringify(part.data) : `(${this.text(part.expression)})`);
    return Array.isArray(value) ? value.map(written).join(" + ") : written(value);
  }

  member({ name, value }) {
    const written = this.value(value);
    return `${JSON.stringify(name)}: ${NUMBERS.test(name) && Array.isArray(value) ? Number(JSON.parse(written)) : written}`;
  }

  /** The members of the object of attributes, and the statements of the directives. */
  attributes(node) {
    const members = [];
    const statements = [];
    for (const attribute of node.attributes) {
      if (attribute.type === "Attribute") members.push(this.member(attribute));
      else if (attribute.type === "SpreadAttribute") members.push(`...(${this.text(attribute.expression)})`);
      else if (attribute.type === "BindDirective" && attribute.name === "this") statements.push(`${this.text(attribute.expression)} = undefined;`);
      else if (attribute.type === "BindDirective") {
        // What is bound is given, and takes what comes back: its type is that of the attribute.
        members.push(`${JSON.stringify(attribute.name)}: ${this.text(attribute.expression)}`);
      } else if (attribute.type === "TransitionDirective") {
        const given = attribute.expression ? `, ${this.text(attribute.expression)}` : "";
        statements.push(`void ${attribute.name}(document.body${given});`);
      } else if (attribute.type === "AnimateDirective") statements.push(`void ${attribute.name}(document.body, { from: new DOMRect(), to: new DOMRect() });`);
      else if (attribute.type === "StyleDirective") statements.push(`void (${this.value(attribute.value)});`);
      else if (attribute.type === "ClassDirective") statements.push(`void (${this.text(attribute.expression)});`);
      else throw new Error(`${attribute.type} is not for the console`);
    }
    return { members, statements: statements.join("\n") };
  }

  element(node) {
    const { members, statements } = this.attributes(node);
    const name = node.type === "SvelteElement" ? `(${this.text(node.tag)} as string)` : JSON.stringify(node.name);
    return `check_element(${name}, { ${members.join(", ")} });\n${statements}\n{\n${this.fragment(node.fragment)}\n}`;
  }

  component(node) {
    const { members, statements } = this.attributes(node);
    return `${node.name}({ ${[...members, ...this.parts(node)].join(", ")} });\n${statements}`;
  }

  /** The snippets of a component, and what is between its marks as the snippet `children`. */
  parts(node) {
    const members = [];
    const nodes = node.fragment.nodes.filter((one) => !(one.type === "Text" && one.data.trim() === ""));
    const others = nodes.filter((one) => one.type !== "SnippetBlock");
    for (const one of nodes.filter((child) => child.type === "SnippetBlock")) {
      members.push(`${this.text(one.expression)}: ${this.snippet(one)}`);
    }
    if (others.length > 0) members.push(`children: ${this.snippet({ parameters: [], body: { nodes: others } })}`);
    return members;
  }
}

const storesOf = (source) =>
  new Set([...source.matchAll(/(?<![\w$.])\$[a-z]\w*/g)].map((found) => found[0]).filter((name) => !RUNES.has(name)));

/** The names that a statement at the top of a script declares. */
function declared(statement) {
  if (statement.type !== "VariableDeclaration") return [];
  return statement.declarations.flatMap(({ id }) =>
    id.type === "Identifier" ? [id.name] : id.properties.map((property) => (property.value.left ?? property.value).name),
  );
}

/** The imports, the other statements and the properties of the script of a component. */
function scriptOf(tree, writer, wanted) {
  const script = { imports: [], statements: [], props: "Record<string, never>" };
  for (const statement of tree.instance?.content.body ?? []) {
    if (statement.type === "ImportDeclaration") {
      script.imports.push(writer.text(statement));
      continue;
    }
    if (statement.type === "TSInterfaceDeclaration" && statement.id.name === "Props") script.props = writer.text(statement.body);
    script.statements.push(writer.text(statement));
    for (const name of declared(statement)) {
      if (wanted.has(`$${name}`)) script.statements.push(`const $${name} = check_store(${name});`);
    }
  }
  return script;
}

/** The TypeScript of a component. */
export function typesOf(source) {
  const tree = parse(source, { modern: true });
  const writer = new Writer(source);
  const generics = /generics="([^"]*)"/.exec(source)?.[1];
  const { imports, statements, props } = scriptOf(tree, writer, storesOf(source));
  return [
    HELPERS,
    ...imports,
    `function component${generics ? `<${generics}>` : ""}(given: ${props}): void {`,
    "void given;",
    ...statements,
    writer.fragment(tree.fragment),
    "}",
    `export default component${generics ? "" : ` as typeof component & SvelteComponent<${props}>`};`,
    "export type Helpers = [typeof check_element, typeof check_store, typeof check_each, typeof check_boundary, SvelteComponent];\n",
  ].join("\n");
}

function main() {
  for (const path of filesBelow("src", ".svelte")) {
    const target = join(CONSOLE, "types", `${path.slice("src/".length)}.ts`);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, typesOf(read(path)));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
