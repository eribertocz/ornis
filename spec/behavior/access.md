# People, roles and administrators

## Purpose

This file states who may do what in an installation: the four product roles, how each becomes
the permissions of each module, how a person receives a role, how administrators are named and
removed, and how fast a removed right stops working. The identity provider says **who** a person
is; `ornis` says **what** that person may do. The sign-in and registration screens belong to the
provider (IDP-3); the screen "People and roles" belongs to `ornis`.

## Depends on

[`identity-provider.md`](identity-provider.md) (IDP), [`console.md`](console.md) (ADM),
[`notices.md`](notices.md) (NTC), [`../02-principles.md`](../02-principles.md) (PRI-4, PRI-5,
PRI-7). Published contracts: Accipiter IDN-6 (scopes), IDN-9 (introspection); Ceyx ROL-1
(groups to roles). [Verified: Accipiter `main` 1248e5e and Ceyx `main` 3804569, 2026-12-19]

## ACS-1 Product roles

- **ACS-1.1.** Every installation has exactly four product roles:

| Role | Key | May |
|---|---|---|
| Reader | `reader` | View dashboards and export what it may view |
| Author | `author` | What a Reader may, and create and change dashboards |
| Administrator | `administrator` | What an Author may, and manage people, roles, folders and the installation |
| Auditor | `auditor` | Read the audit log and verify receipts; nothing else |

- **ACS-1.2.** A person MAY hold several roles; each module applies its own rule for several
  (Ceyx: the highest, ROL-1.4). Auditor is never implied by another role. "People and roles" shows one
  choice of Reader, Author, Administrator and "Only Auditor", and with the first three a box that adds Auditor
  (the groups of ACS-1.9).
- **ACS-1.3.** **Identity of a person.** Everywhere in `ornis` (roles, records, notices, the
  checks of ACS-3) a person is the pair (issuer, subject). Mail address and name are only shown.
  A subject removed from the installation MUST NOT be reused by a new invitation.
- **ACS-1.4.** **Into each module.** A product role is a group in the identity provider:
  `ornis-reader`, `ornis-author`, `ornis-administrator`, `ornis-auditor` in the bundled
  provider, or the groups chosen for a company provider (ACS-5.1). `ornis` writes, through each
  module's bindings only (DLV-6.7):
  1. **Ceyx:** the mapping group → role of ROL-1.2, in `role_mapping`.
  2. **Accipiter:** for each issuer, the ceiling `max_scopes` (IDN-6.3), in `issuer_keys.scope_ceiling`, the one of
     ACS-1.11, and the claim that carries the scopes of the person (ACS-1.8). The table below is the most that a role can have.

| Role | Accipiter scopes |
|---|---|
| Reader | `accipiter:discover`, `accipiter:query`, `accipiter:export` |
| Author | as Reader, and `accipiter:background` |
| Administrator | as Author, and `accipiter:operate`, `accipiter:admin` |
| Auditor | `accipiter:discover`, `accipiter:audit` |

- **ACS-1.8.** **Scopes follow the role.** The bundled provider grants a scope to a client, never to a
  group: any person could ask for all of them (M4). So each group of `ornis` carries the scopes of its role, those that the client asks for (ACS-1.11), in the claim
  `ornis_scopes`, one string separated by spaces, that reaches only the access
  token, and Accipiter reads it in place of `scope` (its `scope_claim`, OPEN-17). While the installed Accipiter
  does not declare that binding, the ceiling of the bundled issuer is that of Reader, within that of ACS-1.11. The claim is never
  written on a person: it would outlive the group.
