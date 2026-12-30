/** The order of the document that each command gives, and the word that follows one that was confirmed. */

import type { Confirmed } from "../../generated/interface";
import type { Details, OrderName } from "../client/client";
import type { Command } from "./command";
import { roleName } from "./roles";
import type { Texts } from "./texts";

/** An order with what it needs. */
export interface Ordered {
  readonly name: OrderName;
  readonly details: Details;
}

/** The order of a command; null for one that only asks a question. */
export function orderOf(command: Command): Ordered | null {
  switch (command.do) {
    case "give": {
      const { order: name, path, body } = command;
      return { name, details: { ...(path === undefined ? {} : { path }), ...(body === undefined ? {} : { body }) } };
    }
    case "back-up":
      return { name: "startBackup", details: {} };
    case "start-service":
      return { name: "startService", details: { path: { service: command.service } } };
    case "answer-notice":
      return { name: "answerNotice", details: { path: { notice: command.notice }, body: { answer: command.answer } } };
    case "open-devices":
      return { name: "openToDevices", details: {} };
    case "review-record":
      return { name: "reviewRecord", details: { body: { head: command.head } } };
    case "uninstall":
      return { name: "uninstall", details: {} };
    default:
      return null;
  }
}

/** The word below the page once an order is done, by its operation; empty when its page says it (ADM-1.8). */
export function doneWord({ operation, parameters }: Pick<Confirmed, "operation" | "parameters">, texts: Texts): string {
  const name = parameters["name"] ?? "";
  switch (operation) {
    case "changeRole":
      return texts.say("people.changed", { name, role: roleName(parameters["role"], texts) });
    case "confirmAdministrator":
      return texts.say("people.changed", { name, role: texts.say("role.administrator") });
    case "deactivatePerson":
      return texts.say("people.deactivated-done", { name });
    case "activatePerson":
      return texts.say("people.activated-done", { name });
    case "removePerson":
      return texts.say("people.removed-done", { name });
    case "changeBackupSettings":
      return texts.say(parameters["folder"] === undefined ? "keep.saved" : "keep.folder-done");
    case "chooseSeals":
      return texts.say(parameters["choice"] === "off" ? "seals.turned-off" : "keep.saved");
    case "deleteArchive":
      return texts.say("restore.archive-deleted");
    case "giveRegistrationLink":
    case "inviteAgain":
    case "makeRecoveryKey":
    case "addPasskey":
      return "";
    default:
      return texts.say("progress.done");
  }
}
