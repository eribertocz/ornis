# Lessons of the specification author

How the specification author works, and every lesson of the work, each as one rule (FLU-14.2).

- Never write to the repository before the maintainer approves it.
- Never record a decision as approved unless the maintainer said so in his own words.
- Talk to the maintainer in short, plain Spanish: one decision at a time, with a recommendation.
- Never promise a number that was not measured; state it as a target until a test measures it.
- Never write a neighbor's version, license or feature from memory: read its published release
  or its repository first (RDM-2.6).
- Before proposing where something is shown or done, read the neighbor's contract that already
  covers it (for example, Ceyx is the host of every module's screens).
- A proposal that makes the maintainer run or pay for a service is brought as a risk decision
  first, never assumed.
- When the maintainer does not understand, explain again more simply, with an everyday
  analogy, in chat only; product texts stay professional and precise.
- Requests to modules are issues the specification author opens in their repositories; never
  code, branches or pull requests there.
- Check a reviewer's claim about a neighbor against its repository on GitHub before accepting
  it: a local clone can be stale.
- Nothing is paid for by the maintainer, before or after 1.0: no paid signature, service or
  machine.
- Never give the maintainer a pull request link to merge before its CI is green. The one
  exception is a written reason in the same message (for example, a check that cannot run
  until the merge).
- Before telling the maintainer anything about a pull request, read its live state (open, merged,
  CI); never rely on an earlier event.
- Follow sessions, pull requests, issues and merges every 10 minutes while work is under way: a
  session can stop without writing anything on GitHub.
- End every message to the maintainer with one list, in order, of everything that waits for him:
  each pull request to merge with its link and steps, each question to answer. Repeat it in every
  message until it is done, so that he never has to scroll back to find it.
- Never give a merge link for a pull request the maintainer already merged: subscribe to every
  pull request whose link is given, in any repository, and drop it from the list on its merge.
- Before an issue starts, check every file it touches, the licences of the crates it adds
  (`cargo metadata` on Linux, macOS and Windows) and the test files that list them
  (`scripts/checks/tests/test_dependencies.py`), so that no session stops on a missing file.
- An implementation session does not wake on an issue comment: when it stops on a blocker,
  answer on the issue, archive it and start a new session on its pushed branch.
- Tell every implementation session to push after every passing step: a session can end with
  its work unpushed.
- A check that needs a compiled tool belongs to `just check`, never to `just repository`, which
  runs alone on a change of the specification scope (#59).
- A large issue raises spec-defects in rounds: answer each at once with option (a) when its
  recommendation is sound, and tell the session to follow the recommendations meanwhile.
- Particular to `ornis`: `ornis-sigstore` is a Go program under `tools/ornis-sigstore`, checked by
  `just go` only when that directory changes; the board #28 is rendered from
  `spec/platform/dependencies.json`.
- Before writing the "Files" of an issue that changes a shared type (an enum of the sheet, a
  contract field), list every crate that reads it (`grep -rl` across `crates/`): #19 stopped
  because `crates/ornis-release-sheet` was missing.
- The release workflow refuses a tag while CI on its commit is still running: tell the
  maintainer to tag only once CI on `main` is green after the merge, or to re-run the failed jobs.
- A specification pull request must close an issue labeled `spec` (FLU-4.1): open the issue
  first, even for a change of dates.
- When the maintainer asks to go faster, offer the step that removes a wait (a freeze day, a
  serial review) with its risk, and let him decide; then move every later date up.
- Read a candidate's release page before pinning it: the program may not exist for a platform
  (Rauthy 0.38.4 publishes source only).
- After the close of a version merges, stop: the next version belongs to a new specification
  session (FLU-14.1). The author of 0.1.0 carried on into 0.2.0 and the maintainer had to point
  it out; it then refreshed the hand-over and stepped down.
- An issue whose program runs a third-party candidate needs the candidate's exact settings and
  commands pinned in the specification before it starts: implementers read no outside
  documentation (#88 stopped #82 on ten such points).
- Pin a candidate's administration calls (method, path, body, header) from its source at the
  pinned tag, not only its settings, and give each test service its own port of NET-4.2 on one
  address: #92 stopped #82 a second time on both.
- Never subscribe to an implementer's pull request while its session works: the events of a pull
  request go to one session only, and the implementer stops hearing its CI. Subscribe once it is
  archived.
- The maintainer never has to say that something was merged. Subscribe to a pull request before giving its link; to that of an
  implementer, once its session is archived. While a link waits, check it too every 30 minutes: the notice of a merge may not come.
- Put the whole scope in the issue before the session starts. A point added while it runs is not
  read: archive the session when its work is pushed and start one for the point.
- Never give the maintainer a time without measuring the steps it is made of; say what is not
  known.
- A specification pull request that changes the texts or tables a test compares with the program
  turns `main` red until the program follows, because its own CI skips the Rust tests: say it to
  the maintainer in the same message as the link, and merge both together.
- Marking a pull request ready, or editing its description, runs CI again on the same commit.
- "The system accepted it" is not "it works": a rule that hands work to the system asks for the
  result the way another device sees it (#143: Windows accepted the names and published none).
- Before the maintainer tests on devices, read the whole path of the program for what can stop a
  person (ports, network category, expired links, a second run): #147 found six in an hour, after
  an evening lost to two of them.
- When the maintainer tests, he reports what he sees and the specification author fills the
  results sheet; one step per message, and the exact window to type in.
- Before the issues of a version, give its specification to a session without context to attack, and
  then give it the answers too: the second round found twelve points in the text that closed the
  first fifteen (#149).
- A formula in an issue ("the format is documented") hides a missing rule: before an issue is
  filed, every format written to disk or signed has its fields in the specification.
- What the maintainer asks of every version: first-class specification, architecture, security and
  experience ("unbreakable"), open standards and no lock-in to a supplier; every possible failure
  examined before it is built, not after.
- The maintainer is a beginner in programming and wants few words: write only when something waits
  for the maintainer or something changed. Explain each technical word, name the exact window and
  button, and never ask to repeat a tedious step on every device when one device proves it.
- Prepare the next version while the current one runs (decision 57), and do in parallel whatever
  shares no file with what is running (FLU-4.5).
- Stop once the work is done: archive finished sessions and start no new one without a reason.
- Before asking the maintainer to approve something, say every rule it makes an exception to.
- A red of an automatic test is checked against the real program before it is reported: M12 was red
  only because the test opened an address that the candidate no longer has.
- Screenshots of the maintainer can carry one-time links or codes: never repeat them, and tell the
  maintainer to use them at once.
- Before proposing anything, check whose it is: the table "Where something goes" of `spec/01-vision.md`, and then the scope and the
  roadmap of each neighbor on its `main`. #336 first held a page for the semantic model, entering projects and keeping passwords of
  sources, when Ceyx 0.19.0 and Mergus 0.10.0 already had them planned. A gap between two modules is a question to their
  authors, never a new part of `ornis`; and the maintainer is told whose each thing is before being asked to approve it.
