/** What a button does. A screen only hands it to the console, which decides what follows. */

import type { NoticeAnswer } from "../../generated/interface";
import type { Path } from "./pages";

/** An order or a question that a button gives. */
export type Command =
  | { readonly do: "back-up" }
  | { readonly do: "ask-back-up"; readonly minutes: number | null }
  | { readonly do: "start-service"; readonly service: string }
  | { readonly do: "answer-notice"; readonly notice: string; readonly answer: NoticeAnswer["answer"] }
  | { readonly do: "ask-devices"; readonly network: string | null }
  | { readonly do: "open-devices" }
  | { readonly do: "ask-review"; readonly head: string }
  | { readonly do: "review-record"; readonly head: string }
  | { readonly do: "ask-uninstall" }
  | { readonly do: "uninstall" };

/** The weight of a button. */
export type Weight = "primary" | "plain" | "ghost" | "danger";

/** A button: it leads to a page or gives a command. */
export interface Action {
  readonly label: string;
  readonly weight: Weight;
  readonly target: { readonly to: Path } | { readonly command: Command };
}

/** An action that leads to a page. */
export const lead = (label: string, to: Path, weight: Weight = "plain"): Action => ({ label, weight, target: { to } });

/** An action that gives a command. */
export const command = (label: string, given: Command, weight: Weight = "plain"): Action => ({
  label,
  weight,
  target: { command: given },
});
