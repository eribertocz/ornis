/** What the page of the versions says. */

import type { Versions } from "../../generated/interface";
import type { Fact } from "./address";
import { shown } from "./shown";
import { isTextKey, type Texts } from "./texts";
import { dayOf } from "./time";

/** The page. */
export interface VersionsView {
  readonly title: string;
  readonly installed: string;
  readonly parts: readonly Fact[];
  readonly steps: readonly string[];
  readonly download: string;
}

/** What the page says. */
export function versionsView(versions: Versions, texts: Texts): VersionsView {
  return {
    title: texts.say("home.versions-hint", { version: versions.row }),
    installed: texts.say("versions.installed", { day: dayOf(versions.installed) }),
    parts: versions.parts.map(({ service, name, version }) => {
      const key = `versions.${service}`;
      return { name: isTextKey(key) ? texts.say(key) : shown(name ?? service), value: shown(version), tone: "plain" };
    }),
    steps: [texts.say("versions.how-1"), texts.say("versions.how-2"), texts.say("versions.how-3")],
    download: versions.download,
  };
}
