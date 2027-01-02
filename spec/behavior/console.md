# Administration console, pauses and rescue

## Purpose

An administrator has one place. Day to day, the administration of the installation is the
section "Installation" inside Ceyx. `ornis` shows its own screens, on its own name, for the first
start, a pause and a rescue, and until the Ceyx host is in the row. This file states the console,
the rescue, the lock, uninstalling and the record of what `ornis` does.

## Depends on

[`experience.md`](experience.md) (EXP), [`access.md`](access.md) (ACS),
[`notices.md`](notices.md) (NTC), [`addresses.md`](addresses.md) (NET-4).
Published contract: the host contract of Ceyx (CON-20 to CON-23) and its design tokens.

## ADM-1 One place

- **ADM-1.1.** The console is shown only to administrators; auditors read the record (ADM-6.3). An auditor who is not an administrator enters at the record, which then has no way to the
  section "Installation". Whoever signed in may read its own session, change its language, ask for the outcome of its orders and sign out, without any role; a person
  without one of these two roles sees only a page that says so. A refusal of a page never makes the browser ask again without a wait.
- **ADM-1.2.** The console is served by `ornis` on its own name (NET-4.1). Ceyx does not know
  `ornis` (PRI-1): from the row whose Ceyx offers the host contract, Ceyx shows the section as one
  piece under that contract; actions that need a fresh sign-in (ACS-3.5) open the console on its
  own name, because no token reaches a piece (Ceyx CON-20.3).
- **ADM-1.3.** `ornis` is the relying party of the console (IDP-7.1).
- **ADM-1.4.** **Session of the console.** One `__Host-` cookie with `SameSite=Strict`, that ends
  after 30 minutes without use and 8 hours in all [Default]. A second `__Host-` cookie with
  `SameSite=Lax`, for 10 minutes, ties `state`, `nonce` and PKCE to the browser only while a sign-in
  is in progress, because the return from the provider comes from another site; `/signed-in` answers
  a page that goes on from the console's own origin. Every request that changes something is
  refused with `ORN_ADM_ORIGIN_REFUSED` unless its `Host` and its `Origin` are exactly those of the
  console and it carries the token of its session, because the other services share the site of the
  console under an own domain. Before every change the role is read again: from the provider through its adapter with the
  bundled one; with a company provider, the session renews its token when it ends (ACS-4.2) and
  stops when the new one lacks the administrator group. On the loopback listeners of INS-6.7 and
  ADM-5.3, the only `Host` and `Origin` accepted are `localhost` with their port, and the cookie has
  its own name.
  The requests that a page makes by itself say so, and do not count as use.
  *The renewal of a company provider.* The end is that of the access token (ACS-4.2), or of the ID token when the answer does not say it. With a refresh token, `ornis` renews at the first request after that end, takes the new token only when its issuer and subject are the same, and
  reads the role again from it. The session ends when there is no refresh token, and when the provider refuses or does not answer; the person signs in again. `ornis` asks for no `offline_access`, and keeps these tokens in memory only.
  When a token of the provider has no `auth_time`, its `iat`, of the same clock, takes its place as the moment of the sign-in that a later confirmation has to follow (ADM-1.8); a confirmation itself always needs its `auth_time` (ACS-3.5).
  *During a restore or an opening* nobody can be asked for the role: it is the one of the last request, only the progress of the task is read, and every order that needs a role is refused with `ORN_ADM_BUSY`. Closing the session and changing the language go on, and an order that was already accepted answers its outcome (ADM-1.7).
  *When a restore waits for a person* (BKP-5.6), the session that gave its order, and no other, reads what it asks, confirms the list of the people, and names or creates the administrator, with the role of its last request; each answer is an entry of the record; a list that is confirmed as it is, `administrators.reviewed` with the task of the restore. Any other
  session, also one of the same person, reads the progress alone and its orders are refused as above. When that session ends, or `ornis` starts again, the restore goes on waiting with the services held, and a new link goes on from there (ADM-5.3).
