/** What "People and roles" says, and what each of its buttons orders (ACS-3, ACS-6). */

import type { OwnPasskeys, Passkey, People, PendingInvitation, Person, RoleChange } from "../../generated/interface";
import { ask, command, lead, type Action, type Command, type Give } from "./command";
import { questionBefore } from "./dialogs";
import { PATHS, personPath, type Pages, type Path } from "./pages";
import { roleOf } from "./roles";
import { shown } from "./shown";
import type { Texts } from "./texts";
import { dayOf } from "./time";

const GROUPS = ["administrator", "author", "reader", "auditor"] as const;

/** A person of the list. */
export interface PersonRow {
  readonly key: string;
  readonly to: Path;
  readonly name: string;
  readonly you: boolean;
  readonly hint: string;
}

/** The page of the people. */
export interface PeopleView {
  readonly groups: readonly { readonly key: string; readonly title: string; readonly people: readonly PersonRow[] }[];
  /** Whether there is nobody else yet. */
  readonly alone: boolean;
  readonly invite: Action | null;
  readonly invitations: readonly PersonRow[];
  /** "Keep them all", while the administrators wait for their review (ACS-3.8). */
  readonly keep: Action | null;
}

/** What is said of a person besides its role. */
function standing(person: Person, texts: Texts): string {
  if (person.state === "deactivated") return texts.say("people.deactivated");
  if (person.state === "registering") return texts.say("people.registering");
  return person.state === "waits" ? texts.say("people.waits") : "";
}

const joined = (...words: readonly string[]): string => words.filter((one) => one !== "").join(" · ");

function row(person: Person, texts: Texts): PersonRow {
  const { person: key, name, you } = person;
  return { key, to: personPath(key), name: shown(name), you, hint: joined(roleOf(person, texts), standing(person, texts)) };
}

/** The own row first, and then by the name. */
const inOrder = (language: string) => (one: Person, other: Person): number =>
  Number(other.you) - Number(one.you) || one.name.localeCompare(other.name, language);

function pendingRow(invitation: PendingInvitation, texts: Texts): PersonRow {
  const role = roleOf(invitation, texts);
  const hint = invitation.expired ? texts.say("invitation.expired") : texts.say("people.pending-until", { role, day: dayOf(invitation.expires) });
  return { key: invitation.person, to: personPath(invitation.person), name: shown(invitation.name), you: false, hint };
}

/** What the page says. */
export function peopleView(people: People, pages: Pages, texts: Texts): PeopleView {
  const groups = GROUPS.map((role) => {
    const ofRole = people.people.filter((person) => person.role === role).sort(inOrder(texts.language));
    return { key: role, title: texts.say(`people.of.${role}`), people: ofRole.map((person) => row(person, texts)) };
  });
  const said: Give = { do: "give", order: "reviewAdministrators", after: { say: texts.say("people.administrators-kept") } };
  return {
    groups: groups.filter((group) => group.people.length > 0),
    alone: people.people.length === 1 && people.invitations.length === 0,
    invite: pages.has(PATHS.invite) ? lead(texts.say("home.invite"), PATHS.invite, "primary") : null,
    invitations: people.invitations.map((invitation) => pendingRow(invitation, texts)),
    keep: people.review ? command(texts.say("people.administrators-keep"), said) : null,
  };
}

/** A passkey, by the device where it is. */
export interface PasskeyView {
  readonly key: string;
  readonly icon: "monitor" | "smartphone" | "key-round";
  readonly title: string;
  readonly used: string;
}

/** What a passkey is called, and when it was last used. */
export function passkeyView({ passkey: key, device, name, last_used: used }: Passkey, texts: Texts): PasskeyView {
  const icons = { computer: "monitor", phone: "smartphone", security_key: "key-round" } as const;
  const known = name !== null && (device === "computer" || device === "phone");
  return {
    key,
    icon: device === null ? "key-round" : icons[device],
    title: known ? texts.say(`people.device.${device}`, { name }) : name === null ? texts.say("people.passkey") : shown(name),
    used: used === null ? texts.say("people.passkey-unused") : texts.say("people.last-used", { day: dayOf(used) }),
  };
}

/** The page of a person. */
export interface PersonView {
  readonly name: string;
  readonly lead: string;
  readonly passkeys: readonly PasskeyView[];
  readonly newLink: Command | null;
  /** Deactivate, or activate again. */
  readonly door: Action;
  readonly remove: Action;
  /** The confirmation of an administrator who registered again (ACS-6.5). */
  readonly confirm: Action | null;
}

const of = (person: Person): Readonly<Record<string, string>> => ({ person: person.person });
const administers = (person: Person): boolean => person.role === "administrator";

