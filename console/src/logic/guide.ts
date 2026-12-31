/** The steps to install the certificate on each system (NET-2.4). */

import type { Address, Root } from "../../generated/interface";
import { fingerprintGroups, type GuideCode } from "./address";
import type { Run, Texts } from "./texts";

/** The systems that the guide shows. */
export const SYSTEMS = ["android", "windows"] as const;
export type System = (typeof SYSTEMS)[number];

/** A step: its title, what to do, and what to type or to compare. */
export interface GuideStep {
  readonly title: string;
  readonly how: readonly Run[];
  readonly address?: string;
  readonly fingerprint?: readonly string[];
  readonly then?: readonly Run[];
}

/** The guide of a system. */
export interface GuideView {
  readonly steps: readonly GuideStep[];
  readonly code: GuideCode;
  /** The notice that the system will show later, and that is normal. */
  readonly normal: { readonly title: string; readonly why: string } | null;
}

function compare(system: System, root: Root, texts: Texts): GuideStep {
  return {
    title: texts.say("guide.compare"),
    how: texts.runs(`guide.${system}.compare-how`),
    fingerprint: fingerprintGroups(root.fingerprint),
    then: texts.runs("guide.compare-stop"),
  };
}

function android(root: Root, network: string, texts: Texts): readonly GuideStep[] {
  return [
    { title: texts.say("guide.download"), how: texts.runs("guide.android.download", { network }) },
    { title: texts.say("guide.android.find"), how: texts.runs("guide.android.find-how") },
    { title: texts.say("guide.android.install"), how: texts.runs("guide.android.install-how") },
    compare("android", root, texts),
  ];
}

function windows(root: Root, network: string, texts: Texts): readonly GuideStep[] {
  return [
    { title: texts.say("guide.download"), how: texts.runs("guide.windows.download-how", { network }), address: root.address },
    { title: texts.say("guide.windows.open"), how: texts.runs("guide.windows.open-how") },
    { title: texts.say("guide.windows.place"), how: texts.runs("guide.windows.place-how") },
    compare("windows", root, texts),
    { title: texts.say("guide.windows.accept"), how: texts.runs("guide.windows.accept-how") },
  ];
}

/** The guide; null when no device has to install anything. */
export function guideView(address: Address, system: System, texts: Texts): GuideView | null {
  const { root } = address;
  if (root === null) return null;
  const network = address.network ?? texts.say("console.network.unnamed");
  const steps = system === "android" ? android(root, network, texts) : windows(root, network, texts);
  return {
    steps: [...steps, { title: texts.say("guide.open"), how: [], address: address.address, then: texts.runs("guide.open-how") }],
    code: { rows: root.code, address: root.address, label: texts.say("devices.qr", { address: root.address }) },
    normal: system === "android" ? { title: texts.say("guide.normal"), why: texts.say("guide.normal-why") } : null,
  };
}
