# Reserved product validation

All 48 reserved attempts ran once on December 1, 2026, following the unchanged
[initial round](../initial/README.md). Independent grading accepted 35 artifacts;
34 attempts also met every completion requirement. Ordinary tools completed 19/24;
fr completed 15/24. No profile met the frozen benefit rule.

**Decision: keep the corrected existing-package proof route as an explicit checked workflow.**
All six fr proof attempts completed successfully, as did all six ordinary-tool proof attempts.
Matched proof times were longer with fr for every profile. This supports retaining the working
route, not a general time-saving or cost-saving claim. The [decision](results/decision.json)
binds the final evidence and its limits.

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


## Outcomes

“Complete” requires an independently accepted artifact, native completion, accounting and
resource compliance. A valid late patch remains an artifact success and an incomplete attempt.

| Agent | Ordinary artifacts accepted | Fr artifacts accepted | Ordinary complete | Fr complete |
| --- | ---: | ---: | ---: | ---: |
| Codex Luna Fast | 6/8 | 6/8 | 6/8 | 6/8 |
| GLM Flash | 7/8 | 3/8 | 7/8 | 3/8 |
| Kimi K3 | 7/8 | 6/8 | 6/8 | 6/8 |
| Total | 20/24 | 15/24 | 19/24 | 15/24 |

| Family | Ordinary complete | Fr complete |
| --- | ---: | ---: |
| Refactoring | 6/6 | 3/6 |
| Graph and analysis | 5/6 | 3/6 |
| Behavior change | 2/6 | 3/6 |
| Proof | 6/6 | 6/6 |

The [summary](results/summary.json) retains every original slot and its complete cost.
Only ten of the fifteen complete fr-condition attempts have a credited fr contribution.
In particular, none of its three accepted behavior changes establishes a substantive fr contribution.
Those successes cannot be attributed to fr.

The frozen benefit rule requires at least two families with both repetitions accepted in both
setups, contributing fr actions, no lower complete acceptance, and at least 10% lower combined time.
The eligible matched families produced these complete times, summed over both repetitions:

| Agent | Matched families | Ordinary seconds | Fr seconds | Fr time increase |
| --- | --- | ---: | ---: | ---: |
| Codex Luna Fast | Proof | 74.01 | 114.70 | 55.0% |
| GLM Flash | Proof | 70.79 | 134.78 | 90.4% |
| Kimi K3 | Refactoring, proof | 187.46 | 311.58 | 66.2% |

Every profile fails the benefit rule. Two repetitions do not establish general success rates.
The different tasks in the initial and validation rounds cannot isolate the effect of the correction.

## What the proof route and failures establish

All six fr proof attempts reused a canonical theorem target through start and successful draft checking.
Five used checked save; four also used its declared-check-and-delivery operation.
Both Codex attempts repaired rejected drafts using diagnostics. No target-selection failure was observed.
The twelve delivered proofs passed the fixed-claim, unchanged-source and axiom checks independently.
Ordinary tools also completed all six proofs; fr's matched proof times were 26.0% to 90.4% longer.
The deterministic implementation controls and these usable routes justify retaining the correction.
They do not establish that it caused the difference from the initial study.

There were 45 native session completions, two native timeouts and one disk interruption.
Four slots delivered no patch. Three other patches failed at the delivery stage and six failed
at source checks. The grading receipts identify stages, not every underlying cause.
One independently accepted behavior-change patch came from a timed-out session and remains incomplete.
No failed slot was retried or reconstructed from working-tree edits.

One completed session wrote its patch outside the required location; that artifact was preserved
privately and never substituted for delivery. Another stopped after an upstream instruction requested
an unavailable external document. Neither missing delivery is silently relabeled as a tool defect.
The [workflow observations](results/workflow-observations.json) retain successful routes and friction separately.

