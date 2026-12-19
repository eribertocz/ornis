---
name: answer-spec-defect
description: Resolve a spec-defect issue by changing the specification, or by explaining why the rule already answers it. Use when a spec-defect issue is opened or asked to answer one.
---

# Answer a specification defect

1. Read the issue and the rules it names.
2. Decide technical questions yourself. A question of product, scope, risk or cost goes to the
   maintainer, one at a time, short and in plain Spanish, with a recommendation (FLU-11.3);
   wait for his answer in his own words.
3. If the rule already answers it, comment with the rule and the answer, and close nothing:
   the implementer continues.
4. Otherwise change the rule on a `spec/<topic>` branch, run
   `python3 scripts/build_index.py --check`, record a maintainer decision in
   `spec/decisions/` if there was one, and open a specification pull request that names the
   issue.
5. Comment on the issue with the link to the pull request. A blocked implementation session is
   replaced by a new one once the pull request is merged (FLU-12.3).
6. If the defect showed a lesson, write it in `.claude/lessons.md` the same day (FLU-14.2).
