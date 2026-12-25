# The first figure

## Purpose

What an installation needs before it shows a figure, and who does each part: data published by Mergus, a semantic
model active in Accipiter, and a dashboard in Ceyx. `ornis` carries the files and the orders. It never reads what the
model means, never keeps the data and never decides whether a model is right (PRI-1, PRI-2).

## Depends on

[`access.md`](access.md) (ACS-1.11, ACS-3.5), [`identity-provider.md`](identity-provider.md) (IDP-7), [`console.md`](console.md) (ADM-1, ADM-2, ADM-6, ADM-7),
[`processes.md`](processes.md) (PRC-1, PRC-5), [`backup.md`](backup.md) (BKP-1.4), [`experience.md`](experience.md) (EXP).

## FIG-1 Who does what

- **FIG-1.1.** Each part has one owner, and `ornis` holds no second copy of any:

| Part | Owner | How it enters the installation |
|---|---|---|
| Data and their publication | Mergus | Whoever prepares the data runs Mergus (FIG-3) |
| The semantic model as it is written | The project where its author keeps it | It does not: `ornis` never edits it |
| The version of the model in use | Accipiter | An administrator uses a file (FIG-2) |
| Dashboards | Ceyx | Its authors, in Ceyx |

- **FIG-1.2.** **What is missing is said.** The row "Data and model" of the section "Installation" says either that no model was put in use yet, or that one is in
  use, since when and by whom, from the record (ADM-6): only the client of FIG-2.2 can change it. The first page after the first start names this step,
  and "Everything works" does not depend on it.

## FIG-2 Using a semantic model

- **FIG-2.1.** An administrator chooses the file on their own device and confirms with a fresh sign-in (ACS-3.5). `ornis` checks only that it is UTF-8 and of at
  most 10 MiB, the limit of Accipiter (its ADM-3.1a), and hands over its exact bytes. It refuses another one with `ORN_FIG_FILE_REFUSED` before the sign-in.
- **FIG-2.2.** **A client for this act alone.** With the bundled provider, `ornis` registers a fourth client, `ornis-models`: confidential, authorization code with PKCE, no
  offline access, its own redirect address at the console. The two groups with the role of administrator (`ornis-administrator` and `ornis-administrator-auditor`, ACS-1.9) carry for it the scope `accipiter:admin`,
  and no other group carries anything (ACS-1.11). The fresh sign-in of FIG-2.1 is made with this client, `resource` the address of Accipiter,
  so one act of the person gives both the confirmation and the token. `ornis` compares issuer and subject with those of the session: another person is `ORN_ACS_CONFIRMATION_REQUIRED`.
  The `sid` of this sign-in replaces the one that the console kept, so the next confirmation, and "Sign out", end this session of the provider.
- **FIG-2.3.** **The token.** `ornis` keeps it only in memory, uses it for the calls of FIG-2.4 of that one order, and discards it when the order ends. It never reaches the browser,
  a file, a log or another module, and `ornis` never asks for one without a person.
- **FIG-2.4.** **The order** has two calls to the published interface of Accipiter, direct (CFG-3.6) and with its certificate checked against the authority of the installation, or, with an own domain or a company certificate, the roots that this computer trusts: register, then activate the version
  that the first one answered. Accipiter validates and decides. When it refuses, nothing in use changes: the page says the cause of the table below, and the code of Accipiter
  unchanged (CNV-3.2).
- **FIG-2.5.** **An answer that does not arrive** is never told as "nothing changed" (ADM-1.7). Before the second call `ornis` writes the version in its state. Without an answer it repeats that call, with the token that it still
  holds, up to 60 seconds [Default], also after `ACC_ADM_MODEL_ACTIVATION_CONFLICT`: activating the active version changes nothing and answers with it, so only an answer to the call itself is believed, and a list read meanwhile is not. When it cannot know, or it was itself cut, the page and the row of FIG-1.2 say that the change was not confirmed, the record has the entry with the `outcome` `unconfirmed`, the other
  administrators have the notice, and the way out is to choose the file again: both calls may be repeated, and Accipiter answers with the same version. After a cut `ornis` does not go on by itself, because it has no token.
- **FIG-2.6.** **Going back** is to use the earlier file again: the same content is the same version. The page says so. The file waits for the sign-in at most 5 minutes (ADM-1.8), readable
  only by `ornis`, and is deleted when the order ends and at each start.
- **FIG-2.7.** **Record and notice.** The action `model.used`, with `item` the version that Accipiter answered, reaches the other administrators as every action of ACS-3.5.
  The name of the file is shown only on the page where it was chosen, and is never recorded.
- **FIG-2.8.** **Company provider.** Its issuer never gives `accipiter:admin` (ACS-1.11), because `ornis` cannot see to whom the provider grants it. The act is possible there only when Accipiter limits the scopes
  by client, so that only the confidential client `ornis-models` obtains it, after `ornis` checked the group of the person. Until the row has an Accipiter that declares it (OPEN-23), the paths `company` and `bridge` are
  closed, because they would end in an installation that can never show a figure: the first start does not ask, and the configuration and the file of answers with one of them are refused with `ORN_FIG_PATH_CLOSED`. The rules of those paths stay
  in force and are tested with a row of the tests whose Accipiter declares it.

