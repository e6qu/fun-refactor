# Reserved product validation

The [implementation release](../validation-release.json) freezes merged commit
`39690c2538accbcccffc4fb0c02ff2f516b5dd2d` (fr 0.110.0) before reserved project source inspection.
It binds the unchanged [initial decision](../initial/results/decision.json), its complete summary,
independent grading and checker source. The decision remains **revise**.

The improvement merged in [#665](https://github.com/e6qu/fun-refactor/pull/665), followed by
release integration [#666](https://github.com/e6qu/fun-refactor/pull/666).
The integrated candidate passed [Deep validation](https://github.com/e6qu/fun-refactor/actions/runs/46568912648),
[Release](https://github.com/e6qu/fun-refactor/actions/runs/46568912607) and
[Pages](https://github.com/e6qu/fun-refactor/actions/runs/46568912639).
The [implementation record](../improvement/README.md) retains its earlier qualification and full PR gate.

At the implementation freeze, reserved project sources were unopened and all 48 validation slots were unstarted.
This release permits task authoring, not model calls. Product code, native inputs, SDK implementation
and portable skill remain fixed. Task qualification, independent controls, all 24 hosted and local
scripted admissions, and an exact execution freeze are still required before the one-pass collection.
The [comparison protocol](../README.md) owns limits, accounting and the no-retry rule.

## Task preparation after the freeze

The freeze was published in commit `32c2571b5` before source inspection. The subsequent
[task definitions](tasks.json) use exactly the three reserved upstream revisions and the separately
reserved authored `saturating-remaining` proof. No product or skill changes follow that inspection.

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
The 48 live slots remain unstarted until qualification, fresh hosted and local admissions, and the execution freeze pass.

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