- **ADM-1.9.** **A sign-in that fails.** The browser itself opens `/sign-in`, `/signed-in`, `/confirmation` and `/sign-out`, so none of them answers a person with JSON. When one cannot go on, because the provider does not answer, the
  person cancelled, the attempt ended or its `state` is of another browser, it answers a small page of the server, without a script: `error.sign-in-failed` (the sketch `sign-in-failed`), the identifier of the request (ARC-4.1) and one link to begin again.
  It is in the language of the browser, shows nothing of its address nor of what the provider said, and never tries again by itself; the log has the reason. The status is `400` for a return that is refused and `500` for the rest.
  A confirmation that is refused goes back to the page of its order, which `takeConfirmed` tells that nothing changed (ADM-1.8); when the return belongs to no session, it is the page above, and an order that waits is left as it was.
- **ADM-1.10.** **What is only in memory.** The sessions, the orders with their outcome, and the page of a task that ended are in no file. When `ornis` starts again, every person signs in again, and a new session never asks for the
  orders of an earlier one, so it says nothing about them: what was done is in the record.
  A person has at most 16 sessions [Default]: one more ends the oldest of that same person, and never one of another.
- **ADM-1.11.** **The language of a person.** `setLanguage` changes only what that person sees in that browser, and needs no role. One more `__Host-` cookie with `SameSite=Strict` keeps `en` or `es` for a year [Default], and nothing else; any
  other value is ignored. Without it, a session begins with `language` of the configuration, which is the one that the modules receive (EXP-4.4) and does not change.
- **ADM-1.12.** **"Not wanted" and its undo.** The entry `choice.not_wanted` has in `item` `second-passkey`, for its actor alone, `second-administrator` or `outside-copy`, for the installation. The undo writes the same entry with
  `outcome` `undone`, and the last one counts. For the second passkey the record is the only memory; the other two also change what already keeps them, `people.json` and `seals.outside_copy`, whose undo takes the key away. Neither needs a
  confirmation, because the notice exists only when there is nothing to turn off; when an outside copy is on, there is no such notice, and the order gives `404`.
- **ADM-1.7.** **An order is carried out once.** The browser gives each order an identifier of 128 random bits. `ornis` keeps it with its outcome for 24 hours [Default] and, when it comes again,
  answers that outcome and does nothing more. It keeps the identifier when the order arrives, before the lock and before any work, so the outcome of one that is still being handled is "pending", and that of a refused one
  has its code; the same identifier with another order, or from another session, is refused with `ORN_ADM_ORDER_REFUSED`. When an answer does not arrive, the browser asks for the outcome while it is pending, and never
  sends the order again by itself. It says that nothing changed only when `ornis` does not know the identifier. An order to sign out that has no answer yet covers the page at once and says that the session is not closed.
- **ADM-1.8.** **An order that needs a fresh sign-in** (ACS-3.5). `ornis` answers `ORN_ACS_CONFIRMATION_REQUIRED` and keeps that one order with the session for 5 minutes [Default]. After the sign-in it carries out exactly
  that order, once, and only when the person is the same, by issuer and subject, the sign-in is later than the order, and its `state` was made for that order. The clock of a company provider may differ from that of `ornis`: there, its
  `auth_time` must also be strictly later than that of the sign-in or confirmation that the session had before, so one that the person did not repeat never confirms. A second order takes the place of the one that waits.
  Nothing of it is in an address nor in the storage of the browser. Before the person goes to the provider, the page says what will be done.
  *Its answer.* The return goes to the page of the order, one of a closed list, and that page takes the answer. An answer that is shown once, as a one-time link or a new recovery key, stays in memory only, with that session alone, until the page takes it or 5 minutes pass [Default],
  and is given once; what ADM-1.7 keeps says that it was given, never what it held. A page that lost it offers to create another.
- **ADM-1.5.** Before the console is shown inside Ceyx (ADM-1.2), this file states how that piece is
  authenticated without a token; until then, the console is served only on its own name.