| Accipiter answers | The page says |
|---|---|
| `ACC_REC_NO_DATA_PUBLICATION` | `console.model.no-data` |
| `ACC_ADM_MODEL_INVALID` | `console.model.invalid` |
| `ACC_ADM_MODEL_INCOMPATIBLE` | `console.model.incompatible` |
| Any other code | `console.model.failed` |
| Nothing (FIG-2.5) | `console.model.unconfirmed` |

## FIG-3 Running a tool

- **FIG-3.1.** On the computer of the installation, an administrator of that computer runs `ornis tool <module> [arguments]`, for example `ornis tool mergus run` (an exception of EXP-1.2, as the
  rescue). It runs the program of that module, from the verified files of the row, in the folder of its configuration (PRC-5.9), as the unit or service on demand of PRC-1.1: under the account of the module, with the
  limits of PRC-5.4 and PRC-6, without other groups or open files. Without an administrator of the computer it is refused with `ORN_FIG_NOT_ALLOWED`.
- **FIG-3.2.** Only a module of kind `tool` in the row; any other is `ORN_FIG_NOT_A_TOOL`. The arguments pass one by one, exactly as written and never through a shell. The program runs in a session of its own and never receives the
  terminal: `ornis` carries its two outputs through pipes, without the control characters that a terminal obeys except the line end and the tabulator, and its input is closed. A project runs code of others, and a shared terminal would let it type as the administrator. The
  exit code is that of the program. No part of `ornis` that listens on a network can ask for it: neither the console nor an order of the updater.
- **FIG-3.3.** Its environment holds only what the system needs and a `PATH` with the folders of the tools of the row, so that Mergus finds the Menura of the row and no other.
- **FIG-3.4.** **A project enters by one way**, `ornis tool <module> --project <folder>`, which replaces the one before whole or not at all.
  1. `ornis` reads the folder as the administrator, on open folders and never again by path, and refuses with `ORN_FIG_PROJECT_REFUSED`, naming the file, every link, junction, special file and file with more than one name: the backup would refuse them later (PRC-5.6).
  2. It passes the bytes through a pipe to a process under the account of the module, which writes new files. No file of a person changes its owner, and no process with rights writes where that account can write.
  3. The configuration of the module (PRC-5.9) is the one of the project with the keys that `ornis` writes (DLV-6.6) put over it, merged and written by that same process, and checked with `commands.check_configuration` before it replaces the old one.
     The account of the module can change it later, so before each run and each backup the keys of `ornis` are compared with what `ornis` decided; a difference is `ORN_FIG_PROJECT_REFUSED`, and entering the project again repairs it.
  4. What the module itself keeps inside the project, which the row names (`kept_folders`; for Mergus, `.mergus`), is never taken from the folder of the person and stays from the project before. The places of `state[]` beside the project are not touched, and neither is what is published.
  5. `--project` and `--secret` are of `ornis` only as the first argument after the module; anything later passes to the program.
- **FIG-3.5.** **With the other tasks.** The unit or service that runs the program, not the command that the person typed, holds one lock of the system for its module until its last process ends (as PRC-7.6). When that command ends, for any cause, the program is stopped. `--project` and `--secret` take the same lock. A second one for the same module is refused with `ORN_ADM_BUSY`, and so is one asked while a task
  holds the installation (ADM-7). A task that needs that module stopped (BKP-1.4) waits for that lock before it takes the one of the installation and before any service stops, 2 hours at most [Default], and then fails as a task that did not start:
  meanwhile the dashboards work and an administrator can do everything else. `Ctrl+C` stops the tool as DLV-7.2 says.
- **FIG-3.6.** From the row whose Mergus declares `commands.serve`, its schedule runs as a service (PRC-1.1), and this command stays for work by hand.
- **FIG-3.7.** **The password of a source.** `ornis tool <module> --secret <name>` asks for a value on the terminal without showing it, and gives it to the updater (PRC-5.2, operation 12), which writes it in the folder of secrets of the module, where the project names it as a file (DLV-6.4). The
  name has only lower-case letters, digits, `-` and `_`, 64 at most, and is not one that `ornis` generates; otherwise `ORN_FIG_SECRET_REFUSED`. It is never an argument, a variable, a line of a log or part of the project. As every secret of a module, it is in a backup only encrypted, in the part `secrets` (BKP-1.3), never in the backup that the module makes (DLV-10.4), and comes back with a restore.
- **FIG-3.8.** **Record.** `project.entered` and `secret.written` (`item`: the module, and for a secret `<module>/<name>`) have the actor `"computer"`, an administrator of the computer whom `ornis` does not know as a person. The updater leaves the note in its
  folder (PRC-5.8), `ornis` adds the entry and only then is the note removed, also after a cut. Every administrator of Ornis has the notice of ACS-3.7.

How each system carries the output of the program from its account to the terminal is proved in the first commit. [To verify]

## Codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_FIG_FILE_REFUSED` | FIG-2.1 | The file of the model is not UTF-8 text or is too large |
| `ORN_FIG_NOT_ALLOWED` | FIG-3.1 | Only an administrator of the computer may run a tool |
| `ORN_FIG_NOT_A_TOOL` | FIG-3.2 | The module is not a tool of the row |
| `ORN_FIG_PATH_CLOSED` | FIG-2.8 | With this row, the provider of a company cannot be used yet |
| `ORN_FIG_PROJECT_REFUSED` | FIG-3.4 | The project has a link or a special file, or its configuration is not valid |
| `ORN_FIG_SECRET_REFUSED` | FIG-3.7 | The name of the secret cannot be used |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | A new installation | The row says that no model is in use | FIG-1.2 |
| 2 | A good file, after Mergus published | In use; the same bytes arrived; the other administrator has the notice | FIG-2.1, FIG-2.4, FIG-2.7 |
| 3 | A file of 10 MiB and one byte, and one that is not UTF-8 | `ORN_FIG_FILE_REFUSED`, before any sign-in | FIG-2.1 |
| 4a | Each of the two groups of administrators uses a model | In use | FIG-2.2 |
| 4b | A model is used, and within the same minute an administrator is named | The passkey is asked for again | FIG-2.2 |
| 4 | An author, a reader and an auditor ask the client `ornis-models` for `accipiter:admin` | No scope in the token; Accipiter refuses | FIG-2.2 |
| 5 | The token of an administrator in Ceyx, used to activate a model | Refused by Accipiter | FIG-2.2 |
| 6 | The confirmation signed by another administrator | `ORN_ACS_CONFIRMATION_REQUIRED`; no call to Accipiter | FIG-2.2 |
| 7 | Everything that the browser received, and logs, files and record after a full run | No token in any; no content and no name of the file in logs, files and record | FIG-2.3, FIG-2.7 |
| 8 | Each answer of the table | Its text, the code unchanged; the model in use is the same | FIG-2.4 |
| 8b | With `network.proxy` set | The proxy sees neither the token nor the model | FIG-2.4 |
| 9 | The answer to the second call lost, with the change done, and with it not done | The page says which one is in use, and it is true | FIG-2.5 |
| 9b | `ornis` ended by force after each call; Accipiter stopped after the second and never back | Not confirmed, on the page, the row, the record and the notice; the same file again works; no file left | FIG-2.5, FIG-2.6 |
| 10 | The earlier file again | The earlier version is in use | FIG-2.6 |
| 11 | A row whose Accipiter does not limit scopes by client | The first start offers only the bundled provider; `company` in the file of answers is `ORN_FIG_PATH_CLOSED` | FIG-2.8 |
| 12 | `ornis tool mergus run` by an administrator of the computer, and by a person who is not one | Published, under the account of Mergus; `ORN_FIG_NOT_ALLOWED` | FIG-3.1 |
| 13 | `ornis tool ceyx`; an argument with spaces, quotes, `;` and `$()` | `ORN_FIG_NOT_A_TOOL`; the program receives it exactly as written | FIG-3.2 |
| 13c | `ornis tool mergus migrate --project` | The program receives `--project` | FIG-3.4 |
| 13b | A project whose code tries to write in the terminal of the administrator, and prints control sequences | It has no terminal; the sequences are not there | FIG-3.2 |
| 14 | Another `menura` earlier in the `PATH` of the person | The one of the row is used | FIG-3.3 |
| 15 | A project with a link to outside, one to inside, a file with two names and a device | `ORN_FIG_PROJECT_REFUSED`, naming it; the project before is whole | FIG-3.4 |
| 15b | A file changed for a link while the folder is read; the power cut at each step | Refused, or the bytes of the file that was opened; one of the two projects, whole | FIG-3.4 |
| 15d | A second project after a run, whose folder brings its own `.mergus` | The state of the first run is the same; that of the person is not taken | FIG-3.4 |
| 15e | The account of the module changes a key of `ornis` in the configuration | `ORN_FIG_PROJECT_REFUSED` before the next run and backup | FIG-3.4 |
| 15c | A project whose configuration has another place for what is published | The place of `ornis` stays, and Accipiter reads what was published | FIG-3.4 |
| 16 | A tool asked during a backup; a backup asked during a tool; the command of the person ended by force with the program working; a second tool; `--project` during a run | `ORN_ADM_BUSY`; it waits with the dashboards working, and a person can be deactivated; the program is stopped before the backup starts; `ORN_ADM_BUSY` twice | FIG-3.5 |
| 17 | A secret written, used by the project; `../x` as its name; one that `ornis` generates | It works, and its value is in no log, argument, record or backup of the module, and cannot be read in the file of a backup; a restore brings it back; `ORN_FIG_SECRET_REFUSED` twice | FIG-3.7 |
| 18 | A project and a secret entered with `ornis` stopped, which then starts; the same with a cut in between | One entry and one notice each, with the actor `"computer"` | FIG-3.8 |
