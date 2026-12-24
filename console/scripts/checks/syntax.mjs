// Reads the code of the console as a tree, for the checks that need more than a pattern.
import { parse } from "svelte/compiler";

const OPEN = '<script lang="ts">';

/** The tree of a file: a component, or a module read as the script of one. */
export function treeOf(path, source) {
  return parse(path.endsWith(".svelte") ? source : `${OPEN}${source}\n</script>`, { modern: true });
}

/** Calls `visit` with every node of a tree and its parent. */
export function walk(node, visit, parent = null) {
  if (Array.isArray(node)) {
    for (const one of node) walk(one, visit, parent);
    return;
  }
  if (node === null || typeof node !== "object") return;
  if (typeof node.type === "string") visit(node, parent);
  for (const [key, child] of Object.entries(node)) {
    if (key !== "loc" && key !== "name_loc") walk(child, visit, typeof node.type === "string" ? node : parent);
  }
}

/** The line of a place of a file. */
export function lineAt(path, source, start) {
  const before = path.endsWith(".svelte") ? source : `${OPEN}${source}`;
  return before.slice(0, start).split("\n").length;
}
