/** What follows the group that a person types of a new recovery key (BKP-2.2, BKP-2.5). */

import type { RecoveryKeyChanged } from "../../generated/interface";
import type { Console } from "./console";
import { changedWord } from "./keys";
import { PATHS } from "./pages";

/**
 * Puts the new key in force. What is wrong with the group, to be said beside it; empty when there is
 * another page, or when the page says why at its head.
 */
export async function confirmGroup(console: Console, group: string): Promise<string> {
  const outcome = await console.carry({ do: "give", order: "confirmRecoveryKey", body: { group } });
  const texts = console.texts.get();
  if (outcome.kind === "done") {
    const changed = outcome.given as RecoveryKeyChanged | undefined;
    console.show(PATHS.other);
    console.tell(changedWord(changed?.earlier_folders ?? [], texts));
    return "";
  }
  if (outcome.kind === "problem" && outcome.problem?.text === "error.recovery-key-group") {
    return `${texts.say("error.recovery-key-group.happened", outcome.problem.parameters)} ${texts.say("error.recovery-key-group.next")}`;
  }
  console.explain(outcome, null);
  return "";
}

/** Nobody confirmed the new key and its page closes: `ornis` forgets it too, and the one in use stays. */
export const forgetKey = (console: Console): void => void console.carry({ do: "give", order: "forgetRecoveryKey" });
