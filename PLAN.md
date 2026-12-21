# Complete fr through useful, checked workflows

Fr should help a person or coding agent find code, make precise changes and deliver checked results within explicit resource limits.
Completion covers graphs, analysis, refactoring, targeted changes, translation, proofs,
recovery and the public interfaces. Agent comparisons test usefulness across that scope.

## Completion contract

| User job | Required result |
| --- | --- |
| Understand code | Source-linked declarations, callers, values and effects, with unresolved behavior and search limits visible |
| Refactor or translate | A coordinated change preserving its declared behavior, arithmetic and evaluation order; independent checks and patch replay pass |
| Repair or extend | A patch whose tests reject the original mistake or missing feature and accept the requested behavior |
| Prove a property | Acceptance of the fixed claim, disclosed assumptions and source/model connection, fresh evidence and checked delivery |
| Resume and ship | Correct invalidation, recovery and interface handoff; installable artifacts reproduce the supported workflows |

Preserve comments, formatting and unrelated source when the operation promises it.
Syntax acceptance, behavior tests, model proofs and source-implementation proofs establish different claims.
Keep those distinctions in reports and release documentation.

Complete the declared support contract, rather than claiming support for arbitrary programs.
Existing advertised features remain obligations. A proposed removal needs a recorded scope decision,
consumer impact and migration plan; relabeling a missing feature as unsupported does not close it.
The [critical review](docs/completion-review.md) records simplification opportunities and their decision gates.

## Current position