function door(person: Person, texts: Texts): Action {
  const { name } = person;
  const values = { name };
  const activate: Give = { do: "give", order: "activatePerson", path: of(person), after: { say: texts.say("people.activated-done", values) } };
  if (person.state === "deactivated") {
    const label = texts.say("people.activate");
    if (!administers(person)) return command(label, activate);
    const asked = { title: texts.say("people.activate-title", values), effects: [texts.say("people.activate-effect")], go: label, give: activate, confirms: true };
    return command(label, ask(questionBefore(asked, texts)));
  }
  // Undone with one press, but for an administrator, whose way back is another fresh sign-in.
  const after = { say: texts.say("people.deactivated-done", values), ...(administers(person) ? {} : { undo: activate }) };
  const give: Give = { do: "give", order: "deactivatePerson", path: of(person), after };
  const label = texts.say("people.deactivate");
  const effects = [texts.say("people.deactivate-effect")];
  return command(label, ask(questionBefore({ title: texts.say("people.deactivate-title", values), effects, go: label, give, confirms: administers(person), danger: true }, texts)));
}

function removal(person: Person, texts: Texts): Action {
  const values = { name: person.name };
  const label = texts.say("people.remove");
  const asked = {
    title: texts.say("people.remove-title", values),
    effects: [texts.say("people.remove-effect"), texts.say("people.remove-final")],
    go: label,
    give: { do: "give", order: "removePerson", path: of(person), after: { to: PATHS.people, say: texts.say("people.removed-done", values) } },
    confirms: administers(person),
    danger: true,
  } as const;
  return command(label, ask(questionBefore(asked, texts)), "danger");
}

/** The question before a new registration link (ACS-6.5). */
function newLink(person: Person, texts: Texts): Command {
  const give: Give = { do: "give", order: "giveRegistrationLink", path: of(person) };
  const title = texts.say("people.link-title", { name: person.name });
  return ask(questionBefore({ title, effects: [texts.say("people.link-effect")], go: texts.say("people.link-go"), give, confirms: true }, texts));
}

function confirmation(person: Person, texts: Texts): Action | null {
  if (person.state !== "waits") return null;
  const values = { name: person.name };
  const label = texts.say("people.confirm");
  const give: Give = { do: "give", order: "confirmAdministrator", path: of(person) };
  const asked = { title: texts.say("people.confirm-title", values), effects: [texts.say("people.confirm-effect", values)], go: label, give, confirms: true };
  return command(label, ask(questionBefore(asked, texts)), "primary");
}

/** What the page of a person says. */
export function personView(person: Person, texts: Texts): PersonView {
  return {
    name: shown(person.name),
    lead: joined(roleOf(person, texts), standing(person, texts)),
    passkeys: person.passkeys.map((passkey) => passkeyView(passkey, texts)),
    newLink: person.state === "deactivated" ? null : newLink(person, texts),
    door: door(person, texts),
    remove: removal(person, texts),
    confirm: confirmation(person, texts),
  };
}

/** What saving another role does: to name or to lower an administrator is asked first. */
export function roleCommand(person: Person, change: RoleChange, texts: Texts): Command {
  const values = { name: person.name, role: roleOf(change, texts) };
  const give: Give = { do: "give", order: "changeRole", path: of(person), body: change, after: { to: PATHS.people, say: texts.say("people.changed", values) } };
  const names = change.role === "administrator";
  if (names === administers(person)) return give;
  return ask(questionBefore({
    title: texts.say(names ? "people.name-title" : "people.lower-title", values),
    effects: [texts.say(names ? "people.name-effect" : "people.lower-effect")],
    go: texts.say("app.save-change"),
    give,
    confirms: true,
  }, texts));
}

/** The removal of the passkey of a lost device (ACS-6.4). */
export function lostCommand(person: Person, passkey: string, texts: Texts): Give {
  const lost = person.passkeys.find((one) => one.passkey === passkey);
  const device = lost === undefined ? texts.say("people.passkey") : passkeyView(lost, texts).title;
  return { do: "give", order: "removePasskey", path: { ...of(person), passkey }, after: { say: texts.say("people.lost-done", { device }) } };
}

/** The page of an invitation that nobody used yet. */
export interface PendingView {
  readonly name: string;
  readonly lead: string;
  readonly again: Action;
  readonly cancel: Action;
}

/** What the page of an invitation says. */
export function pendingView(invitation: PendingInvitation, texts: Texts): PendingView {
  const path = { person: invitation.person };
  const role = roleOf(invitation, texts);
  const cancelled = { to: PATHS.people, say: texts.say("pending.cancelled") };
  return {
    name: shown(invitation.name),
    lead: invitation.expired ? texts.say("invitation.expired") : texts.say("pending.lead", { role, day: dayOf(invitation.expires) }),
    again: command(texts.say("pending.again"), { do: "give", order: "inviteAgain", path }, "primary"),
    cancel: command(texts.say("pending.cancel"), { do: "give", order: "cancelInvitation", path, after: cancelled }, "danger"),
  };
}

/** The own passkeys (ADM-5.1). */
export const ownPasskeys = ({ passkeys }: OwnPasskeys, texts: Texts): readonly PasskeyView[] => passkeys.map((one) => passkeyView(one, texts));