- **ADM-1.6.** **The progress of an upgrade is not lost.** Step 4 of UPG-1.10 ends the session of the console while the provider is stopped. So,
  before it, the browser that began the upgrade receives one more `__Host-` cookie with `SameSite=Strict`, which opens only the page of the progress and of
  the outcome, to read. `ornis` keeps `progress.json`, `{"version":1,"task":"<identifier>","sha256":"<sha256 of the cookie>"}`, until 1 hour
  after the task ends [Default].

## ADM-2 Section "Installation"

- **ADM-2.1.** By default it shows only "Everything works" and the last backup, and asks for
  attention only when needed, with one button for the exact step. **It never says so without knowing it:** "Everything works" needs every service in the state "works", at least one
  service, a check of less than 2 minutes ago, the last backup not failed, the certificate up to date and the connection with `ornis` alive. Without a recent check or without the connection,
  the head of the page is `console.home.unknown`; with any other of them missing, `console.home.attention`. While a page loads, and when a part of it is missing, no text says a state, in no theme and to no screen reader.
- **ADM-2.2.** It holds: the state of each piece; backups (last, next, "Back up now", "Restore");
  upgrades; growing (GRW); changing identity provider (IDP-6); the outside copy of the seals;
  certificates (devices, QR code, end dates); "People and roles" (ACS); "Rotate keys" (SEC-5);
  "Create diagnostic report"; "Pause"; "Uninstall". A task that the installed version does not have is
  not shown, not even disabled: upgrades and "Return to the previous version" come with UPG, growing with
  GRW, and changing identity provider with IDP-6.
- **ADM-2.5.** **No button without its place.** A row, a button or a link exists only when the page that it opens exists in that version. An address that the console
  does not have shows `console.missing-page.title`, with the way to the section "Installation".
- **ADM-2.6.** **The account.** The button of the account opens the name of the person, the language and "Sign out", which ends the session of the console and that of the provider.
- **ADM-2.7.** **The button of a notice** bears the title of the page of its place. With several severe notices, the first in the order of NTC-2.1 takes the head of the page, and
  the others follow it in the same form.
- **ADM-2.8.** **A service that does not answer** has the button `console.service.start-again`, which starts that service and no other. It is a task that holds the lock (ADM-7.1) and is no entry of the record, because it changes nothing of the installation; it ends when the service is ready, or fails with `ORN_PRC_SERVICE_DOWN` after the time of PRC-2.6. One that works, or that a hold or a pause keeps stopped (PRC-7.3), is not started. "Restore a backup" is offered there only for Ceyx (ADM-5.2).
- **ADM-2.3.** **State of a piece.** Every 30 seconds [Default] `ornis` runs its probe: green when it
  answers, yellow after one failure or when a notice of attention is open for it, red after three
  failures in a row or with a severe notice. The words beside the color are those of
  [`../reference/texts.md`](../reference/texts.md): a color never speaks alone (EXP-5).
- **ADM-2.4.** **Diagnostic report.** Versions, states, the checks of INS-5 and the last 1 000 log
  lines of each piece after `ornis` removes from them every token-shaped string, address query,
  mail address and IP address. It holds no configuration value and no secret. It is shown for
  review before it is saved.

## ADM-3 Pauses

- **ADM-3.1.** A task with a pause is scheduled from the section. At its hour, the administrator
  sees the progress on the console and every other person sees the page of NET-4.4 with "Under
  maintenance until HH:MM (zone)". When the task ends, Ceyx serves again.

## ADM-4 Ease

- **ADM-4.1.** Every task in at most 3 clicks (EXP-1.1); the test of EXP-1.5 before each release.

## ADM-5 Rescue

- **ADM-5.1.** **Second passkey and second administrator** are recommended (INS-6.6, ACS-3.3).
- **ADM-5.2.** **Ceyx does not start.** The console, and the rescue when nobody can sign in, shows the cause and two actions: "Return to the
  previous version" and "Restore a backup".