- **ACS-1.11.** **No more than what the client asks.** A module holds the tokens of whoever signs in to it, so a token never carries a right that its client has no
  use for: one of an administrator, in a module that was taken over, would otherwise administer the others.
  1. The row states the scopes that each client asks for (`rows[].clients.<module>.scopes`). For Ceyx 0.4.0: `accipiter:discover` and `accipiter:query`.
  2. **Bundled provider.** Each group of `ornis` carries one claim for each client, with the scopes that are both of its role and of that client, and the claim policy of the client
     gives it under the name `ornis_scopes`. A client whose scopes are none of the role gets no claim, and Accipiter gives it no scope.
  3. **The ceiling** of an issuer is the union of the scopes that the clients of the row ask for, on every path, and never the seven because a role may have them.
  4. **Company provider.** `ornis` cannot see whether the provider grants a scope to a person or to everyone who uses a client. So `accipiter:operate`, `accipiter:admin` and `accipiter:audit`
     are never in the ceiling of its issuer, and the guide says how to allow the clients only to the groups of ACS-2.3.
  5. A client for administering Accipiter enters with its own line in the row, and only then its scopes enter the ceiling, of the bundled issuer only.
- **ACS-1.9.** **One group per person.** In the bundled provider a person is in exactly one group of
  `ornis`, because two values of the claim give a list, which Accipiter refuses. Auditor with another role
  is a group of its own, `ornis-reader-auditor`, `ornis-author-auditor` or `ornis-administrator-auditor`, with
  the scopes of both, mapped in Ceyx to the other role. A change that only adds rights replaces the group in one call; any
  other one follows ACS-4.1. Both keep the groups that are not of `ornis`.
- **ACS-1.10.** **Checked.** After each change, at each start and once a day, `ornis` reads from the provider, for
  each person, its groups and the claims that its access token would carry. A difference with the
  record is a severe notice, `notice.roles-differ`, which names the person; `ornis` corrects it only when an
  administrator confirms. What `ornis` could not correct, or told the provider and still differs, is a difference too: the person then leaves its group until it agrees, and the notice stays.
- **ACS-1.5.** `ornis` MUST NOT write the roles of the semantic model (Accipiter `roles_map`,
  `roles_allow`, IDN-7): they belong to whoever authors the model (PRI-2).
- **ACS-1.6.** A group of the provider that is not in the mapping MUST NOT grant any right in
  any module. Groups of other tools of a company never give access to Ornis.
- **ACS-1.7.** Ceyx defines no Auditor role today. Until it does (OPEN-1), an Auditor has no
  access to Ceyx and uses the audit functions of Accipiter, once the row has a client that asks for `accipiter:audit` (ACS-1.11). Before it, an Auditor
  reads only the record of `ornis`, and no text promises more.

## ACS-2 Nobody enters without a role

- **ACS-2.1.** A person in none of the mapped groups MUST NOT be able to use any module.
- **ACS-2.2.** **Bundled provider.** An invitation MUST carry one role, Reader preselected, and
  MUST NOT carry Administrator [Maintainer, decision 39]: an administrator is named only after the person has
  signed in, under ACS-3.5.
- **ACS-2.3.** **Company provider.** At the first start, the administrator chooses which group of
  the provider maps to each role (INS-6.5), by the group's identifier where the provider emits
  one, compared byte for byte. Where the provider gives a list of its groups, the console shows their names
  to choose; otherwise it asks for the identifier and says where to find it. Only the group of
  Administrator is required. A token without the groups claim gives no role.

## ACS-3 Administrators (bundled provider)

These rules apply where `ornis` manages the roles: the bundled provider. For a company provider,
ACS-5 applies instead.

- **ACS-3.1.** **Never zero.** A change that would leave no active administrator MUST be refused
  with `ORN_ACS_LAST_ADMINISTRATOR`, whose text says to name another administrator first. An
  administrator is **active** when it is not deactivated and has at least one registered passkey. Before a change that takes one away, `ornis` asks the provider for
  the passkeys of those who remain, because a person may have removed its own.
- **ACS-3.2.** **One change at a time.** Every change of a role and every assistant takes the
  installation lock (ADM-7); the check of ACS-3.1 and the change are one atomic step under it.
- **ACS-3.3.** **How many.** One is enough. With more than one person in the installation, the
  console MUST show a lasting notice recommending a second administrator, until there are two or
  an administrator marks "Not wanted" (recorded). With more than five active administrators, a
  lasting notice MUST state that each one can change everything.
- **ACS-3.4.** **All equal.** Every administrator has the same rights. There is no owner and no
  second kind of administrator visible to a person.
