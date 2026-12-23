# Requests of Nucifraga

What Nucifraga asked on 2026-12-23 (issues #232 to #242) and what `ornis` answers. The rules that each one
became are in the last column; where there is none, nothing here is a rule yet. "C6 1.2" adds only optional fields (DLV-1.3). "Inclusion" is the version of `ornis`
that first installs Nucifraga (RDM-1).

| Issue | Request | Answer | Where |
|---|---|---|---|
| #232 | A module acts for a person | Accepted, as [`../reports/acting-for-a-person.md`](../reports/acting-for-a-person.md) recommends: `nucifraga-read`, with offline access, a consent page and tokens of 5 minutes, and `nucifraga-change`, which asks for the passkey each time, without offline access, with tokens of 1 minute. The group carries one claim for each level, so a token to read has only the scopes to read | Inclusion |
| #233 | Two sentences about the passkey with which one approves | Done | DLV-12.1 |
| #234 | A place outside for the seals of any module | Accepted: a field names the key of the place, and each module has a folder of its own that no other module writes. When the person chose only time stamps, or nothing, the console says which modules have no outside copy. C6 1.2 gives a folder; an object store is written by hand | DLV-6.9, BKP-4.5 |
| #235 | The roles of persons | Accepted: the seven groups of ACS-1.9 to the seven names that Nucifraga publishes; no group, no role | Inclusion |
| #236 | What a module may do after a restore | Accepted: a declared state of reading only until an administrator signs, in which `/readyz` answers 200. The console says what to sign and where, and the check after a restore compares what is read | DLV-10.9, BKP-5.10 |
| #237 | Tell every module that an upgrade was undone | Accepted: the note of UPG-1.21, in a published form, for each module with an outside place. It explains and never signs. A restore leaves one too | DLV-10.10, BKP-4.6 |
| #238 | Orders to a running module about a person | Accepted with a change: the persons travel in `{file}`, never as arguments, because other users of the computer can read the arguments of a program. In a container the command runs inside that of the service. Each order can be repeated and gives a result. After a restore, before opening, the persons removed since the copy; before a change of provider, the count | DLV-7.9, DLV-7.10, PRC-1.6, BKP-5.9, IDP-6.6 |
| #239 | A client for work without persons | Accepted: a client of its own that reads versions and capabilities and no data, written in the list of Accipiter by a binding that Accipiter declares; the list of agents too | DLV-6.9, IDP-7.9 |
| #240 | Add Nucifraga to an installation that exists | Accepted, for any module, as a task of its own and not as part of an upgrade: it makes the client, secrets, name, certificate and network rule, and proves them before the module opens. The other modules stop only for the change of their own configuration, and keep their secrets. If a step fails, everything is as before, the clients of the provider included. With the company's provider, the checklist of IDP-7.2 is shown again, only with the new clients | Inclusion; it needs no field |
| #241 | The first administrator without a terminal | Accepted: `ornis` asks for the link and shows it only on the console, to an administrator who has just signed in again; it is in no log, file or argument. The link begins with the address of the module and carries its secret in the fragment | DLV-7.9, IDP-8.7 |
| #242 | A way out to the AI model | Accepted: exact names and ports that an administrator declares, none by default, and the proxy by a binding. How the server door closes the rest by name is tried before it is a rule; until then, that door offers none | DLV-6.9, NET-5.8; before Nucifraga 0.7 |