- **ADM-5.3.** **No administrator can sign in.** On the computer of the installation, an
  administrator of that computer runs `ornis rescue` in a terminal (an exception of EXP-1.2), or in
  the server door on the host. It starts a separate listener on loopback only and prints a one-time
  link (IDP-8) valid for 15 minutes; on a computer without a desktop, also the SSH line of INS-3.3. In
  every case it offers the two actions of ADM-5.2, which need no provider (BKP-5.2). With the bundled provider, the link creates a new administrator
  recorded as "created by rescue"; it never adds a passkey to an existing person. With a company
  provider, it adds only "Map another group" or "Switch to the bundled provider" (ACS-5.3).
- **ADM-5.4.** Every rescue is recorded, stamped with the seals (BKP-4.3), and sent as a severe
  notice to every administrator, by mail too where a mail server is configured.

## ADM-6 Record of `ornis`

- **ADM-6.1.** `ornis` keeps an append-only record of everything it changes: role changes, joins,
  upgrades, backups, restores, rescues, exposures, key rotations and choices marked "Not wanted".
  Each entry has the actor (issuer, subject), the action, the target and the instant, and never a
  secret or a business value.
- **ADM-6.2.** Each entry holds the SHA-256 of the previous one; the head is stamped with the seals
  (BKP-4.3).
- **ADM-6.3.** Administrators and auditors read it; nobody edits it.
- **ADM-6.4.** **The last entry.** `record-head.json`, `{"version":1,"entries":<n>,"head":"<sha256>"}`, is
  replaced after each entry, with the SHA-256 of that entry. At start, one entry more than it says is
  a power cut between both writes, and is accepted; any other difference is an altered record. This
  finds an accident or a careless change: against a person who can write both files, the proof is the
  stamp of ADM-6.2.
- **ADM-6.5.** **An altered record** never stops `ornis`: it goes on writing after the last entry,
  repairs and deletes nothing, and shows the severe notice `notice.record-altered`, solved only when an
  administrator marks it as reviewed, which is an entry of the record.
- **ADM-6.6.** **What a review covers.** Its entry holds in `target` the member `before`: the SHA-256 of every byte of the record
  before that entry. A review clears the alterations before it only while that value matches and the entry itself continues the chain, so a later
  change of any earlier byte is an alteration again. The number of an entry is that of its line; the number that an
  altered line states is never used to count. The order to review names what the person saw, the head that came with the page (ADM-6.4); when the record is no longer that one,
  but for whole entries that `ornis` added after it, nothing is reviewed, the answer is `ORN_ADM_ORDER_REFUSED` and the page shows the record as it is.
- **ADM-6.7.** **An unfinished last line** is what a power cut leaves, and is removed at start; but when it is a complete entry
  without its line end, it stays if it continues the chain, and otherwise the record is altered (ADM-6.5).
- **ADM-6.8.** **An entry of a later version.** An `action`, or a member of `target`, that this version does not know is no alteration when the entry
  has the form of the table and continues the chain. The names of both are keys: 1 to 64 characters among `a` to `z`, `0` to `9`, `.` and
  `_`; any other name is an alteration, so nothing else reaches a screen or a log. The entry is kept as it is, and the action is shown by its key. When it writes, `ornis` uses only
  those that it knows.

## ADM-7 Lock

- **ADM-7.1.** One installation-wide lock covers every assistant and every change of an
  administrator. A second request while it is held is refused with `ORN_ADM_BUSY`, naming the task
  running and its expected end.

## ADM-8 Uninstall

- **ADM-8.1.** "Uninstall" is confirmed (ACS-3.5) and begins in the console on its own name, not from inside Ceyx. **It ends on the computer of the installation.** The console makes the last
  backup and then shows `uninstall.last-step`, with the one step of that system: on Windows, "Ornis" in the installed apps; on Linux, `sudo ornis uninstall`. Whoever does it is an administrator of that
  computer, and the updater checks it (PRC-5.2, operation 5): so neither a stolen session nor an `ornis` that was taken over deletes an installation.
  The page of that task, once it ended well, is the one that shows it (the sketches `uninstall-last-step` and `uninstall-last-step-linux`), with the folder of the backup and only the step of the system of the installation.
  It never says that Ornis was uninstalled, and everything goes on working until that step is done. When the backup fails, the page says so and shows no step.
