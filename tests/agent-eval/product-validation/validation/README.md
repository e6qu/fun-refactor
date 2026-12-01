# Reserved product validation

All 48 reserved attempts ran once on December 1, 2026, following the unchanged
[initial round](../initial/README.md). There were 44 delivered patches, 45 native session
completions and three interrupted or timed-out sessions. Independent grading is pending;
patch delivery and native completion do not establish acceptance.

The [implementation release](../validation-release.json) froze merged commit
`39690c2538accbcccffc4fb0c02ff2f516b5dd2d` (fr 0.110.0) before reserved project source inspection.
It binds the initial decision, summary and grading. That original decision remains **revise**.
The correction merged in [#665](https://github.com/e6qu/fun-refactor/pull/665), followed by
release integration [#666](https://github.com/e6qu/fun-refactor/pull/666).
The [implementation record](../improvement/README.md) retains its qualification and full PR gate.

## Qualification and execution freeze

The integrated candidate passed [Deep validation](https://github.com/e6qu/fun-refactor/actions/runs/46568912648),
[Release](https://github.com/e6qu/fun-refactor/actions/runs/46568912607) and
[Pages](https://github.com/e6qu/fun-refactor/actions/runs/46568912639).
The implementation freeze was published in `32c2571b5` before opening reserved sources.
Product code, native inputs, SDK implementation and portable skill stayed fixed through validation.

[Hosted qualification](https://github.com/e6qu/fun-refactor/actions/runs/46582504810)
passed all four task-control groups, 36 isolated private controls and 24 scripted native workflows.
All 24 local workflows also passed with the exact hosted release executable and pinned clients.
The [qualification receipt](qualification/qualification.json),
[hosted admission](qualification/hosted-admission.json) and
[local admission](qualification/local-admission.json) retain the source and tool bindings.
The maximum sampled rehearsal RSS was 1,193.3 MiB hosted and 971.2 MiB locally.
These are scripted controls, not evidence of live agent benefit or memory reduction.

The execution freeze used `684611df0548a2c9137d7a8ee6bb68abfd5e5df1` and plan
`2ae94b6cfb9a9b0960f1cc24c1660c714ee89183036538a2ef4ba79340fe5475`.
The [collection](results/collection.json) binds the schedule, qualified seeds, controls,
instructions, binary identities and resource profile before the first live call.
Both setups kept the [protocol's](../README.md) 150-second complete-attempt budget,
768 MiB non-proof ceiling and approved 1.5 GiB proof ceiling. No slot was retried.

## Reserved task boundaries

The [task definitions](tasks.json) use exactly the three reserved upstream revisions and
the separately reserved authored `saturating-remaining` proof.

| Task | Requested result | Independent boundary |
| --- | --- | --- |
| `text-rename` | Rename `join_continuation` and its consumers | Actual package behavior and exact permitted edits, including an optional descriptive test-name rename |
| `functools-graph` | Inventory calls in four functions and their nested bodies | Python AST locations, lexical callers and reviewed local source candidates |
| `pathspec-change` | Add a lazy result limit to `PathSpec.match_files` | Scalar membership oracle, original object identity, validation order, no over-read and new tests rejecting the original |
| `remaining-proof` | Prove bounds and exhaustion for saturating remaining capacity | Fixed executable Lean source, unchanged claim, complete checking and an axiom audit |

The text seed contains a checksum-pinned [runtime dependency snapshot](fixtures/text-dependencies.json).
Its source and licenses enter the unchanged seed manifest; both setups use the same local imports.
The selected jaraco source revisions declare MIT in `pyproject.toml` and contain no standalone license file.
Preparation retains that actual declaration, without inventing a missing upstream file.
Hosted artifacts retain original source archives and dependency wheels alongside their hashes and qualified seeds.

Each task declares an alternative valid answer and at least three flawed-answer patches.
Reference delivery must replay and reverse exactly in a fresh checkout; the isolated private checker
also grades each valid, flawed, missing, empty and malformed delivery. These controls precede model calls.
All controls and scripted admissions passed before the execution freeze and live collection.


## Collection and interventions

The measured attempt times sum to 56.89 minutes. Collection spanned 128.46 minutes,
including review, approval and maintenance gaps; those gaps do not measure human labor.
The largest sampled aggregate RSS was 979.0 MiB. No memory stop occurred.
Provider charges, total preparation cost and human labor remain unknown.

Two native sessions timed out. One delivered a patch before timing out; it remains incomplete
even if that artifact passes grading. One controller was interrupted when shared free disk
fell below the unchanged 64 GiB workstation floor. Authorized cleanup of unused local build
cache and free-block trim restored headroom before the next unstarted slot. The interrupted
slot was preserved. The outer batch controller also paused launches below a 65 GiB starting margin.

Two completed sessions omitted valid delivery: one wrote its patch outside the required location;
one stopped after an upstream instruction requested an unavailable external document.
The misplaced artifact remains private and was never substituted for the missing delivery.
Approval-review refusals occurred before launches and consumed no additional slots.
All 96 originally scheduled attempts are now accounted for across the two rounds.

Only reviewed records and exact delivered patches are published. Raw prompts, native streams,
working directories, provider records and account exports remain private.

The [contribution review](results/contribution-review.json) removes three earlier credits for
lookups that repeated source already read by the agent. This correction was recorded before
independent verdicts were available. Original observations remain preserved; the final summary
will apply the same no-credit rule used for other redundant lookups and check listings.

## Independent grading

[Hosted grading](https://github.com/e6qu/fun-refactor/actions/runs/46668113762) checks every original
slot against the original qualified private image and task archives. Its source is the
[collection commit](https://github.com/e6qu/fun-refactor/commit/624c7bf1f1576b9148dc8f3ca8750eda8ca7c8a4),
whose summary is ungraded. Final acceptance and the product decision will be published after that run.

## Preparation observations

The round-aware harness preserves the initial round's task definitions and verdicts.
Valid-answer variations are declared in frozen task definitions; each must pass alongside the reference,
while at least three flawed-answer patches and missing, empty and malformed deliveries must fail.
Empty source discovery or a missing canonical proof target stops rehearsal before reference application.
The implementation freeze also verifies the committed initial decision against its graded evidence.
That verification reads the same 575 committed checker files through one Git batch, without caching trust
decisions. A guarded plan check took 0.6 seconds after batching, compared with about 10 seconds before.
The unfinished-proof control delivers a nonempty incomplete proof, distinct from the separate empty-patch control.
All 18 focused provenance and reserved-task tests passed after these changes.

Before native qualification, [current evidence qualification](https://github.com/e6qu/fun-refactor/actions/runs/46578386001)
passed storage measurement and publication, project replay and audit, documentation review and final freshness.
Only the two reports invalidated by the 0.110.0 release metadata required recollection.

A guarded fr lookup located the edited admission entry point in one file with a 2,048-byte source budget.
All 31 focused harness regression tests passed locally in 1.98 seconds elapsed and 0.68 sampled CPU seconds.
These are development checks, not unfamiliar-task benefit measurements.
The workstation guard first stopped a check below 64 GiB free disk. Previously authorized cleanup removed
2.04 GiB of stale browser and package-download cache files, restoring 68.2 GiB free at that observation.
Active build output, admitted binaries and all study records were preserved; no resource limits changed.
Full task preparation, builds and independent grading remain on GitHub.