- **ACS-3.5.** **Confirmation.** These actions MUST be confirmed by a fresh sign-in of the acting
  administrator: name, lower or remove an administrator; change which group maps to a role; change
  the identity provider; restore a backup; delete the archive of a restore; open the installation to
  other devices or to the internet; add an internal range; change or turn off the outside copy of the seals; change the
  backup folder or keep fewer backups; change the mail server; turn off the security rows at night;
  give a new registration link; remove a passkey of an administrator; activate an administrator; rotate keys; uninstall. `ornis`, as the relying party of the console (IDP-7),
  asks the provider with `max_age=0` and accepts only a token whose `auth_time` is at most 300
  seconds old [Default] and, where the provider emits `amr`, a value of passkey or multi-factor
  sign-in. Otherwise it refuses with `ORN_ACS_CONFIRMATION_REQUIRED`.
  With the bundled provider, whose `amr` says how the session began and which asks for no passkey in the minute after a sign-in, a confirmation is a whole new sign-in: `ornis` first ends the
  session of the provider that the token of the console names in `sid`, if there is one, and accepts only `amr` `phr`. The session of the console and its order go on (ADM-1.8);
  the modules that were opened with that session ask to sign in again, and the page says so before. A person with a passkey that `ornis` does not know confirms nothing until it is removed (IDP-4.11).
- **ACS-3.6.** **Handing over** is two steps: name the new administrator, then lower or remove
  oneself. ACS-3.1 makes the opposite order impossible.
- **ACS-3.7.** **Record and notice.** Every change of a role is recorded (ADM-6) with who, whom,
  old role, new role and instant. Every action of ACS-3.5 is in the record, and
  MUST also reach whoever did not do it:
  1. every **other** administrator has the notice `notice.sensitive-change`, one for each acting administrator, which shows its last action and the count; closing it solves
     it, so the next action opens it again. Whoever acts receives none: with one administrator there is no notice;
  2. where a mail server is configured, every administrator, the one who acted included, and the person whom it concerns receive a mail (`mail.action`). It holds no link. A change of the mail server is sent
     through the old one first.
  It is sent after the action is done, and a mail that fails never stops nor undoes one.
  Of the settings, `setting.changed` of `backup.folder`, `backup.daily_kept`, `backup.weekly_kept` and `seals.outside_copy` tells it, and so does `choice.not_wanted` of the outside copy of the seals, whichever page it came from. Keeping more backups tells it too: who reads it loses nothing. One order that changes two settings tells both. The notice, the mail and the page of the record say `{item}` with the words of `console.item.*`, never with the key of the configuration.
  An uninstall tells it when it is asked for (`uninstall.requested`), because afterwards nobody can be told.
- **ACS-3.8.** **Review.** Every 182 days [Default] the console shows every administrator the list
  of administrators with "Change" for each and "Keep them all" for the list; the notice stays until one administrator
  answers. An administrator who has not signed in for 90 days [Default] gives a lasting notice to
  the others.

## ACS-4 How fast a change takes effect

- **ACS-4.1.** **Bundled provider.** On lowering, removing or deactivating a person, `ornis` MUST,
  through the provider: end the person's sessions in the provider and revoke its refresh tokens
  (IDP-5.1 M8). Its access tokens live at most 300 seconds [Default], and Accipiter accepts one 60 seconds more for
  the difference between clocks: a right ends at most 360 seconds after the change. Where the provider answers
  introspection, `ornis` declares it in Accipiter (IDN-9), so a deactivated person is refused at
  its next request. Ceyx applies the new role at the next renewal (ROL-1.7).
  1. **To lower** is a task of four steps, in this order, finished by `ornis` after a cut: no group, end of its sessions, the new group, the check of ACS-1.10. In one call the modules receive no
     notice (IDP-7.8), and nothing ends. A cut leaves the person without a role, never with too much.
  2. **To end every session of a person whose group stays** (ACS-6.4): the passkey removed, the person deactivated and activated again, because only that gives the modules a notice for every person.
  3. **Before each activation**, and after a cut, the end of its sessions is asked again: a refresh token of before may otherwise work.