- **ADM-8.3.** **Begun on the computer.** That step works also without the console, for an installation whose console does not open. It first says when the last good backup was made and where it is, or that there is
  none, and asks once. On Windows, the entry of the installed apps does that step, elevated and with its question. Where the package is removed without
  a person who answers, by `apt`, by `dnf` or silently on Windows, a complete installation refuses it, changes nothing and says the command of that step, so that nothing is lost by mistake nor left in halves.

| Item | Result |
|---|---|
| Programs, service registrations, service accounts, the updater | Removed |
| The root of the local authority in the trust stores of the computer | Removed |
| Configuration, secrets, module state, provider state, logs | Removed; the last backup is made when it begins in the console |
| Backups and the record | Kept, in the backup folder |

- **ADM-8.2.** The last screen tells the person to remove the authority from every other device,
  with the guide.

## Fields and codes

The record is JSON Lines, UTF-8. Each entry is one JSON object in the canonical form of RFC 8785,
with these fields and no other; the first entry has 64 zeros in `previous`.

| Field | Type | Meaning |
|---|---|---|
| `entry` | integer | 1, 2, 3, … without gaps |
| `instant` | RFC 3339, UTC, milliseconds | When it was written |
| `actor` | `{issuer, subject}`, `"ornis"`, `"rescue"` or `"installer"` (INS-3.9) | Who |
| `action` | text key | `role.changed`, `person.invited`, `person.joined` (the first passkey of an invitation), `person.registering` (a new link for who exists, ACS-6.5), `person.confirmed` (ACS-6.5), `person.deactivated`, `person.activated`, `person.removed`, `link.used`, `link.cancelled`, `passkey.added` (a second one), `passkey.removed`, `passkey.reviewed` (IDP-4.11), `administrators.reviewed` (ACS-3.8), `setting.changed` (`item` is the key of the configuration, never its value), `archive.removed` (BKP-5.2), `uninstall.requested` (the order of ADM-8.1), `uninstall` (its last step), `upgrade`, `returned` (UPG-1.9, with `old` and `new`), `backup`, `restore`, `rescue`, `exposure.changed`, `key.rotated` (`item` is `keys`, `keys-and-root` or `recovery-key`; for this last, `new` is `allowed-by-key` or `allowed-by-administrator`), `key.reviewed` (`item` is `recovery-key`), `choice.not_wanted`, `certificate.loaded`, `domain.permission`, `terms.accepted` (an own domain, NET-3: `item` is the SHA-256 of the certificate of the service, the zone, and the address of the terms; never anything of the key), `paused`, `resumed` (PRC-3.2), `task.settled` (PRC-7.2) or `record.reviewed` (ADM-6.5); a new action is a new value here |
| `target` | object | What it changed: identifiers only, each a string, among `issuer`, `subject`, `role`, `old`, `new`, `item` (a service, key, backup or choice), `row`, `before` (ADM-6.6), `since` (the instant that a restore or an undo goes back to, BKP-5.2 and UPG-1.21) and `outcome` (`done`, `finished` or `undone`); any other member is refused when it is written |
| `task` | text | The identifier of ARC-4.1: 128 random bits as 32 lower-case hexadecimal digits, also the field `task` of a log line |
| `previous` | 64 lower-case hexadecimal digits | SHA-256 of the exact bytes of the previous entry, without its line end |


