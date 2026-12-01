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
The [initial comparison](tests/agent-eval/product-validation/initial/README.md) completed all 48 slots.
Independent grading accepted 17 artifacts; 15 attempts also completed within limits.
Complete acceptance was 9/24 with ordinary tools and 6/24 with fr. No profile met the benefit rule.
The 48 reserved validation slots remain unstarted.
[Earlier results](docs/evaluations.md#historical-agent-milestones) establish no general agent time or cost savings.

## Next work

Complete R3's reserved validation as one substantial PR. The improvement selected by the
[initial decision](tests/agent-eval/product-validation/initial/README.md#decision-and-next-capability)
merged in [#665](https://github.com/e6qu/fun-refactor/pull/665): discover an existing Lean theorem,
preserve its identity through checking, and deliver the checked patch.
The [implementation record](tests/agent-eval/product-validation/improvement/README.md) retains qualification and full CI.

The [implementation freeze](tests/agent-eval/product-validation/validation/README.md) records the integrated
candidate's passing post-merge gates before source inspection. Qualify the four drafted reserved tasks
with independent checkers, wrong answers and valid variations,
and obtain all 24 current hosted and local scripted admissions. Freeze exact inputs before the first call.
Run the remaining 48 slots once, independently grade every delivered patch and publish complete accounting
with the keep, revise or discard decision. Keep product code and skill instructions fixed throughout validation.
The initial rename result has an exact-text boundary limitation; make the new task boundaries explicit
without changing any original verdict. Do not retry failed slots or expand resource limits.

R2 follows this product decision: measure runner cost and qualify interrupted-collector recovery on the
orchestration merged in [#661](https://github.com/e6qu/fun-refactor/pull/661).
R4's other advertised obligations remain open; linked checks alone do not establish candidate qualification.
R5 qualifies the integrated release after these decisions and checks.

Deliver each complete capability in one PR.
Include implementation, interface behavior, examples, independent checks, affected evidence and documentation. Avoid syntax-sized PRs and unrelated bundles.
A milestone may need distinct initial-study, implementation and validation freezes.
Keep their evidence together and preserve the protocol order.

## Completion roadmap

| Milestone | State | Complete outcome |
| --- | --- | --- |
| R1. Support contract and usable proof admission | Inventory linked; hosted and local admission passed | Traceable feature obligations and a complete proof/agent workflow admitted under an explicit resource profile |
| R2. Repeatable qualification at controlled CI cost | Orchestration qualified; cost and recovery gates open | One affected-evidence workflow produces audited, fresh reports before the full gate |
| R3. Unfamiliar-task evaluation and product decision | Initial 48 graded; implementation frozen; reserved task qualification underway | Initial results, an evidence-led improvement or explicit no-change decision, and independent validation |
| R4. Complete the missing product workflows | Existing-package proof route merged with passing full CI; other obligations open | Each promised support cell has a complete checked workflow or an explicit approved scope change |
| R5. Integrated release acceptance | Open; packaging qualified | Installed artifacts, public claims and final evidence agree on the completed contract |

### R1. Support contract and proof admission

The [capability registry](src/capabilities.rs) and coverage guides now link admitted forms, independent checks and remaining owners.
The CLI, Python SDK, browser and audit surfaces distinguish implementation, qualification, agent validation and release status.
A single capability-driver example cannot establish all forms of an operation.

Keep three proof claims distinct: a theorem about a model, a checked operational-model connection,
and a proof covering source semantics. Record the existing Rust scalar connection as achieved within its trust boundary.
Keep broader extraction and source-proof obligations open until their own checks pass.

Resolve native proof admission with complete client, controller, frontend, exporter and checker measurements.
The approved proof ceiling is 1.5 GiB, with the existing 128 MiB admission reserve.
Non-proof attempts retain 768 MiB; both tool setups use the same task profile.
The [profile revision](tests/agent-eval/product-validation/README.md#proof-resource-profile) preserves all other study limits.
Freeze it before measurement and retain the original failed 768 MiB results.
Do not raise workstation limits or reinterpret an old result under a new protocol.
All 24 native rehearsals must pass on the candidate before live calls.
The hosted and [local release runs](tests/agent-eval/product-validation/memory/README.md#native-workflow-qualification)
each passed all 24 cases, including six proof rehearsals. Local receipts bind the current tools, source and qualified archives.
Revalidate these bindings when freezing live work; earlier partial local receipts cannot substitute.

Investigate another compiler or allocator only after allocation or mapping evidence identifies a plausible saving.
Two failed diagnostic cycles require a hypothesis review. A repeated refusal keeps admission blocked;
it does not prevent independent product or CI work.

**Done:** the support inventory has no unowned promise, proof claims match their evidence,
and complete native admission passes under the reviewed profile. Historical failures remain visible.

### R2. Repeatable qualification

Build on the [evidence preflight](docs/evidence-refresh.md) and existing collectors.
The affected-evidence coordinator now selects families, saves resumable execution state and authenticates publication receipts.
Its hosted controls cover failed collection, interrupted dispatch and unexpected branch changes.
Declare report dependencies once; include current reports outside the earlier A–D catalog.
Orchestrate affected collection, independent audit, sequential publication and final freshness checks.
Reuse compatible builds with exact source and toolchain identities. A skipped affected report must fail the gate.

Separate immutable historical replay from current-candidate qualification without dropping their integrity checks.
Measure runner work, elapsed time, artifact storage and failure recovery for a complete feature qualification.
Keep full builds and large regeneration on GitHub. Do not add another publication workflow per small language feature.

**Done:** one entry point qualifies a representative feature change and resumes safely after a failed collector.
It reduces duplicated runner work with unchanged correctness and provenance checks.

### R3. Unfamiliar-task evaluation

The existing [product protocol](tests/agent-eval/product-validation/README.md) owns tasks, limits and admission.
It reserves 48 initial and 48 validation slots across refactoring, graph/analysis, behavior changes and proof work.
This plan neither restarts stopped studies nor authorizes additional calls.

Freeze checks, exact profiles, task order, decision rules and budgets before the initial round.
Count all outcomes and complete costs, including instructions, setup, child processes, retries and human intervention.
Report correctness, completion within limits, matched successful times and spending per success separately.
Keep unavailable charges unknown. Preserve failed and unstarted slots.

Use initial evidence to select R4's highest-value improvement, or record why no change is justified.
Keep validation projects unread until the initial decision and candidate implementation are frozen.
Run the reserved validation round without tuning on it. Publish negative and inconclusive outcomes.
An old timing failure stays an old timing failure; any prospective completion rule needs its own frozen protocol.

**Done:** both rounds have complete accounting and independent grading, with a supported product decision.
If no benefit emerges, state which audience or workflow remains justified and which complexity to remove.
Do not claim general savings from a successful familiar example or smaller replies.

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
Keep unrelated obligations moving even when the live study is blocked.

### R5. Integrated release acceptance

Reuse the existing package and complete-bundle qualification; do not rebuild a second release system.
Run full hosted checks, installed CLI/SDK/browser examples, independent patch/proof checks and release replay on the final candidate.
Reconcile the README, references, skill, website and support inventory with those artifacts.
Keep original reports intact and refresh current evidence only when its recorded inputs change.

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
