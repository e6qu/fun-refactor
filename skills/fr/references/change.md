# Plan a structural change

Before renaming a function or changing its arguments, find the declaration and affected callers. Preview every intended edit before applying it.

A declaration defines a function; callers invoke it. A signature is its name and argument list, so a signature edit can require caller edits.

Check the relevant operation in the installed binary. A supported language cell still permits input-specific refusals.
For a rename, `<TARGET>` is a unique name or the file and `position` from `project show`, such as `app.py:1:5`.
A rename does not accept a project handle.

```sh
fr --json capabilities --capability rename
fr --json rename '<TARGET>' welcome
fr --json rename '<TARGET>' welcome --save-plan
fr history show '<TX>'
fr history patch '<TX>' --check
fr history apply '<TX>'
fr history apply '<TX>' --write --no-diff
```

Inspect the diff and warnings before saving or applying. `<TX>` is the returned `transaction`, scoped to this workspace.
A rename leaves a lookup by text, such as `getattr(box, "get")`, as written. A warning gives its file and line; edit that line yourself.
For `fr signature '<TARGET>' move:0:1`, an index never counts `self`. Go parameters that share one type refuse.
Saving leaves source unchanged; applying that ID checks its recorded file snapshots and project source digest.
A plain rerun with `--write` computes a new plan. Apply the saved ID when the reviewed edits must remain identical.
After a stale-plan refusal, inspect the changed basis and create a new plan; do not edit journal digests to force acceptance.

Check the applied report, then run the project's relevant compiler or tests.
Use [declared checks](checks.md) when the project supplies `.fr/checks.json`.
Syntax validation rejects new parser errors; it does not prove imports resolve, tests pass, or behavior stays equivalent.
Refresh handles only before another source query or edit needs one. Keep the transaction ID for [history](history.md) and [patch export](git.md).

For related operations, load [recipes](recipes.md). For implementation changes, load [authoring](author.md).
For whole-entry changes, use `fr file delete`, `fr file move`, `fr file executable`, or
`fr file symlink`; each previews or records through the same history workflow. A file move requires
an absent destination and preserves the exact recorded source snapshot.

For a revision-bound Next.js or FastAPI route feature, use `fr migrate feature` after `fr project features`.
FastAPI dependency edits require an explicit owning `pyproject.toml` and one exact requirement string for every missing generated import.
Use repeated `--check NAME` options to bind project-owned test commands to the transaction.
Review the connected files, save the plan, apply its transaction and attach the required evidence before cutover.
