/** The questions that the console asks before an action with an effect (EXP-3.2). */

import { command, type Action, type Command, type Give } from "./command";
import type { Texts } from "./texts";

/** A question: its effect, and the button that goes on. */
export interface Question {
  readonly title: string;
  readonly effects: readonly string[];
  /** The small note that a fresh sign-in comes next; empty when none does. */
  readonly note: string;
  readonly go: Action;
  /** The words of the button while the order is on its way. */
  readonly waiting: string;
  /** Whether "Cancel" receives the focus first: for what removes something. */
  readonly careful: boolean;
}

/** What a question of a page is made of. */
interface Asked {
  readonly title: string;
  readonly effects: readonly string[];
  readonly go: string;
  readonly give: Give;
  /** Whether a fresh sign-in comes next (ACS-3.5). */
  readonly confirms: boolean;
  readonly danger?: boolean;
}

/** A question before an order of a page (EXP-3.2). */
export function questionBefore({ title, effects, go, give, confirms, danger = false }: Asked, texts: Texts): Question {
  return {
    title,
    effects,
    note: confirms ? texts.say("console.confirmation.sign-again") : "",
    go: command(go, give, danger ? "danger" : "primary"),
    waiting: texts.say(confirms ? "devices.dialog-waiting" : "devices.preparing"),
    careful: danger,
  };
}

/** The question of a command; null for one that acts at once. */
export function questionOf(asked: Command, texts: Texts): Question | null {
  const confirm = { note: texts.say("console.confirmation.sign-again"), waiting: texts.say("devices.dialog-waiting") };
  switch (asked.do) {
    case "ask":
      return asked.question;
    case "ask-back-up":
      return {
        title: texts.say("console.backup.pause.title"),
        effects: [asked.minutes === null ? texts.say("console.backup.pause.unknown") : texts.say("console.backup.pause.minutes", { minutes: asked.minutes })],
        note: "",
        go: command(texts.say("backups.now"), { do: "back-up" }, "primary"),
        waiting: texts.say("devices.preparing"),
        careful: false,
      };
    case "ask-devices": {
      const { network } = asked;
      const effect = network === null ? texts.say("console.devices.confirm-unnamed") : texts.say("devices.dialog", { network });
      const go = command(texts.say("devices.dialog-ok"), { do: "open-devices" }, "primary");
      return { title: texts.say("devices.dialog-title"), effects: [effect, texts.say("address.open-stops")], ...confirm, go, careful: false };
    }
    case "ask-review":
      return {
        title: texts.say("console.record.review.title"),
        effects: [texts.say("console.record.review.effect")],
        note: "",
        go: command(texts.say("console.record.review"), { do: "review-record", head: asked.head }, "primary"),
        waiting: texts.say("devices.preparing"),
        careful: false,
      };
    case "ask-uninstall":
      return {
        title: texts.say("uninstall.title"),
        effects: [texts.say("uninstall.effect"), texts.say("uninstall.kept")],
        ...confirm,
        go: command(texts.say("other.uninstall"), { do: "uninstall" }, "danger"),
        careful: true,
      };
    default:
      return null;
  }
}
