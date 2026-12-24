/** What the console says when it could not read the installation. */

import type { ProblemView } from "./problem";
import type { Texts } from "./texts";

/** The error, without alarm: the dashboards do not depend on the console. */
export function unloadedView(texts: Texts): ProblemView {
  return {
    tone: "negative",
    icon: "circle-alert",
    happened: texts.say("unloaded.title"),
    why: texts.say("unloaded.why"),
    steps: [texts.runs("unloaded.1"), texts.runs("unloaded.2")],
    actions: [],
    code: "",
    identifier: "",
  };
}
