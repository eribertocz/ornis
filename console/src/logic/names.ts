/** The assistant for a device that does not find Ornis by its name (NET-2.6). */

import type { Names } from "../../generated/interface";
import type { Give } from "./command";
import { PATHS, taskPath, type Page, type Path } from "./pages";
import type { Run, TextKey, Texts } from "./texts";

/** The systems of a computer that runs the line, each with the line that is its own. */
export const COMPUTERS = ["windows", "macos", "linux"] as const;
export type Computer = (typeof COMPUTERS)[number];

/** The names of the systems. */
export const COMPUTER_NAMES: Readonly<Record<Computer, TextKey>> = { windows: "guide.windows", macos: "names.macos", linux: "names.linux" };

/** A step: its title, what to do, and what to open or to copy. */
export interface NamesStep {
  readonly title: string;
  readonly how: readonly Run[];
  readonly address?: string;
  readonly line?: string;
}

/** What is tried first, because it changes nothing. */
export interface FirstStep {
  readonly how: readonly Run[];
  readonly address?: string;
}

/** The first page: the network, the VPN and the address that proves the way. */
export function firstSteps({ network, root }: Names, texts: Texts): readonly FirstStep[] {
  const connect = network === null ? texts.runs("names.connect-unnamed") : texts.runs("names.connect", { network });
  return [{ how: connect }, { how: texts.runs("names.vpn") }, { how: texts.runs("names.open"), address: root }];
}

/** The steps on a computer; none while the computer of Ornis has no address. */
export function computerSteps({ lines, root }: Names, system: Computer, texts: Texts): readonly NamesStep[] {
  if (lines === null) return [];
  const paste = system === "windows" ? "names.paste.windows" : "names.paste.unix";
  return [
    { title: texts.say("names.line"), how: [], line: system === "windows" ? lines.windows : lines.unix },
    { title: texts.say(`names.terminal.${system}`), how: texts.runs(`names.terminal.${system}-how`) },
    { title: texts.say("names.paste"), how: texts.runs(paste) },
    { title: texts.say("names.check"), how: [], address: root },
  ];
}

/** The steps in the router; none while the computer of Ornis has no address. */
export function routerSteps({ address, root }: Names, texts: Texts): readonly NamesStep[] {
  if (address === null) return [];
  return [
    { title: texts.say("names.router.open"), how: texts.runs("names.router.open-how") },
    { title: texts.say("names.router.reserve"), how: texts.runs("names.router.reserve-how", { address }) },
    { title: texts.say("names.router.add"), how: texts.runs("names.router.add-how", { address }) },
    { title: texts.say("names.router.check"), how: texts.runs("names.router.check-how"), address: root },
  ];
}

/** Whether a device arrived since `opened`, the instant of the first answer of the assistant (INS-5.5), which has whole seconds. */
export const hasArrived = ({ last_arrival: arrived }: Names, opened: string): boolean =>
  arrived !== null && Date.parse(arrived) >= Date.parse(opened);

/** The order that tells `ornis` which address a page of steps showed, so that it says when that one changes. */
export const shown = (address: string): Give => ({ do: "give", order: "showNames", body: { address } });

/** The way back from the assistant: to the page that the person came from, or to that of the address. */
export function wayBack(from: Page, texts: Texts): { readonly title: string; readonly to: Path } {
  if (from.name === "home") return { title: texts.say("app.back-home"), to: PATHS.home };
  if (from.name === "devices") return { title: texts.say("devices.title"), to: PATHS.devices };
  if (from.name === "task") return { title: texts.say("devices.title"), to: taskPath(from.task) };
  return { title: texts.say("address.title"), to: PATHS.address };
}
