/** What a button does. A screen only hands it to the console, which decides what follows. */

import type { NoticeAnswer } from "../../generated/interface";
import type { OrderName } from "../client/client";
import type { Question } from "./dialogs";
import type { Path } from "./pages";

/** An order of the document, with what follows once it is done. */
export interface Give {
  readonly do: "give";
  readonly order: OrderName;
  readonly path?: Readonly<Record<string, string>>;
  readonly body?: unknown;
  readonly after?: After;
}

/** What follows an order that is done. */
export interface After {
  /** The page that opens. */
  readonly to?: Path;
  /** The word below the page. */
  readonly say?: string;
  /** The order that undoes it. */
  readonly undo?: Give;
}

/** An order or a question that a button gives. */
export type Command =
  | Give
  | { readonly do: "ask"; readonly question: Question }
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
  /** The words while its order is on its way, when they are others. */
  readonly waiting?: string;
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

/** A command that asks a question first. */
export const ask = (question: Question): Command => ({ do: "ask", question });
