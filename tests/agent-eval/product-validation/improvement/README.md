# Complete the existing Lean proof route

The [initial decision](../initial/results/decision.json) selected discovery, target identity,
checking and delivery as one capability before any product change.
The [initial results](../initial/README.md) remain unchanged. The implementation was frozen before
[reserved validation](../validation/README.md), which has now completed all 48 slots.
All six fr proof attempts passed; ordinary tools also completed all six, with shorter matched times.
The decision keeps this checked workflow without a general speed or cost claim.

## Diagnosis and correction

One [deterministic diagnostic](discovery-baseline.json) reproduced the two source-level causes on a synthetic package:
discovery selected named debt entries rather than proof regions, and target lookup matched marker names rather than qualified theorem names.
The unchanged binary returned zero targets for a marked theorem without a debt label.
Its qualified name failed while its marker alias worked. Missing input paths already refused.
No second diagnostic cycle or model call was needed to identify these causes.

The existing proof commands now share a namespace-aware resolver.
Discovery includes marked proofs without debt labels and retains completed proofs for repair.
It reports scanned files, marked regions, unmarked theorems and omissions separately.
Returned targets include theorem namespaces; sections do not become namespaces.
Canonical names take precedence. Other declared-name and marker aliases require a unique match.
Marker text inside strings or block comments cannot remove fixed context from a goal's identity.

The supported editing boundary remains explicit paired proof markers around the complete `by` body of a named theorem or lemma.
Unmarked theorems remain visible as counts, outside this editing boundary.
Discovery skips Lake configuration and generated dependency directories; checking still binds package configuration and source inputs.
The [CLI contract](../../../../CLI.md#fr-proof) owns the limits and exact report meanings.

## Qualification

[CLI and proof qualification](https://github.com/e6qu/fun-refactor/actions/runs/46486479510) passed on `22d04998e8a6ce699554844ed5e6d1cc9035595f`
through the existing [workflow](../../../../.github/workflows/cli-usability.yml).
The checks cover namespace and section identity, duplicate short names, Unicode names, attributes, malformed regions and misleading marker text.
End-to-end controls use fresh and moved packages, both Lake configuration formats and the target returned by discovery.
They exercise goal inspection, invalid-proof rejection, accepted checking, checked delivery, undo/redo and independent Git patch reversal/replay.
The Python SDK parses the same native discovery, task, state and attempt reports.
The full gate subsequently passed on `b630f470b13b94f57768e65a88eee031741c43e3`, and
[PR #665](https://github.com/e6qu/fun-refactor/pull/665) merged as `1dbd60b46f3c8f3b3136d06419323baf6fb94dc4`.

Development qualification retained its failures:
[the first run](https://github.com/e6qu/fun-refactor/actions/runs/46465963201) exposed marker comments consumed by Lean's layout scanner;
[the second](https://github.com/e6qu/fun-refactor/actions/runs/46470051902) exposed dotted namespace fields and unsupported synthetic Unicode identifiers.
[The third](https://github.com/e6qu/fun-refactor/actions/runs/46480969369) passed the complete new package route, resolver, SDK and skill checks,
but retained one assertion for the old fixture character. The fixture correction preserves the Unicode location check.
The [source-language, scalar and authoring controls](https://github.com/e6qu/fun-refactor/actions/runs/46486431768) all passed on the same implementation.
These are implementation checks, separate from the initial-study diagnostic budget and reserved agent validation.

The [affected-evidence qualification](https://github.com/e6qu/fun-refactor/actions/runs/46488253224)
passed all 22 stages on their first attempts, publishing audited reports and passing final preflight:
41 current source-bound reports and six reports without source bindings.
Its coordinator elapsed time was 7,352 seconds; this is neither aggregate runner work nor billed cost.
It establishes no reduction in CI cost. Integrating main's later release metadata kept 40 source-bound reports current;
the saved-answer report binds the SDK version, so release integration requires a fresh measurement of that family.

The full PR gate found a project replay from release 0.108.0 after integration advanced the package to 0.109.0.
Normalized source freshness missed that explicit release requirement.
Preflight now checks that explicit release and selects fresh project replay before the full gate.
Regression controls cover release-only changes, malformed release fields and the resulting qualification plan.
The original replay remains available with its recorded release.

The final [main CI run](https://github.com/e6qu/fun-refactor/actions/runs/46540395583) passed on its first attempt.
The [skill gate](https://github.com/e6qu/fun-refactor/actions/runs/46540395579) and
[comparison preparation](https://github.com/e6qu/fun-refactor/actions/runs/46540395522) passed after retrying only
jobs stopped during checkout or setup, before their controls ran. Their original failures remain visible.
Release integration also received fresh saved-answer and project-replay evidence before that final gate.

These deterministic controls do not establish an agent benefit.
Reserved validation observed no canonical-target failure and accepted all six fr proof deliveries
within the original limits. Different tasks between rounds prevent attributing the result solely
to this correction. No profile met the frozen benefit rule; original outcomes and limits remain intact.

## Development observations and resources

Dogfooding fr 0.108.0 returned the complete 3,571-byte `formal_goals` implementation under a 4,096-byte source budget.
That exposed the named-debt selection directly. The guarded lookup used 0.31 sampled CPU seconds and 0.36 seconds elapsed.
The baseline diagnostic took 0.13 seconds under the guard and made no Lean or provider calls.
These familiar development observations cannot establish unfamiliar-task time or cost savings.
The admitted fr parser also checked both repaired Unicode location fixtures under the guard: two files, no syntax errors, 0.13 seconds elapsed.
The hosted skill check executed all 67 shell examples. Its Lean route uses 4,401 instruction bytes, versus 4,374 on main: an increase of 27 bytes.
The largest Lean route uses 7,155 bytes, within the unchanged 7,168-byte bound.
Proof commands retain their response and checking limits. The reserved report accounts for
instructions and complete tool work together; these development measurements establish no reduction in agent cost.

The local disk guard stopped formatting below 64 GiB free.
Previously authorized cleanup removed 4.72 GiB of old regenerable Go cache and restored about 68 GiB free, without changing limits.
Formatting then passed under the unchanged guard. Focused local pytest execution was unavailable because the admitted Python environment lacks pytest;
the hosted workflow installs and runs the required SDK checks.
Full builds, proof qualification and evidence regeneration remain on GitHub.
The approved proof ceiling remains 1.5 GiB; this change makes no memory-reduction claim.

The [validation release](../validation-release.json) records the qualified implementation before reserved source inspection.
The [active plan](../../../../PLAN.md#next-work) owns subsequent work; this record does not create another backlog.