The [contribution review](results/contribution-review.json) removes three earlier credits for
lookups that repeated source already read by the agent. It was published in `a25bacf55` before
independent verdicts were available. Original observations and the hosted grading inputs remain
preserved. The final summary applies that correction consistently with the other redundant lookups
and mere check listings. Acceptance counts and the failed benefit decision are unchanged by it.

## Complete cost and interventions

The [accounting](results/accounting.json) references the unchanged initial records by hash,
covering all 96 original slots without additional model calls.
Measured validation attempts sum to 56.89 minutes; collection spanned 128.46 minutes.
Review, approval and maintenance gaps are included in that span and do not measure human labor.
The local freeze took 70.44 seconds. The 24 local scripted rehearsals sum to 524.86 seconds.
Successful hosted qualification jobs sum to 1,166 seconds, including their 24 rehearsals;
independent grading took 147 job seconds. These scopes overlap where stated and are not billed costs.
Total preparation time, human labor, provider charges and cost per success remain unknown.

The largest sampled aggregate live RSS was 979.0 MiB. No memory stop occurred.
The approved 1.5 GiB proof profile and all other limits stayed unchanged.
Shared free disk fell below the 64 GiB workstation floor during one GLM graph attempt.
Authorized cleanup of unused local build cache and free-block trim restored headroom before
proceeding to the next unstarted slot. The interrupted outcome remains failed.
The outer batch controller also paused launches below a 65 GiB starting margin.
Approval-review refusals happened before launches and consumed no additional slots.
Shared workstation contention and provider latency limit causal timing interpretation.

Only reviewed records and exact delivered patches are published. Raw prompts, native streams,
working directories, provider records and account exports remain private. Zero catalog prices
are not observed account charges. This was guided fr use, not a test of passive tool availability.

## Decision and next work

Keep canonical proof discovery, checked draft diagnostics, stale-state refusal and exact delivery
for people or agents who explicitly need that workflow within its declared proof-marker boundary.
Use fr where a semantic preview, checked transaction, proof diagnostic or delivery receipt adds
an operation to the task. Repeating an ordinary source read merely to count tool use is not useful.

Do not add another wrapper, compiler or automatic proof-search route on these results.
No advertised capability is removed. Future consolidation needs consumer mapping, parity in
checks and recovery, and a migration decision. Broader source-proof and product obligations remain open.
The [active plan](../../../../PLAN.md#next-work) moves next to R2's complete runner-cost and
interrupted-collector recovery milestone, then the remaining R4 workflows and R5 release acceptance.
This study is complete; it does not authorize another live round.

## Provenance and replay

| Record | Purpose |
| --- | --- |
| [Implementation release](../validation-release.json) | Product frozen before reserved source inspection |
| [Qualification](qualification/qualification.json) | Task and isolated private controls, hosted and local admission |
| [Collection](results/collection.json) | Exact execution bindings and measurements |
| [Original observations](results/observations.json) | Unchanged reviewed collection before the contribution correction |
| [Collection summary](results/collection-summary.json) | Original ungraded export |
| [Contribution review](results/contribution-review.json) | Three explicit pre-verdict manual corrections |
| [Independent verdicts](results/grading.json) | Exact patch identities, stages and replay outcomes for all 48 slots |
| [Final summary](results/summary.json) | Original observations plus the correction and independent verdicts |
| [Decision](results/decision.json) | Bound conclusion, audience, limits and next work |

[Hosted grading](https://github.com/e6qu/fun-refactor/actions/runs/46668113762) used the original
qualified private image and task archives. Replay uses the
[collection commit](https://github.com/e6qu/fun-refactor/commit/624c7bf1f1576b9148dc8f3ca8750eda8ca7c8a4),
whose summary is still ungraded. The original hosted summary was verified before applying the
contribution correction; its hash is retained in the decision and accounting.
All patch hashes, frozen source bindings, 48 verdicts and both derived summaries were checked
under the mandatory local guard. The original initial-round records remain unchanged.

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
