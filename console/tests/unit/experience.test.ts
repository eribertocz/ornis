import { expect, test } from "vitest";
import { EN, ES } from "./support";
import english from "../../catalog/en.json";

/** What only a terminal takes: a command, or the place where it is typed. */
const TERMINAL = /\bterminal\b|\bsudo\b|\{command\}|powershell|línea de comandos|command line/i;
/** The lost recovery key, whose audience has one (BKP-2.11), and the end of uninstalling on the computer itself (ADM-8.1). */
const ON_THE_COMPUTER = ["recovery-key.lost.", "uninstall.last-step."];

test("exp_1_2 no page asks for a terminal, but for what is done on the computer of Ornis itself", () => {
  const keys = Object.keys(english) as (keyof typeof english)[];
  const asking = keys.filter((key) => [EN, ES].some((texts) => TERMINAL.test(texts.say(key))));
  expect(asking.length).toBeGreaterThan(0);
  expect(asking.filter((key) => !ON_THE_COMPUTER.some((start) => key.startsWith(start)))).toEqual([]);
});