| Code | Rule | Meaning |
|---|---|---|
| `ORN_ADM_BUSY` | ADM-7.1 | Another task holds the lock |
| `ORN_ADM_ORDER_REFUSED` | ADM-1.7, ADM-6.6 | The identifier of an order was used for another order, or in another session; a review of a record that changed since it was seen |
| `ORN_ADM_ORIGIN_REFUSED` | ADM-1.4 | A change asked from another origin or host, or without the token of the session |
| `ORN_ADM_RESCUE_EXPIRED` | ADM-5.3 | The rescue link expired |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | A Reader opens the console | Not shown | ADM-1.1 |
| 2 | A probe fails three times | Red | ADM-2.3 |
| 3 | Report after a log line with a one-time link and an invented value | Neither in the report | ADM-2.4 |
| 4 | Rescue link opened from another device | Not reachable | ADM-5.3 |
| 5 | Rescue with the bundled provider | New administrator; no passkey added to anyone | ADM-5.3 |
| 6 | Rescue used | Recorded, stamped, notice to all | ADM-5.4 |
| 7 | One record entry altered | Chain check fails | ADM-6.2 |
| 7b | The last entry altered or removed; a power cut between the entry and its head | Altered; accepted | ADM-6.4 |
| 7c | Start with an altered record | `ornis` runs; severe notice; nothing repaired; gone only once reviewed | ADM-6.5 |
| 7d | An altered record, reviewed; then another earlier entry changed, and two swapped | Severe notice again, each time | ADM-6.6 |
| 7i | An alteration made between the page and the press of "Mark as reviewed"; an entry added by `ornis` in that time | `ORN_ADM_ORDER_REFUSED`, and the notice stays; reviewed | ADM-6.6 |
| 7e | An altered line that states a huge number, then a review; a review that does not continue the chain | Cleared; not cleared | ADM-6.6 |
| 7f | A last line without its end: half an entry, a whole one that continues, a whole one that does not | Removed; kept; altered | ADM-6.7 |
| 7h | The same with the action empty, in capitals, with a line end, a terminal sequence or 65 characters; and with such a member of `target` | Altered | ADM-6.8 |
| 7g | An entry with an unknown action and an unknown member of `target`, with its chain right; the same with its chain wrong; the first without its line end | Not altered, and shown; altered; kept | ADM-6.8 |
| 8 | Upgrade while a backup runs | `ORN_ADM_BUSY` | ADM-7.1 |
| 9 | Uninstall | Items as the table; authority gone from the system store | ADM-8.1 |
| 9b | "uninstall" sent to the updater by the account of `ornis`, on each system; the last step done by a person who is not administrator of the computer | Refused, nothing removed; refused | ADM-8.1, PRC-5.2 |
| 9c | The last step without the console, with a backup of yesterday and with none; the package removed by `apt`, by `dnf` and silently on Windows | Says which, and asks once; refused with the command, and everything works | ADM-8.3 |
| 10 | A change asked from the page of another service of the same domain, and with another `Host` | `ORN_ADM_ORIGIN_REFUSED` | ADM-1.4 |
| 11 | An administrator lowered while its console is open | Its next change is refused | ADM-1.4 |
| 12 | Rescue link after 15 minutes; `ornis rescue` run by a person who is not administrator of the computer | `ORN_ADM_RESCUE_EXPIRED`; refused | ADM-5.3 |
| 13 | Rescue with the provider stopped and its data broken | Return and restore offered, and both work | ADM-5.2, ADM-5.3 |
| 14 | Return from the provider with the `state` of another browser | Refused | ADM-1.4 |
| 15 | Company provider: a person leaves the administrator group with the console open | Refused once the token ends | ADM-1.4, ACS-4.2 |
| 15b | Company provider: the token ends with a refresh token; with one that gives another subject; with none; with the provider without answer | Goes on, with the role read again; ended; ended; ended | ADM-1.4 |
| 15c | The provider does not answer; "Cancel" in the provider, with a text of HTML in the address of the return; a return after 11 minutes; the `state` of another browser while an order waits | The page of the sketch each time, without that text nor a script, and no second try; the order still waits | ADM-1.9 |
| 15d | A confirmation cancelled in the provider | The page of the order says that nothing changed | ADM-1.9, ADM-1.8 |
| 15e | `ornis` started again with a console open and an order without answer | Asks to sign in; never says "nothing changed" about that order | ADM-1.10 |
| 15i | A person without a role signs in 1 100 times, each time as a new browser, while an administrator reads | The session of the administrator goes on, and so does the order that waits in it | ADM-1.10 |
| 15j | A computer without a session asks for the sign-in and its return without a pause, with a wrong `state` | Others sign in, the orders go on, and the log has one line a minute | ADM-1.4 |
| 15f | A Reader chooses English and signs in again tomorrow; the same person in another browser; the cookie with another value | English; the language of the installation; the same, and no module changes | ADM-1.11 |
| 15g | "Not wanted" for each of the three notices, `ornis` started again, and its undo; the second passkey of another person | Hidden; shown again; not affected | ADM-1.12 |
| 15h | "Start again" for a service that starts, for one that never answers, and during a pause | Ends well; `ORN_PRC_SERVICE_DOWN`; not started | ADM-2.8 |
| 15k | An order from another page during a restore; a person lowered just before it, who reads the progress | `ORN_ADM_BUSY` with the restore and its end; the progress alone | ADM-1.4, ADM-7.1 |
| 15l | During a restore: closing the session; changing the language; an order accepted before it, sent again | The session is closed; the language changes; the outcome of that order | ADM-1.4, ADM-1.7 |
| 15m | A restore that waits for a person: its own session answers; another administrator and another session of the same person try to; its own session ends, and then `ornis` starts again | It goes on, and the services open; `ORN_ADM_BUSY` twice, and nothing changed; still waiting, with the services held, until a new link | ADM-1.4, BKP-5.6 |
| 15n | The return of a confirmation loaded twice, with the session of that browser still open; the same once it ended | The second page offers only "Continue", to the console, and the order is done once; it offers to sign in again | ADM-1.8 |
| 16 | The browser that began an upgrade, and another, while `ornis` is replaced; the same cookie on any other page | Progress and outcome; asks to sign in; refused | ADM-1.6 |
| 17 | "Back up now" sent twice with one identifier, the answer of the first cut; the identifier with another order, and from another session | One backup; the outcome of the first; `ORN_ADM_ORDER_REFUSED` twice | ADM-1.7 |
| 17b | An order that `ornis` takes 30 seconds to accept; one refused with `ORN_ADM_BUSY` whose answer was cut | "Pending" until then, never "nothing changed", and one order; the same code with its way to the task | ADM-1.7 |
| 18 | An order that needs a fresh sign-in, confirmed by its person; by another person; after 5 minutes; its return opened twice; with the `state` of another order | Carried out once; refused; refused; once; refused | ADM-1.8 |
| 18c | Company provider: the return of a confirmation with the `auth_time` of the sign-in that opened the session, 2 minutes ago; with a new one, whose clock is 2 minutes behind | Refused; carried out | ADM-1.8 |
| 19 | A page open 31 minutes that only refreshes itself | Session ended | ADM-1.4 |
| 18b | The answer of a confirmed order with a one-time link: taken twice; from another session; after 6 minutes; the outcome asked by its identifier | Given once; refused; gone; the outcome without the link | ADM-1.8 |
| 20 | An unknown address; every button and link of every screen | The page of ADM-2.5; each opens a page that exists | ADM-2.5 |
| 21 | "Sign out", then "Back" in the browser | Asks to sign in, in the provider too | ADM-2.6 |
| 23 | No service in the answer; a check of 3 minutes ago; the last backup failed and no notice; the connection cut; a page that loads for a minute, in every theme | Never "Everything works", nor any invented state | ADM-2.1 |
| 24 | An auditor signs in; a person without a role; an administrator lowered while a page reads | The record; the page that says so; at most one more read of the session | ADM-1.1 |
| 22 | Accipiter does not answer; Ceyx does not answer | Both can be started again; only Ceyx offers the restore | ADM-2.8 |
