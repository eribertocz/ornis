// The icons of the console, taken from Lucide when it is built: only the shapes that a screen
// names, as data. The browser makes each element from them, so no icon is read as markup.
import * as lucide from "lucide";

/** The icons that the screens use. */
export const ICONS = [
  "activity", "chevron-down", "chevron-left", "chevron-right", "circle-alert", "circle-check",
  "clock", "copy", "database-backup", "download", "external-link", "file-text", "folder",
  "folder-open", "globe", "house", "info", "key", "key-round", "laptop", "loader-circle", "log-in",
  "monitor", "octagon-alert", "package", "play", "plus", "printer", "scan-line", "scroll-text",
  "shield", "shield-check", "smartphone", "trash-2", "triangle-alert", "undo-2", "user",
  "user-plus", "users", "wifi-off", "wrench", "x",
];

/** The name that Lucide exports: `trash-2` is `Trash2`. */
const exported = (name) => name.replaceAll(/(?:^|-)([a-z0-9])/g, (_, first) => first.toUpperCase());

/** The source of the generated module. */
export function moduleOf() {
  const shapes = {};
  for (const name of ICONS) {
    const shape = lucide[exported(name)];
    if (!shape) throw new Error(`Lucide has no icon named ${name}`);
    shapes[name] = shape;
  }
  return [
    "// Generated from Lucide (ISC). Do not edit.\n",
    `/** The name of an icon. */\nexport type IconName =\n${ICONS.map((name) => `  | ${JSON.stringify(name)}`).join("\n")};\n`,
    "/** One shape of an icon: its element and its attributes. */",
    "export type IconShape = readonly [element: string, attributes: Readonly<Record<string, string>>];\n",
    "/** The shapes of each icon. */",
    `export const ICONS: Readonly<Record<IconName, readonly IconShape[]>> = ${JSON.stringify(shapes)};\n`,
  ].join("\n");
}
