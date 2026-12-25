# The first figure

## Purpose

What an installation needs before it shows a figure, and who does each part: data published by Mergus, a semantic
model active in Accipiter, and a dashboard in Ceyx. `ornis` installs those programs and runs the one that has no service. The
data, the model and the dashboards are never its own (PRI-1, PRI-2).

## Depends on

[`access.md`](access.md) (ACS-1.11), [`console.md`](console.md) (ADM-6, ADM-7),
[`processes.md`](processes.md) (PRC-1, PRC-5), [`backup.md`](backup.md) (BKP-1.4), [`experience.md`](experience.md) (EXP).

## FIG-1 Who does what

- **FIG-1.1.** Each part has one owner, and `ornis` holds no second copy of any:

| Part | Owner | How it enters the installation |
|---|---|---|
| Data and their publication | Mergus | Whoever prepares the data runs Mergus (FIG-3) |
| The semantic model as it is written | The project where its author keeps it | It does not: `ornis` never edits it |
| The version of the model in use | Accipiter | With the command of Accipiter (FIG-2) |
| Dashboards | Ceyx | Its authors, in Ceyx |

- **FIG-1.2.** **An empty installation is complete.** The installation ends without data, model or dashboards, and that is its normal state: "Everything works" does not depend
  on them, nothing in the console says that something is missing, and the first start asks for none.

## FIG-2 The semantic model is not of `ornis`

- **FIG-2.1.** The model says what the data mean and who sees them, so it is of whoever prepares the data and of Accipiter, which checks it, keeps it and puts it in use with its own command
  (its ADM-1.4 and ADM-3). `ornis` has no page, order or text for it, and never asks for, receives or keeps a token with `accipiter:admin`.
- **FIG-2.2.** What `ornis` does is what it does for every module: when the release sheet of Accipiter declares a client for its administration, `ornis` registers it in the bundled provider and
  gives its scopes to the groups of administrators only (ACS-1.11, item 5). Until a published Accipiter declares it (OPEN-23), an installation has no way to put a model in use, and 0.3.0 is not released.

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
| `ORN_FIG_NOT_ALLOWED` | FIG-3.1 | Only an administrator of the computer may run a tool |
| `ORN_FIG_NOT_A_TOOL` | FIG-3.2 | The module is not a tool of the row |
| `ORN_FIG_PROJECT_REFUSED` | FIG-3.4 | The project has a link or a special file, or its configuration is not valid |
| `ORN_FIG_SECRET_REFUSED` | FIG-3.7 | The name of the secret cannot be used |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | A new installation, with no data, model or dashboard | "Everything works"; no page says that something is missing | FIG-1.2 |
| 2 | Every client, page and order of `ornis` | None asks for `accipiter:admin` | FIG-2.1 |
| 3 | A row whose Accipiter declares a client for its administration; an author and a reader ask it for `accipiter:admin` | Registered; only administrators have the scope | FIG-2.2 |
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