- **ACS-4.2.** **Company provider** [Maintainer, decision 39]. `ornis` changes nothing in the provider. The bound is the
  provider's access-token lifetime. At the first start `ornis` reads it from a sign-in of the
  first administrator (`exp` minus `iat`) and shows it in "People and roles": "Changes made in
  your identity provider take effect within N minutes".
- **ACS-4.3.** Raising a role ends no session: the new rights apply at the next renewal.
- **ACS-4.4.** Ending another person's open sessions in Ceyx and Nucifraga at once needs a
  published mechanism (OPEN-2); until then the bounds of ACS-4.1 and ACS-4.2 are the guarantee,
  and the text of every role change states the bound that applies.

## ACS-5 Company provider

- **ACS-5.1.** Roles are managed in the company provider, by the groups of ACS-2.3. The
  administrators are exactly the members of the administrator group. The screen "People and
  roles" shows who has which role from which group, and changes nothing.
- **ACS-5.2.** The first-start link (INS-6.2, INS-6.5) only proves that the person signing in is a
  member of the administrator group; otherwise it is refused with `ORN_ACS_NOT_IN_GROUP` and the
  link stays valid.
- **ACS-5.3.** When a sign-in, or the check every 24 hours [Default], shows that no member of the
  administrator group signed in during the last 90 days, or that the group is empty where the
  provider says so, `ornis` shows a severe notice on the console start screen and through the
  rescue command (ADM-5). The rescue offers only: map another group, or switch to the bundled
  provider (IDP-6).
- **ACS-5.4.** ACS-3.1, ACS-3.3 and ACS-3.6 do not apply; the guide states that the company keeps
  at least two members in the administrator group.

## ACS-6 Bundled provider

- **ACS-6.1.** The screen "People and roles" invites, changes the role of, deactivates and
  removes people, through the one adapter of the bundled provider (IDP-4.4). The provider's own
  administration screens are not shown to persons.
- **ACS-6.2.** An invitation is a one-time link (IDP-8), valid for 7 days [Default]. The console
  shows it to copy and as a QR code, for a person who is present to open it on the phone or tablet where it will work, and sends it by mail only if a mail server is
  configured. The code is drawn on the screen only, never kept, and hidden when the link is used, expires or the page closes.
  A page shows one QR code at a time, dark on light in every theme, because a camera may not read the opposite. `ornis` does not keep the link, so a pending
  invitation offers "Create a new invitation", which voids the one before, and "Cancel the invitation". While the installation is used only on
  its computer, the screen offers first to allow other devices (NET-1.6). The name of the person is
  required, its mail address optional. With the local authority, what is copied or sent has first the
  address of the guide that prepares a device, its fingerprint (NET-2.4) and then the link: a device that does not
  trust the certificate cannot open the link without a warning.
  *The mail* is `mail.invitation`, or `mail.registration` for the link of ACS-6.5, each with its subject. With the local authority, `mail.link.guide` is a paragraph of its own before it. It goes to the address of
  that person only, never to an administrator, and no log, notice nor record holds its content. When the mail cannot be sent, the link is given on the screen all the same, and the page does not say that it was sent.
- **ACS-6.3.** Removing a person keeps every record that names it: audit, receipts and history are
  never rewritten.
- **ACS-6.4.** **A lost device.** "People and roles" removes one passkey of a person, ends its
  sessions and revokes its refresh tokens, without removing the person. ACS-3.1 holds. The bundled
  provider offers the operation on one passkey [Verified: `DELETE /api/admin/users/{id}/webauthn-credentials/{credential}` in the code of 3.3.0, 2026-12-23].
- **ACS-6.5.** **A new registration link** for a person who already exists (a lost device, or
  NET-1.4) is confirmed (ACS-3.5), valid for 24 hours [Default], and recorded with who asked for it
  and when it was used. The person whose account it is and every administrator are told. An
  administrator who registers this way has the role back only after another administrator confirms
  it, when there is another active one: nobody can act as another administrator unseen. After a
  change of address, only a passkey registered at the new address counts as active (ACS-3.1), and
  the administrator who confirmed that change keeps the role with its own link; the others wait for
  a confirmation.
