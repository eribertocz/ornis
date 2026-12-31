# Lasting notices

## Purpose

A lasting notice tells the right person that something needs an action, and stays until it is
solved. The mechanism is a general one of Ceyx for every module (OPEN-4); `ornis` only sends its
notices through it. Until Ceyx offers it, the console of `ornis` shows them.

## Depends on

[`console.md`](console.md) (ADM).

## NTC-1 Rules

- **NTC-1.1.** Only what asks for an action is a notice. Information is not kept.
- **NTC-1.2.** A notice is addressed to a role or to one person. Only that role or person sees it.
  Those of NTC-2 go to the role of administrator, except the second passkey, which goes to its person.
  A notice to a person who can no longer sign in is sent by mail where a mail server is
  configured.
- **NTC-1.3.** Each notice has one button that leads to the exact place where it is solved.
- **NTC-1.4.** A notice disappears by itself when its cause is solved. A severe notice cannot be
  closed without solving it. One of attention that a person closed stays closed while its cause lasts,
  its count going on, and opens again only when the cause was solved and returns.
- **NTC-1.5.** One cause is one notice, with a count of its occurrences.
- **NTC-1.8.** The cause of a notice is its kind and what it is about: the certificate, the port, the folder, the service, or the person as
  (issuer, subject) (ACS-1.3), never only a name shown. Two levels of one cause, as those of a certificate and of a disk (PRC-8.2), are
  one notice: the severe one takes the place of the other.
- **NTC-1.9.** **A change of level.** A notice of attention that a person closed, and that became severe, is closed again when it goes back to attention, if its
  cause was never solved. A notice sent by mail (NTC-1.2) is sent once more when it becomes severe, and never when it goes down.
- **NTC-1.6.** A notice holds no secret and no business value; its text comes from the catalog, in
  Spanish and English.
- **NTC-1.7.** When nobody can sign in, the severe notices appear on the console start screen and
  are printed by `ornis rescue`.

## NTC-2 Severity

- **NTC-2.1.** `severe`: data or access is at risk now (a failed backup or restore test, a rescue,
  no administrator able to sign in, a certificate ending in less than 7 days, a withdrawn row, a
  name taken, a port taken, almost no disk room, the clock moved, an altered record (ADM-6.5), a
  local call taken by another program (ARC-1.4), the backup folder absent (BKP-1.7), roles that
  differ from the record (ACS-1.10), a passkey not made from Ornis (IDP-4.11), an administrator who waits for a confirmation (ACS-6.5), an upgrade that failed at night (UPG-3.2), an engine that is
  not supported (INS-4.2)). It shows a band on the home screen of whoever must act.
- **NTC-2.2.** `attention`: an action is recommended (second passkey, second administrator, outside
  copy of the seals, a certificate in its last third, low backup room, low disk room (PRC-8.2),
  no device arrived yet (INS-5.5), names added by hand with an address that changed (NET-2.6), no check of versions for 14 days, memory near the limit, an
  upgrade available, the review of administrators, more than five of them (ACS-3.3), one who does not sign in (ACS-3.8), what another administrator did (ACS-3.7), a backup missed (PRC-4.2), a Compose file changed by hand (INS-4.10)).
- **NTC-2.3.** The texts and the places are those of [`../reference/texts.md`](../reference/texts.md).

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Backup fails three nights | One notice with count 3 | NTC-1.5 |
| 1b | Two ports taken, two services near their limit, two persons of the same name whose roles differ; one of each solved | Two notices of each; the other stays | NTC-1.8 |
| 1c | A certificate in its last third, then in its last 7 days | One notice, now severe | NTC-1.8 |
| 1d | Low disk room, closed; then almost none; then low again; then enough, and low once more | Shown severe; closed; shown | NTC-1.9 |
| 1e | A notice mailed as attention becomes severe, goes down, and rises again | Two mails in all | NTC-1.9 |
| 2 | The next backup succeeds | Notice gone | NTC-1.4 |
| 3 | A Reader's home with a notice for administrators | Nothing shown | NTC-1.2 |
| 4 | Close a severe notice without solving | Not possible | NTC-1.4 |
| 4b | Close one of attention; its cause repeats; it is solved and returns | Closed with a higher count; open again | NTC-1.4 |
| 5 | Removed administrator, mail configured | Notice mailed | NTC-1.2 |
| 6 | A security row that failed at night, an engine too old, a Compose file changed by hand; then an upgrade that ends well, the engine updated, and the notice closed | Two severe, one of attention; all gone | NTC-2.1, NTC-2.2 |
