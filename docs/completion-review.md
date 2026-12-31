# Decide what to keep, simplify or replace

This review supports the [completion roadmap](../PLAN.md#completion-roadmap).
It separates measured results from engineering hypotheses.
It names work to investigate. It removes no public functionality and changes no frozen study limit.

- The [completed comparison](../tests/agent-eval/product-validation/validation/README.md) accounts for 96 attempts. No profile met the benefit rule.
- The corrected proof route stays for explicit checking and delivery. General time and cost savings remain unproven.
- Each analysis capability now has an independent check. Those checks found real defects in small written programs.
- Small programs cannot show how fr behaves on shipped code. The [real-test protocol](real-tests.md) supplies that measurement.

## Choose work from real tests

| Observation | Decision |
| --- | --- |
| Every scope statement names forms that stay open, and it always will | Stop choosing work from an open form alone |
| The agent study predates the later fixes | Measure again with [local sessions](real-tests.md#local-opencode-sessions), after the checks agree |
| R4 had no rule that ends it | Close R4 by the [three conditions](../PLAN.md#r4-complete-missing-workflows) in the plan |
| An evidence refresh takes one to four hours for each PR | Batch related fixes from one real-test round into one capability PR |

## Keep the product centered on complete jobs

Fr's useful unit is a checked investigation, change or proof that a user can finish and deliver.
Language counts, command counts, model theorems and passing fixtures each describe only part of that result.
Keep source-linked analysis, precise edits, explicit uncertainty, transactions, independent checks and replay as the core.
Keep the existing package qualification and native/browser separation.

The broad product contract remains in scope: analysis, graphs, refactoring, translation,
framework and configuration changes, proofs, recovery and public interfaces.
Choose implementation order by blocked tasks and advertised gaps.
Record a scope decision and consumer migration before retiring any advertised behavior.

## Decisions and opportunities

| Area | Evidence or observation | Decision and next gate |
| --- | --- | --- |
| Planning and historical studies | PLAN, the handoff and the generated A–D report repeated different work sequences | Keep active priorities only in PLAN. Preserve original results and acceptance separately. Remove stopped-study restart instructions from current routing |
| Dogfooding | The repository itself exercises Rust, Python tooling, proofs, packaging and recovery | Use fr on suitable development tasks and retain friction, fallbacks and independent checks. Feed observed gaps into R1/R4; familiar self-use cannot replace reserved validation |
| Language breadth versus depth | The capability registry lists 24 families; drivers exercise chosen forms. Python's detailed contract has much deeper semantic coverage | Extend the existing inventory with supported forms and complete task checks. Pick a language expansion from a blocked task, not parser coverage or example counts. R1/R4 |
| Agent instructions and command routes | The skill entry repeated the proof reference; the installation guide also repeated editing and delivery procedures | Keep the skill as a task router and the installation guide as installation guidance. Retain commands and refusal details in their owning references. Measure complete-task effects before adding another route. R3/R4 |
| Existing-package proof route | Initial fr completion was 3/6 with discovery failures. After the frozen correction, reserved validation completed all six fr proofs and all six ordinary proofs; matched fr times were longer | Keep canonical targets, checked drafts and delivery for users needing those operations. Different tasks do not isolate the correction’s effect; do not claim general savings or add another route |
| Initial rename checker | All twelve submissions changed related test names outside the exact-text boundary | Preserve original rejections. They do not establish broken API behavior. Make permitted variation explicit in future task freezes; do not relax the original oracle |
| Search and delivery friction | The two rounds retained redundant source reads, mere check listings, truncated handles, missing delivery and malformed patches | Credit useful work, not invocation counts. Use ordinary tools when the source is already available; use fr when it adds an operation. Investigate delivery gaps within existing routes without attributing all failures to fr |
| Saved answers and SDK process overhead | In the recorded three-project sessions, direct CLI calls were fastest; saved answers added time and storage | Keep recovery correctness. Stop treating persistence as a default performance improvement. Require a workload with enough reuse to repay validation, startup and storage costs before optimizing further. R3/R4 |
| Python semantic implementation | Collection effects span `flow_lists`, `flow_sequences`, `flow_mappings`, `flow_mapping_iteration`, calls, exceptions and summaries | Investigate shared effect/error/alias representations when a new task exposes duplicated rules. First retain independent behavior cases; replace one coherent semantic boundary at a time. R4 |
| Proof backend | Gruszka's standalone kernel is smaller, but the complete Lean/export/kernel pipeline did not reduce memory | Keep independent kernel checking for its trust value. Stop treating it as a complete Lean frontend replacement. Require allocation or mapping evidence before another compiler experiment. R1 |
| Source-proof claims | Rust scalar connections have quantified obligations but trust parsing, extraction and semantic rules | Show achieved model connections explicitly. Separate extraction correctness from theorem acceptance; do not erase the remaining source-proof obligation. R1/R4 |
| Qualification orchestration | A matched hosted run reduced runner time with checkpoints; elapsed time included an operator pause | Keep both modes. Use checkpoints to save runner capacity or blocking execution to avoid more handoffs. Preserve independent audits and recovery controls. |
| Scoped file plans | Dogfooding a literal documentation edit refused after edits outside its target file because the saved plan binds the whole project revision | Investigate narrower inputs for literal file operations while preserving changed-target and recovery refusals. R4 |
| Recovery after a source fix | [The R1 collection stopped at the prose gate](https://github.com/e6qu/fun-refactor/actions/runs/46273776829); its checkpoint refuses changed branches | Retain compatible successful collections through existing audited publishers. Consider authenticated reuse across reviewed plans before adding automatic retries. R2 |
| Native admission inputs | Admission binds every Python tool, including tests whose report selectors evidence publication rewrites | Publish evidence before final admission. Investigate a proven runtime dependency set before narrowing bindings; preserve stale-source, checker and client refusal tests. R2 |
| Native qualification setup | Hosted controls exposed a missing sandbox resource, a namespace prerequisite and a debug-build CPU refusal | Use release builds for resource admission. Move prerequisite canaries before expensive builds and grading; retain each failed run. R2 |
| Historical evidence maintenance | Historical attempts and current-candidate replays answer different questions | Keep immutable original records and integrity checks. Refresh only affected current reports. Retire redundant collectors only after mapping every acceptance assertion to a replacement. R2 |
| Packaging and public interfaces | Native, WASM/browser and Python consumers already have package and delivery qualification | Reuse that system. Focus on gaps in installed workflows and truthful interface differences; avoid another release or compatibility layer. R5 |

Evidence: [capability registry](../src/capabilities.rs), [drivers](../tests/capability_claims.rs),
[Python contract](python-contract.md), [session costs](project-session-cost.md),
[Gruszka measurements](../tests/agent-eval/product-validation/memory/2026-11-27-gruszka-1g/README.md),
[proof trust boundary](agent-formalization.md#rust-scalar-connections),
[evidence refresh](evidence-refresh.md) and [installed qualification](product-qualification.md).

Use the [dogfooding loop](development.md#dogfood-fr-on-its-own-development) to collect concrete problems while doing normal work.
Record the task and binary, compare against independent checks, and batch related improvements into complete capabilities.

## Where a redesign could earn its cost

### One task route through the existing engine

The source exposes goal guides, task plans, authoring, semantic intents and workflows.
That breadth can serve different users, but it may also make agents spend time choosing and constructing requests.
The initial study observed repeated discovery and command-selection errors, but does not isolate their timing cost.

The [initial decision](../tests/agent-eval/product-validation/initial/README.md#decision-and-next-capability)
selected proof discovery and target continuity. The correction passed deterministic qualification and
[reserved validation](../tests/agent-eval/product-validation/validation/README.md), with no general benefit demonstrated.
Prefer improving the existing discovery-to-edit-to-check path over introducing another wrapper or command family.
Keep direct commands available for known tasks. A default should earn its place through correctness,
complete task time and instruction cost, including unsuccessful attempts.

Before merging or removing routes, identify actual consumers, distinct semantics and refusal behavior.
Require parity in previews, stale-state handling, diagnostics, recovery and delivered patches.
Do not use fewer command names as the success metric.

### Semantic consolidation instead of another special case

The Python implementation already separates several semantic concerns into modules.
A large file or many modules alone does not justify a rewrite.
Review the paths in [dataflow](../src/project/dataflow.rs), [summaries](../src/project/flow_summaries.rs)
and [collection iteration](../src/project/flow_mapping_iteration.rs) when a concrete inconsistency appears.

A replacement should express evaluation order, object identity, partial mutation and exceptional exits once
where their contracts are shared. Preserve language-specific distinctions and conservative cutoffs.
Compare old and new behavior against independent Python execution, including renamed/moved examples and unsupported forms.
Keep cache invalidation and SDK results in the same capability change.
Do not introduce a universal language engine before a second concrete profile demonstrates the shared contract.

### Proof work that targets the limiting stage

The hosted 1 GiB experiment resolved a ceiling failure by changing the ceiling.
It did not establish memory reduction or native-agent admission.
The approved 1.5 GiB proof profile retains a 128 MiB admission reserve.
All 24 hosted and all 24 local release rehearsals passed after disk headroom was restored.
The higher ceiling does not establish a memory reduction.
The [memory record](../tests/agent-eval/product-validation/memory/README.md) owns the measurements.

Neither live round had a memory stop. The selected correction addressed proof discovery and delivery.
If a future workflow fails on memory, attribute the peak across frontend imports, export, kernel and orchestration.
Choose a replacement only if it addresses the dominant stage without weakening the fixed proof or package checks.
Keep trust improvement and performance improvement as separate acceptance criteria.
A complete Rust frontend migration remains unsupported by the existing evidence.

## Work to stop adding without new evidence

- More syntax increments without a miss on a real repository or a named blocked workflow.
- Cache layers, daemons or persistent stores justified only by smaller inner-operation timings.
- Proof diagrams or a proof-search engine without an observed obstacle they address.
- Compiler and allocator comparisons without a new measured hypothesis.
- Study retries whose purpose is to obtain a favorable outcome under changed conditions.
- Separate publication machinery for each feature, copied command tutorials and duplicated backlog pages.

These are prioritization decisions. Preserve existing supported behavior, deterministic regressions and original evidence.
After two failed diagnostic cycles on one obstacle, review the premise and record a stop, redesign or scope proposal.
A negative result is a completed experiment, not permission to keep retrying it.

## Documentation ownership

| Reader need | Owner | Other pages should contain |
| --- | --- | --- |
| Install and choose a first task | [README](../README.md), [guide index](README.md) | A short introduction and links |
| Select development work | [PLAN](../PLAN.md) | A link to the active milestone, not another backlog |
| Resume repository work | [Continuity](continuity.md) | Current starting state and operational blockers |
| Use an exact operation | [CLI](../CLI.md), [API contracts](../API_CONTRACTS.md), task guides | Examples appropriate to the reader and links to the contract |
| Give an agent instructions | [Portable skill](../skills/fr/SKILL.md) | Installation or validation instructions; references stay inside the portable bundle |
| Understand support and trust | Coverage guides and [result meanings](understanding-results.md) | The relevant limitation and its source |
| Interpret an experiment | [Evaluation index](evaluations.md), original report and protocol | A bounded conclusion and a link, not copied timelines |

Remove a duplicate page only after updating its inbound links and checking whether it serves a distinct audience or portable installation.
Keep tutorials self-contained enough to run. Consolidation must not turn every needed step into another lookup.
Keep original study artifacts unchanged; update current descriptions and generated-page renderers together.

## Release decision

R3 is complete. It supports retaining the explicit checked proof route, while matched successful tasks
were slower with fr and no profile met the benefit rule. Stop adding redundant calls or new command layers
without a concrete blocked task. Any proposal to retire a surface still needs a consumer migration path.
R4 still owns the remaining advertised capabilities unless an explicit scope decision changes them.
Publish measured benefits and limits. Neither a larger test suite nor successful packaging substitutes for this decision.