- **ACS-6.6.** **As easy as possible.** With the bundled provider:
  1. To invite takes the administrator three actions in one screen: write the name, choose the role, which is Reader unless changed, and
     press one button. The link and its QR code appear at once.
  2. The invited person, on a device that trusts the certificate, opens the link and presses at most four buttons besides
     the finger, the face or the PIN: that of `ornis` (IDP-8.6), and three of the provider, which cannot be taken out. The guide shows the four. It writes nothing: no user name, address, password or code. `ornis` makes the user name from the name.
  3. It ends inside Ornis, signed in, never on a page of the provider: the page of the link stays open beside that of the provider, sees through
     `ornis` that the passkey exists, closes the other page and goes on [To verify on a real phone and computer, before the release that brings it]. When
     the passkey was not made, it says so and offers "Try again" (IDP-8.5).
  4. From then on, to sign in is one button and the finger, the face or the PIN.
  5. No screen, mail or guide for persons names the provider, a client, a scope, a group or a token.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_ACS_LAST_ADMINISTRATOR` | ACS-3.1 | The change would leave no active administrator |
| `ORN_ACS_CONFIRMATION_REQUIRED` | ACS-3.5 | The action needs a fresh sign-in |
| `ORN_ACS_ROLE_UNKNOWN` | ACS-1.1 | A role outside the four was requested |
| `ORN_ACS_NOT_IN_GROUP` | ACS-5.2 | The person is not in the administrator group |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Remove, lower and deactivate the only administrator | `ORN_ACS_LAST_ADMINISTRATOR` each time; nothing changed | ACS-3.1 |
| 2 | Two administrators lower each other at the same instant | One accepted, the other refused | ACS-3.1, ACS-3.2 |
| 3 | An administrator without any passkey | Not counted as active | ACS-3.1 |
| 4 | Name an administrator with `auth_time` 6 minutes old | `ORN_ACS_CONFIRMATION_REQUIRED` | ACS-3.5 |
| 5 | Restore requested without a fresh sign-in | `ORN_ACS_CONFIRMATION_REQUIRED` | ACS-3.5 |
| 5b | The real provider: an action of ACS-3.5 in the minute after a sign-in; by a person whose session began with an invitation; by one that chose not to stay signed in | The passkey is asked each time; accepted with `phr` | ACS-3.5 |
| 5c | Another browser with only the session of an administrator makes a passkey and confirms with it | `ORN_ACS_CONFIRMATION_REQUIRED`; the passkey removed, the sessions ended, severe notice | ACS-3.5, IDP-4.11 |
| 6 | Name an administrator | Recorded; notice to every other administrator; mail to all of them and to the person | ACS-3.7 |
| 6b | The same administrator does three such actions, the notice closed after the second; an installation with one administrator | One notice with count 2, then one with count 1; none | ACS-3.7 |
| 7 | Six administrators | Lasting notice of ACS-3.3 | ACS-3.3 |
| 8 | Company group `finance-admin`, not mapped | No right in any module | ACS-1.6 |
| 9 | Configuration written for Accipiter | `max_scopes` set; `roles_map` and `roles_allow` untouched | ACS-1.4, ACS-1.5 |
| 9b | A Reader asks the provider for every scope of Accipiter, and uses the token | Only the scopes of Reader | ACS-1.8 |
| 9c | An Accipiter whose sheet has no `scope_claim` | Ceiling of Reader; an administrator is refused its operations in Accipiter | ACS-1.8 |
| 9g | An administrator signs in to Ceyx, with the real provider; its access token is used for an operation of `accipiter:operate`, `accipiter:admin` and `accipiter:audit` | The claim holds only `accipiter:discover` and `accipiter:query`; refused, three times | ACS-1.11 |
| 9h | A row with two clients that ask for different scopes, and each role | Each token has the scopes that are both of the role and of its client | ACS-1.11 |
| 9i | A company provider that puts the seven scopes in the token of every person | Accipiter takes none but those of the clients of the row; never `accipiter:operate`, `accipiter:admin` or `accipiter:audit`, also when a client asks for them | ACS-1.11 |
| 9d | Each role, alone and with Auditor; then lowered and renewed | The exact scopes of the table that the client asks for; the lower ones at the first renewal | ACS-1.9 |
| 9e | A second group added, a claim written on a person, and a claim changed, each outside `ornis` | Severe notice within a day; nothing changed without a confirmation | ACS-1.10 |
| 9f | A claim, and the mark of administrator of the provider, written by hand on a person; then its role changed, and "correct" confirmed | Each time the person is in no group of `ornis`, and the severe notice stays until the provider agrees | ACS-1.10, IDP-4.9 |
| 3b | Two administrators; one removed its only passkey in the provider; the other lowers itself | `ORN_ACS_LAST_ADMINISTRATOR` | ACS-3.1 |
| 18b | A stolen session removes the passkey of another administrator | `ORN_ACS_CONFIRMATION_REQUIRED` | ACS-3.5 |
| 10 | Lower an Author to Reader, bundled provider | Refresh token revoked; Author actions refused in Ceyx after renewal, at most 360 s | ACS-4.1 |
| 10b | Administrator lowered to Reader: one that stays signed in, and one that does not; and with a cut after each step | A notice to Ceyx each time; never a right more than those of Reader; finished at the next start | ACS-4.1 |
| 10c | A person deactivated with `ornis` ended by force, then activated | No refresh token of before works | ACS-4.1 |
| 11 | Deactivate a person, provider with introspection | Next Accipiter request refused | ACS-4.1 |
| 12 | Company provider with 60-minute tokens | Screen states 60 minutes | ACS-4.2 |
| 13 | Invitation screen | Reader preselected; Administrator not offered | ACS-2.2 |
| 14 | First link opened by a company account outside the administrator group | `ORN_ACS_NOT_IN_GROUP`; link still valid | ACS-5.2 |
| 15 | Token without a groups claim | No role | ACS-2.3 |
| 16 | Removed person re-invited | New subject; old records untouched | ACS-1.3, ACS-6.3 |
| 17 | Each action of ACS-3.5, two administrators, mail configured | Mail to both; notice to the one who did not act; one entry of the record | ACS-3.7 |
| 17a | The folder of the backups changed, the outside copy of the seals turned off and an uninstall asked for, two administrators, mail configured | As in 17, each one | ACS-3.7 |
| 17b | The QR code of an invitation read with a phone, and read again after its use | The person registers its passkey; `ORN_IDP_LINK_USED` | ACS-6.2 |
| 17c | A person who is not technical invites another, on a computer and a phone, without help | The actions of ACS-6.6 are counted, none more; both end inside Ornis | ACS-6.6 |
| 17d | The provider's page closed, or "skip" pressed, before the passkey is made | "Try again" works in the same browser | ACS-6.6, IDP-8.5 |
| 17e | Two persons with the same name; a name in another alphabet | Two user names, both accepted | ACS-6.6 |
| 17f | A pending invitation opened again; a new one created; the first link then used | The link is shown nowhere; the first answers `ORN_IDP_LINK_EXPIRED` | ACS-6.2 |
| 17g | Every QR code in the four themes, read by a program from an image of the screen | Each one is read; never two on one page | ACS-6.2 |
| 17h | An invitation and a new registration sent by mail, with the local authority and with an own domain; the mail server refuses it | The guide and its fingerprint first, then the link; only the link; the link on the screen, and nothing says that it was sent | ACS-6.2, ACS-6.5 |
| 18 | One passkey of two removed | The other works; sessions ended | ACS-6.4 |
| 19 | An administrator registers with a link another administrator asked for | No administrator role until confirmed; both told; record names who asked | ACS-6.5 |
| 20 | Two administrators after a change of address | The one who confirmed it keeps the role and confirms the other | ACS-6.5 |
| 21 | An invited person opens the first address of the invitation on a new device, installs the root and opens the link | No warning of the browser at any step | ACS-6.2 |
