/** What the page of a new link says: the guide first, and then the link (ACS-6.2). */

import type { Invitation, NewPerson } from "../../generated/interface";
import { fingerprintGroups, type GuideCode } from "./address";
import type { Give } from "./command";
import { roleName } from "./roles";
import { shown } from "./shown";
import type { Run, Texts } from "./texts";

/** The page of a link that was just made. */
export interface InvitationView {
  readonly title: string;
  readonly lead: string;
  /** Null when no device has to install a certificate: then the link is all there is. */
  readonly guide: { readonly how: readonly Run[]; readonly code: GuideCode; readonly fingerprint: readonly string[] } | null;
  readonly code: GuideCode;
  /** The whole invitation as it is copied, in its order: the guide, the code to compare and the link. */
  readonly letter: string;
  readonly hello: string;
  readonly link: string;
  readonly mailed: string;
}

const firstName = (name: string): string => shown(name).split(/\s+/u)[0] ?? "";

/** The text that is copied: lines, because it goes to a message of another program. */
function letterOf(invitation: Invitation, hello: string, texts: Texts): string {
  const { guide, link } = invitation;
  if (guide === null) return [hello, `${texts.say("invitation.create")}\n${texts.say("invitation.create-how")}\n${link}`].join("\n\n");
  return [
    hello,
    `1. ${texts.say("invitation.set-up")}\n${texts.say("invitation.set-up-how")}\n${guide.address}`,
    `2. ${texts.say("invitation.compare-when")}\n${guide.fingerprint}`,
    `3. ${texts.say("invitation.create")}\n${texts.say("invitation.create-how")}\n${link}`,
  ].join("\n\n");
}

/** What the page says; `network`, the name of the network of the computer of Ornis. */
export function invitationView(invitation: Invitation, organization: string, network: string | null, texts: Texts): InvitationView {
  const { name, guide, kind } = invitation;
  const again = kind === "registration";
  const role = roleName(invitation.role, texts);
  const hello = texts.say("invitation.hello", { name: firstName(name), organization });
  return {
    title: texts.say(again ? "invitation.title-again" : "invitation.title", { name }),
    lead: texts.say(again ? "invitation.lead-again" : "invitation.lead", { role }),
    guide: guide && {
      how: texts.runs("invitation.prepare-how", { network: network ?? texts.say("console.network.unnamed") }),
      code: { rows: guide.code, address: guide.address, label: texts.say("invitation.guide-qr") },
      fingerprint: fingerprintGroups(guide.fingerprint),
    },
    code: { rows: invitation.code, address: "", label: texts.say("invitation.qr") },
    letter: letterOf(invitation, hello, texts),
    hello,
    link: invitation.link,
    mailed: invitation.mail === null ? "" : texts.say("invitation.sent", { mail: invitation.mail }),
  };
}

/** An address of mail, as far as a page can tell: only a mail that arrives proves it. */
const MAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/u;

/** What is wrong with a name; empty when nothing is. */
export const nameProblem = (name: string, texts: Texts): string => (name.trim() === "" ? texts.say("field.name-empty") : "");

/** What is wrong with an address of mail, which nobody has to give. */
export const mailProblem = (mail: string, texts: Texts): string =>
  mail.trim() === "" || MAIL.test(mail.trim()) ? "" : texts.say("invite.mail-wrong");

/** The order that invites. */
export const inviteCommand = ({ name, mail, role, auditor }: NewPerson & { readonly mail: string }): Give => ({
  do: "give",
  order: "invitePerson",
  body: { name: name.trim(), mail: mail.trim() === "" ? null : mail.trim(), role, auditor },
});
