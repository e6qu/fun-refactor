# Initial unfamiliar-task results

All 48 initial attempts ran on November 30, 2026. Independent grading accepted 17 artifacts;
15 attempts also completed within all requirements. Complete acceptance was 9/24 with ordinary tools
and 6/24 with fr. No agent met the frozen benefit rule. At this report's freeze, all 48 reserved
validation slots were unstarted; the later [validation report](../validation/README.md) owns their outcomes.

**Decision: revise the existing Lean proof workflow.** Improve discovery, target selection, checking
and delivery as one capability, then freeze the implementation before reserved validation.
The [protocol](../README.md) and [active plan](../../../../PLAN.md#next-work) retain their original limits and gates.

## Outcomes

Each agent had eight attempts per setup, covering four families twice.
“Complete” requires an independently accepted artifact, native completion, accounting and resource compliance.
The fr benefit rule additionally requires contributing fr actions and both successful repetitions in each matched family.

| Agent | Ordinary artifacts accepted | Fr artifacts accepted | Ordinary complete | Fr complete |
| --- | ---: | ---: | ---: | ---: |
| Codex Luna Fast | 5/8 | 4/8 | 5/8 | 4/8 |
| GLM Flash | 2/8 | 2/8 | 2/8 | 2/8 |
| Kimi K3 | 3/8 | 1/8 | 2/8 | 0/8 |
| Total | 10/24 | 7/24 | 9/24 | 6/24 |

| Family | Ordinary complete | Fr complete | Interpretation |
| --- | ---: | ---: | --- |
| Refactoring | 0/6 | 0/6 | Every patch violated the exact-text source boundary described below |
| Graph and analysis | 2/6 | 1/6 | Public schema checks alone did not establish the complete graph answer |
| Behavior change | 1/6 | 2/6 | One further fr artifact passed but its native attempt timed out |
| Proof | 6/6 | 3/6 | Repeated discovery and target errors; one complete integrated fr route succeeded |

Native clients reported 34 completions and 14 failures: twelve timeouts and two disk-floor interruptions.
There were 39 submitted patches. One native-completed session explicitly left patch delivery undone.
Two accepted Kimi artifacts came from timed-out attempts and remain incomplete.
No failed slot was retried or reconstructed from its candidate directory.

No profile had an eligible matched family under the contribution and repetition rules.
There is therefore no matched-time benefit estimate. Two repetitions do not establish general success rates.
The [graded summary](results/summary.json) retains per-attempt usage, elapsed time, contributions and acceptance.

## What the failures establish

The rename checker requires exact file contents after replacing word-boundary `to_int` tokens with `parse_int`.
All twelve submitted patches also changed `test_to_int_regexp_without_group` to `test_parse_int_regexp_without_group`.
That violates the frozen boundary before private behavior checks run. The request to update tests left room
for a broader interpretation than the exact checker permits. Zero acceptance does not establish twelve broken APIs.
The [boundary review](results/rename-boundary-review.json) binds this observation to every original patch.
Keep all verdicts; future task freezes should state permitted changes explicitly and qualify variation controls.

Five of six fr proof attempts received an empty result from `proof list specs`.
Qualified `Product.clamp_bounds` targets were rejected in three attempts, while the short target worked.
Both Codex attempts ultimately supplied their proofs through ordinary edits and Lean checks;
redundant symbol lookup was not credited as a contribution.
GLM's second attempt used the short target, corrected warnings from draft diagnostics,
passed checking and delivered an independently accepted patch through `proof save --deliver`.
This supports repairing the existing route. It does not prove that discovery caused every timeout
or that every rejected draft contained valid Lean tactics.

Other [reviewed observations](results/workflow-observations.json) include guessed check commands,
lost transaction identifiers in truncated output, original source appearing in recursive searches of fr history,
and incomplete or malformed patch delivery. These remain separate hypotheses.
The independent receipt reports the failed stage, not every underlying diagnostic; do not infer an exact cause from a stage alone.

## Complete cost and interventions

The measured attempt times sum to 79.34 minutes. Collection spanned 101.43 minutes, including review and maintenance gaps.
The local freeze took 17.80 seconds; the independent grading job took 168 seconds including setup and publication.
These are different scopes. Total prior preparation time, human labor, provider charges and cost per success are unknown.
Inter-attempt gaps are not a measurement of human labor. Zero catalog prices are not observed account charges.

The largest sampled aggregate RSS was 937.5 MiB; no memory stop occurred.
The approved 1.5 GiB proof profile and all other limits stayed unchanged.
Two ordinary-tool GLM attempts stopped when shared disk space fell below 64 GiB.
Authorized cleanup removed old regenerable Go cache and inactive temporary compiled output;
one additional cleanup occurred between attempts. Source, Git data and study records were preserved.
After the second interruption, the outer coordinator required 72 GiB before starting another slot.
That maintenance margin did not change an attempt's frozen disk floor or budget.
Keep both interrupted outcomes; shared workstation contention limits causal interpretation.

The [accounting record](results/accounting.json) retains all 48 unstarted validation slots,
resource totals, maintenance receipts and unknown costs. Attempts used fresh native sessions serially,
with fixed models and settings: Codex `gpt-6-luna` high/Fast, GLM `glm-5.3-flash` high and non-Pro Kimi `k3` high.
The fr setup required reading its skill and a contributing action, so this tests guided use.
Some extra local tests lacked optional dependencies; supplied checks and hosted grading were unchanged.
Raw prompts, native streams, candidate archives and account exports remain private.

## Decision and next capability

The [frozen proposal](results/decision.json) binds the graded records before any product or skill change.
Make an existing Lean package discoverable, return a canonical theorem target that all proof commands accept,
and carry the unchanged claim through diagnostics, independent checks and exact patch delivery.
Predict fewer target-selection failures and more complete proof deliveries. Timing and cost benefits remain unproven.

Use at most two small deterministic diagnostic cycles on this obstacle, with ordinary development packages.
Qualify namespaces, duplicate names, renamed and moved packages, unsupported sources, invalid proofs,
stale state and patch reversal/replay. Preserve the successful short-target route and fixed-claim checks.
Update affected CLI, SDK and portable skill guidance together; avoid adding another wrapper or compiler.
No product or skill correction is included in this initial-results freeze.

Freeze that implementation before opening reserved validation source. Then run the reserved round once
under its original limits and benefit rule. A negative validation result must remain visible.
The broader advertised support obligations and historical M3 failure remain open.

## Provenance and review

| Record | Identity or purpose |
| --- | --- |
| Product baseline | [eff8f5c1](https://github.com/e6qu/fun-refactor/commit/eff8f5c1ca342cbf5c386344402b5298f84c902d), merged PR #662 |
| Original collection | [2f3bce63](https://github.com/e6qu/fun-refactor/commit/2f3bce632e1959fda29563f240e8fa95546aeae5), before grading |
| Qualification | [Run 46297611019](https://github.com/e6qu/fun-refactor/actions/runs/46297611019), original private checker and task archives |
| Independent grading | [Run 46384190329](https://github.com/e6qu/fun-refactor/actions/runs/46384190329), all 48 original slots |
| Frozen inputs | [Collection](results/collection.json), exact implementation, instruction and schedule hashes |
| Original observations | [Observations](results/observations.json), reviewed contributions and failures |
| Before grading | [Collection summary](results/collection-summary.json), unchanged original export |
| After grading | [Verdicts](results/grading.json) and [summary](results/summary.json), retained hosted artifacts |

Grading replay must use the original collection commit, whose summary is still ungraded.
The final graded summary and verdict hashes are bound by the decision; they are inputs to a future validation release.
Exact patch hashes, frozen implementation bindings and all 48 derived outcomes were checked locally under the mandatory guard.

Development also used fr 0.108.0 to find `selected_local.freeze`, returning its signature and an explicitly
limited 2,048-byte source prefix. The remaining source was read separately. That helped locate the freeze path;
it did not provide a complete function or establish an unfamiliar-task benefit.