The core graph, change, proof, recovery and packaging workflows have landed.
[PR #659](https://github.com/e6qu/fun-refactor/pull/659) completed the combined Python dictionary milestone.
The coverage guides own exact supported forms, examples and checks:

| Area | Authoritative coverage | Remaining completion question |
| --- | --- | --- |
| Graphs and analysis | [Analysis inventory](docs/analysis-coverage.md), [Python contract](docs/python-contract.md) | Which promised forms still block complete repository tasks? |
| Changes and translation | [Operation inventory](docs/refactoring-coverage.md) | Does each declared language/operation support discovery, preservation, refusal and delivery? |
| Proofs | [Proof coverage](docs/proof-coverage.md), [source connections](docs/agent-formalization.md) | Which claims have checked model connections, and which still trust extraction? |
| Interfaces and recovery | [Interface coverage](docs/interface-coverage.md) | Can each assigned workflow resume and deliver through its declared interface? |
| Distribution | [Package qualification](docs/product-qualification.md) | Does the final installed candidate satisfy the same support contract? |
| Agent usefulness | [Comparison protocol](tests/agent-eval/product-validation/README.md) | Does the integrated product help on unfamiliar tasks at acceptable complete cost? |

Read current support with `fr capabilities` and `fr --json audit`.
Keep their changing totals out of this plan.

Gruszka generated-package qualification passed under its recorded 1 GiB hosted ceiling.
Lean still supplies elaboration and tactics. The complete pipeline did not reduce memory use.
[Native admission](tests/agent-eval/product-validation/README.md#preparation-and-grading) now has an approved 1.5 GiB proof profile.
Its original 768 MiB failure remains recorded. All 24 hosted and all 24
[local release rehearsals](tests/agent-eval/product-validation/memory/README.md#native-workflow-qualification) passed.
Local admission resumed after authorized cache cleanup restored the required disk headroom; no limits changed.
The [initial comparison](tests/agent-eval/product-validation/initial/README.md) and
[reserved validation](tests/agent-eval/product-validation/validation/README.md) completed all 96 slots.
Initial complete acceptance was 9/24 with ordinary tools and 6/24 with fr; validation was 19/24 and 15/24.
No profile met the frozen benefit rule in either round. All six validation fr proof attempts completed,
but matched proof times were longer than ordinary tools. Keep the corrected checked workflow;
claim no general agent time, cost or memory savings. Different tasks between rounds do not isolate its effect.
[Earlier results](docs/evaluations.md#historical-agent-milestones) retain their original limits and outcomes.

## Next work

[v0.113.1](#r5-integrated-release-acceptance) verified the selected R4 sequence in an integrated release.
Every capability now names an independent check, and `fr capabilities` prints the forms each check runs.
Choose the next R4 workflow from a blocked user task or from a form a check's scope leaves open.
Keep unsupported forms visible in those scopes and in the coverage guides.

R2's [matched hosted comparison](docs/evidence-refresh.md#matched-hosted-comparison)
qualified checkpoint execution on one report refresh. Use it when runner occupancy
matters and a handoff can wait. Use blocking execution when avoiding another queue
matters more.

R3 is closed with a [keep decision](tests/agent-eval/product-validation/validation/results/decision.json)
for the corrected existing-package proof route, not a general acceleration claim.
All 96 live slots are exhausted. Preserve failures, unknown costs and the original source freezes;
this roadmap does not authorize another round.
R5 established release acceptance for the checked forms. It did not close the remaining support obligations.

Deliver each complete capability in one PR.
Include implementation, interface behavior, examples, independent checks, affected evidence and documentation. Avoid syntax-sized PRs and unrelated bundles.
A milestone may need distinct initial-study, implementation and validation freezes.
Keep their evidence together and preserve the protocol order.

## Completion roadmap

| Milestone | State | Complete outcome |
| --- | --- | --- |
| R1. Support contract and usable proof admission | Complete within the declared profile | Traceable feature obligations and a complete proof/agent workflow admitted under an explicit resource profile |
| R2. Repeatable qualification at controlled CI cost | Qualified on one matched hosted workload, with recovery controls | One affected-evidence workflow produces audited, fresh reports before the full gate |
| R3. Unfamiliar-task evaluation and product decision | Complete: all 96 accounted for; keep the corrected proof route, no general benefit demonstrated | Initial results, an evidence-led improvement or explicit no-change decision, and independent validation |
| R4. Complete the missing product workflows | Selected proof, analysis, refactoring, translation and handoff work landed; broader obligations remain in the coverage guides | Each promised support cell has a complete checked workflow or an explicit approved scope change |
| R5. Integrated release acceptance | Verified on v0.113.1 for the checked workflows | Installed artifacts, public claims and final evidence agree on the completed contract |

### R1. Support contract and proof admission

The [capability registry](src/capabilities.rs) and coverage guides now link admitted forms, independent checks and remaining owners.
The CLI, Python SDK, browser and audit surfaces distinguish implementation, qualification, agent validation and release status.
A single capability-driver example cannot establish all forms of an operation.

Keep three proof claims distinct: a theorem about a model, a checked operational-model connection,
and a proof covering source semantics. Record the existing Rust scalar connection as achieved within its trust boundary.
Keep broader extraction and source-proof obligations open until their own checks pass.

Native admission passed all 24 hosted and all 24 local workflows for both the initial candidate
and reserved-validation candidate. The [validation receipts](tests/agent-eval/product-validation/validation/README.md#qualification-and-execution-freeze)
bind the latter source, archives, clients, checkers and guard. Proofs use the approved 1.5 GiB ceiling
with a 128 MiB admission reserve; non-proof attempts retain 768 MiB. The higher ceiling is not a memory reduction.
The [memory record](tests/agent-eval/product-validation/memory/README.md) preserves the original 768 MiB failures.

Revalidate admission only when a future authorized workflow requires it. Do not restart the completed study.
Investigate another compiler or allocator only when allocation or mapping evidence identifies a plausible saving.

**Done:** the support inventory has no unowned promise, proof claims match their evidence,
and complete native admission passes under the reviewed profile. Broader source-proof obligations remain R4 work.

### R2. Repeatable qualification

Build on the [evidence preflight](docs/evidence-refresh.md) and existing collectors.
The affected-evidence coordinator now selects families, saves resumable execution state and authenticates publication receipts.
Its hosted controls cover failed collection, interrupted dispatch and unexpected branch changes.
The [matched hosted comparison](docs/evidence-refresh.md#matched-hosted-comparison) confirms
checkpoint execution can release the runner between child jobs and still pass final freshness.
Cancellation and stale-source tests exercise the coordinator with controlled GitHub responses.
Declare report dependencies once; include current reports outside the earlier A–D catalog.
Orchestrate affected collection, independent audit, sequential publication and final freshness checks.
Reuse compatible builds with exact source and toolchain identities. A skipped affected report must fail the gate.

Separate immutable historical replay from current-candidate qualification without dropping their integrity checks.
Measure runner work, elapsed time, artifact storage and failure recovery for a complete feature qualification.
Keep full builds and large regeneration on GitHub. Do not add another publication workflow per small language feature.

**Done:** one entry point qualifies a representative feature change and resumes safely after a failed collector.
It reduces duplicated runner work with unchanged correctness and provenance checks.

### R3. Unfamiliar-task evaluation

Complete. The [protocol](tests/agent-eval/product-validation/README.md) owns the unchanged 96-slot schedule,
limits and benefit rule. The initial result selected one proof correction; its implementation and freeze
preceded reserved source inspection. Both rounds retain every attempt and independent verdict.
The [final decision](tests/agent-eval/product-validation/validation/README.md#decision-and-next-work)
keeps that route for checked theorem selection, diagnostics and delivery. It does not establish general savings.

No profile met the benefit rule. A valid late artifact remains incomplete; unavailable charges remain unknown.
The final report preserves a pre-verdict correction of three redundant-lookup contribution credits,
with unchanged acceptance counts and benefit decisions. Different tasks across rounds prevent causal attribution.

Use these results to choose complete workflows and remove redundant calls from development practice.
Do not add another wrapper or compiler experiment on this evidence. Retiring advertised behavior still needs
consumer mapping, parity checks and a migration decision; no such removal is implied by the study.

**Done:** both rounds have complete accounting and independent grading, with a supported product decision.
The study used all 96 slots; a new live study would need its own authorization and protocol.

### R4. Complete missing workflows

Select work by a named blocked user task or an uncovered advertised obligation.
Bundle the semantic families needed for a complete capability; do not march through Python operators by default.
For another language, declare its intended operation and semantic profile before adding grammar coverage.

- **Analysis:** finish promised scope, import, call, alias, mutation, exception and initialization behavior.
  Retain uncertainty in graph export, impact analysis and downstream edits; invalidate dependent results after changes.
- **Refactoring and translation:** cover consumer discovery, signatures, structural edits, recipes, configuration, cross-language links and framework transformations.
  Preserve their arithmetic and runtime contracts.
- **Proofs:** close the declared existing/new implementation obligations with checked correspondence,
  false-claim controls and invalidation. Model hashes and boundary examples alone cannot close them.
- **Interfaces:** qualify CLI, SDK and browser workflows where promised, including stale-state refusal,
  recovery and native handoff. Keep intentional differences explicit.

For each capability, include positive, negative, ambiguous and unsupported cases with independent execution or compiler checks.
Cover original imports, renamed/moved variants, error ordering, cache invalidation and fresh-checkout replay where relevant.
Use the [critical review](docs/completion-review.md) to decide whether to extend, simplify or replace an implementation.

**Done:** the R1 inventory has no missing promised workflow. Any scope change includes its rationale and consumer migration.
Keep independent obligations moving when another workflow is blocked.

The selected sequence delivered the [existing Rust proof](https://github.com/e6qu/fun-refactor/pull/670),
[spec-first Rust proof](https://github.com/e6qu/fun-refactor/pull/671),
[cross-file Python analysis](https://github.com/e6qu/fun-refactor/pull/673),
[TypeScript refactoring](https://github.com/e6qu/fun-refactor/pull/675),
[checked Go translation](https://github.com/e6qu/fun-refactor/pull/676), and
[browser-to-native handoff](https://github.com/e6qu/fun-refactor/pull/678).
Their checked forms do not extend to every operation or language in the support inventory.

### R5. Integrated release acceptance

Use the existing [complete-bundle qualification](docs/product-qualification.md) to replay the handoff and Lean lesson from the actual downloads.
Keep the checked forms, unsupported forms and release status distinct.
Run full hosted checks, installed CLI/SDK/browser examples, independent patch/proof checks and release replay on the final candidate.
Reconcile the README, references, skill, website and support inventory with those artifacts.
Keep original reports intact and refresh current evidence only when its recorded inputs change.

[v0.113.1](https://github.com/e6qu/fun-refactor/releases/tag/fun-refactor-v0.113.1) was the first tagged release to pass this gate.
The [release checks](docs/product-qualification.md#first-verified-release) bind the installed replay to all 20 published assets.
The existing evidence limits still apply. The model theorem in the release lesson does not prove correspondence to Rust source.

**Done:** every promised workflow has its required evidence, the final hosted gates pass,
and published claims disclose unsupported forms, trust boundaries and measured agent outcomes.
Regular releases may continue; packaging success alone does not declare full-product completion.

## Target agents

| Application | Exact model | Required setting |
| --- | --- | --- |
| Codex | `gpt-6-luna` | Fast mode; record the effective service tier |
| OpenCode2 | `zai-coding-plan/glm-5.3-flash` | High reasoning for the product comparison |
| OpenCode2 | `kimi-code-plan-global/k3` | Non-Pro Kimi K3; high reasoning for the product comparison |

Freeze client versions and effective settings before calls; reject model substitutions.
Historical studies retain their original settings. [Comparison policy](docs/product-review.md) owns accounting and interpretation.

## Generalization requirements

- Fix independent requirements before extending support. Production rules must not depend on benchmark names, paths or expected answers.
- An incomplete analysis cannot establish absence. A model proof cannot establish its source connection by itself.
- Keep familiar development examples separate from reserved validation tasks.
- Preserve failures and original acceptance rules. A scope or protocol change never rewrites historical success.
- Run checks that establish the requested behavior. Refactoring preserves behavior; repairs deliberately change it.

## Working rules and record ownership

[Development](docs/development.md#working-on-a-shared-desktop) owns workstation limits and hosted checks.
A guard refusal stops local workloads; full builds and large evidence collection belong on GitHub.
[Dogfood fr](docs/development.md#dogfood-fr-on-its-own-development) on suitable development tasks.
Record useful results, friction, fallbacks and independent checks in each capability PR.
Feed those observations into R1's support inventory and R4's workflow choices; self-use remains familiar-project evidence.

| Record | Owns |
| --- | --- |
| This plan | Active priorities, dependencies and completion gates |
| [Critical review](docs/completion-review.md) | Evidence and decision gates for cuts, simplification and replacement |
| [Coverage guides](docs/README.md#find-supporting-details) | Current supported forms, checks and limitations |
| [Handoff](docs/continuity.md) | Starting state and operational blockers |
| [Bug list](BUGS.md) | Actionable defects |
| [Evaluation index](docs/evaluations.md) | Original studies, outcomes and evidence interpretation |
| [Earlier qualification report](docs/roadmap-status.md) | Original A–D acceptance and integrity, separate from active priorities |

The [previous plan](https://github.com/e6qu/fun-refactor/blob/f4d12b61ed140542c9f012dd97aebdcd92ef46fd/PLAN.md)
retains the merged PR chronology and original M1–M3 conditions. Those records remain auditable without maintaining a second active backlog.
