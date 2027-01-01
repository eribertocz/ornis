import { expect, test } from "vitest";
import { EN, ES } from "./support";
import english from "../../catalog/en.json";

/** What only a terminal takes: a command, or the place where it is typed. */
const TERMINAL = /\bterminal\b|\bsudo\b|\{command\}|powershell|línea de comandos|command line/i;
/** The lost recovery key, whose audience has one (BKP-2.11). */
const LOST_KEY = "recovery-key.lost.";

test("exp_1_2 no page asks for a terminal, but for a recovery key that was lost", () => {
  const keys = Object.keys(english) as (keyof typeof english)[];
  const asking = keys.filter((key) => [EN, ES].some((texts) => TERMINAL.test(texts.say(key))));
  expect(asking.length).toBeGreaterThan(0);
  expect(asking.filter((key) => !key.startsWith(LOST_KEY))).toEqual([]);
});
