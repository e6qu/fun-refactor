# Continue work toward completion

[PLAN.md](../PLAN.md#next-work) owns priorities, dependencies and completion gates.
The [critical review](completion-review.md) records simplification and redesign opportunities.
Use the [coverage guides](README.md#find-supporting-details) for supported behavior and
[BUGS.md](../BUGS.md) for actionable defects. Do not maintain another backlog here.

## Starting state

[PR #659](https://github.com/e6qu/fun-refactor/pull/659) merged dictionary iteration and live views,
tuple keys and indexed in-place updates as one feature. Its qualification passed 615 programs,
1,230 paired cases and 2,701 SDK checks, retaining 352 incomplete cases and 18 refusals.
The [analysis guide](analysis-coverage.md) and [Python contract](python-contract.md) own the current limits.
Check the candidate's hosted release and deep-validation results before describing it as qualified for release.

The [Gruszka package check](gruszka-checks.md) is available through checked delivery.
Its generated-package qualification passed under 1 GiB on Linux and ARM macOS.
Lean remains the frontend; full-Std reference export remains unqualified at that ceiling.

## Operational blockers

The [product comparison](../tests/agent-eval/product-validation/README.md) remains at 0 of 96 live attempts.
Six native non-proof checks passed; the proof check stopped above its unchanged 768 MiB ceiling,
leaving 17 rehearsals unstarted. All 24 must pass on the candidate before calls.
R1 owns the resource-profile decision and complete admission. Hosted Gruszka success does not admit native clients.
Keep validation projects unread until the initial-round decision and implementation are frozen.

The local guard previously refused because process monitoring was unavailable.
Re-establish an admitted environment before local workloads; do not bypass the guard.
The [workstation rules](development.md#working-on-a-shared-desktop) own disk, CPU, memory and deadline limits.
Full builds, full gates and large evidence regeneration run on GitHub.

## Prepare the next complete change

R2 qualification automation is the current implementation package while native admission remains blocked.
The [coordinator](evidence-refresh.md) now has affected-family planning, resumable collection and audited publication.
Complete its hosted qualification before treating R2's cost and recovery gates as met.
Read its acceptance gate and the [dogfooding loop](development.md#dogfood-fr-on-its-own-development) before choosing an exercise.
Use the [portable skill](../skills/fr/SKILL.md) where fr supports the task.
The [proof guide](agent-formalization.md), [checked workflow](agent-workflow-guide.md)
and [recovery guide](host-recovery.md) own command behavior; keep examples there.

Run the [evidence preflight](evidence-refresh.md) before collecting affected current reports and before full CI.
Publish reports sequentially so branch updates do not race. Use the
[hosted documentation review](development.md#review-documentation-changes-on-github) after changing guides or skills.
Keep implementation, examples, interface behavior, independent checks and documentation in the same complete capability PR.

[Historical studies](evaluations.md#historical-agent-milestones) retain their original outcomes and limits.
The original M3 timing gate is unmet; later 300-second successes do not close it.
Stopped studies stay stopped. Credentials, prompts, provider exports and raw native transcripts remain local;
publish only the protocol's reviewed records. Unknown charges remain unknown.
