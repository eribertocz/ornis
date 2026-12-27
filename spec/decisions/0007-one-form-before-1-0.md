# 0007 — One form before 1.0.0, compatibility from 1.0.0

**Date:** 2026-12-27 · **Decided by:** the maintainer, for every project of the platform (decision 89)

## Decision

1. **Before 1.0.0 there is no compatibility.** What a version replaces is removed in that same version, with all the code that exists only for it:
   the reader of the former form, its warnings and any converter. No command converts it. Using the former form is an ordinary error with the file, the
   line and what to write; the person corrects it by hand. The release notes say what changed and how it is written now.
2. **From 1.0.0 there is.** What is replaced keeps working, with a warning that names the new form, until the next major version. Only a major
   version removes anything, announced at least one minor version before, and it removes all the code of the former form.
3. **Always.** The data of the user are never lost: an upgrade takes them to the new version. What another project reads has its own version,
   and does not break without a new one and without telling the projects that use it before.

It is in PRI-13, RDM-4.1, RDM-4.8, RDM-4.9, RDM-4.14 to RDM-4.17, CFG-1.5 and UPG-1.23.

## Rules that said otherwise, corrected

| Rule | It said | Now |
|---|---|---|
| RDM-4.1 | Before 1.0.0 a minor version may change a contract, if its notes list it | A contract has its own version and needs a new one, sent before (RDM-4.16) |
| RDM-4.8 | From 1.0.0 only a breaking change of a contract waits for a major version | Every removal does (RDM-4.15) |
| CMP-1.5, IDP-4.3 and ACS-1.11, in the table | A reader accepts a row from before 0.3.0, without `sheets`, `files` or `scopes` | Every row has them. No row was ever published without them: the published table is empty |

The schema of the table requires them as soon as the program does, and stays version 1: whoever reads the table receives the same fields or more, and
no published file stops being valid.

## What stays, and why

- Reading C6 1.0 and 1.1: both are versions in force of a contract (RDM-4.16). So is the previous major version during the time of DLV-1.4.
- The previous form of the table while a path of UPG-1.16 needs it (CMP-7.4), and the files of a later version read after a return (PRC-7.9):
  without them an installation could not go to a new version, or back, with its data (RDM-4.17).
