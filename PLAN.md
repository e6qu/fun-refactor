# Complete fr through useful, checked workflows

Fr helps a person or coding agent find code, change it precisely and deliver a checked result.
This plan owns priorities and completion gates. Other records own the details:

- Supported forms and limits: the [coverage guides](docs/README.md#find-supporting-details).
- Starting state for a contributor: the [handoff](docs/continuity.md).
- Decisions to keep, simplify or stop: the [critical review](docs/completion-review.md).
- Real repositories and local agent sessions: the [real-test protocol](docs/real-tests.md).
- Defects: the [bug list](BUGS.md). Study results: the [evaluation index](docs/evaluations.md).

Read current support with `fr capabilities` and `fr --json audit`. Keep their changing totals out of this plan.

## Completion contract

| User job | Required result |
| --- | --- |
| Understand code | Source-linked declarations, callers, values and effects, with search limits visible |
| Refactor or translate | A coordinated change that preserves declared behavior; independent checks and patch replay pass |
| Repair or extend | A patch whose tests reject the original mistake and accept the requested behavior |
| Prove a property | An accepted fixed claim with disclosed assumptions, a source connection and checked delivery |
| Resume and ship | Correct invalidation and recovery; installable artifacts reproduce the supported workflows |

- Complete the declared support contract. Do not claim support for arbitrary programs.
- Syntax acceptance, behavior tests, model proofs and source proofs establish different claims. Keep them apart in reports.
- An advertised feature stays an obligation. Removing one needs a scope decision, consumer impact and a migration plan.

## Current position

```mermaid
flowchart LR
    R1[R1 support contract] --> R2[R2 repeatable qualification]
    R2 --> R3[R3 agent study]
    R3 --> R5[R5 release acceptance]
    R5 --> R4[R4 missing workflows]
    R4 --> T[Real tests steer R4]
    classDef done fill:#dff5e1,stroke:#2e7d32,color:#1b3d1f
    classDef open fill:#fff4d6,stroke:#b26a00,color:#4a2c00
    class R1,R2,R3,R5 done
    class R4,T open
```

- **Works:** graphs, analysis, refactoring, translation, proofs, recovery and packaging have landed for their checked forms.
- **Checked:** every capability names an independent check. Each check runs real programs or real tools against the report.
- **Not shown:** agents did not finish more tasks with fr. The study accepted 9/24 and 19/24 with ordinary tools, against 6/24 and 15/24 with fr.
- **Open by nature:** names built at run time, dynamic dispatch and remote sources. A scope statement must keep naming them.
- **Thin:** the checks use small written programs. They prove the mechanism, not behavior on shipped repositories.

## Next work

Real tests now choose R4 work. A form that a scope statement leaves open is no longer reason enough.

```mermaid
flowchart TD
    A[Pinned real repository] --> B[Run its own tests and record what happened]
    A --> C[Ask fr the same question]
    B --> D{Do they agree?}
    C --> D
    D -- yes --> E[Record the agreement rate]
    D -- no --> F[Classify the miss]
    F --> G[Fix fr, or state the limit in the scope]
    G --> C
    E --> H[Local opencode session on the same repository]
    H --> I[Does fr help finish the task?]
```

1. **Real-repository checks.** Compare fr with what three pinned Python projects do under their own tests.
   The [first round](docs/real-tests-baseline.md) found 331 of 699 recorded calls in the graph. Two rounds of fixes raised that to 509.
2. **Fix what fails there.** Each fix is one capability PR with its case, evidence and documentation.
   Constructors, special methods on `self`, overrides and properties have fixes. Unused code and fields that hold one object come next.
3. **Add a project per language.** Pin one TypeScript, Go, Java and Rust project under the same rules.
4. **Local opencode sessions.** Run the [authorized sessions](docs/real-tests.md#local-opencode-sessions) once the checks agree.
5. **Freeze the scope.** Publish the agreement rates and the stated limits, then close R4 by its rule below.

Deliver each complete capability in one PR. Include implementation, checks, evidence and documentation.

## Completion roadmap

| Milestone | State | Complete outcome |
| --- | --- | --- |
| R1. Support contract and proof admission | Complete within the declared profile | Traceable obligations and an admitted proof workflow under an explicit resource profile |
| R2. Repeatable qualification | Qualified on one matched hosted workload | One workflow produces audited, fresh reports before the full gate |
| R3. Unfamiliar-task evaluation | Complete; no general benefit demonstrated | Initial results, one evidence-led correction and independent validation |
| R4. Complete missing workflows | Open; real tests choose the work | Each promised support cell has a checked workflow or an approved scope change |
| R5. Integrated release acceptance | Verified on v0.113.1 for the checked workflows | Installed artifacts, public claims and evidence agree on the contract |

### R1. Support contract and proof admission

- The [capability registry](src/capabilities.rs) links admitted forms, independent checks and remaining owners.
- The CLI, SDK, browser and audit separate implementation, qualification, agent validation and release status.
- Three proof claims stay distinct: a model theorem, a checked model connection and a source proof.
- Proofs run under the approved 1.5 GiB ceiling. The [memory record](tests/agent-eval/product-validation/memory/README.md) keeps the earlier 768 MiB failures.

**Done:** no unowned promise, proof claims match their evidence, and native admission passes under the reviewed profile.

### R2. Repeatable qualification

- The [evidence refresh](docs/evidence-refresh.md) selects affected families, saves resumable state and authenticates publication.
- Checkpoint execution releases the runner between child jobs. Blocking execution avoids another queue.
- Full builds and large regeneration stay on GitHub.

**Done:** one entry point qualifies a feature change and resumes safely after a failed collector.

### R3. Unfamiliar-task evaluation

- The [protocol](tests/agent-eval/product-validation/README.md) owns the 96-slot schedule, limits and benefit rule.
- No profile met the benefit rule. The [decision](tests/agent-eval/product-validation/validation/README.md#decision-and-next-work) keeps the corrected proof route.
- That study stays closed. The [local sessions](docs/real-tests.md#local-opencode-sessions) follow their own protocol and rewrite none of its results.

**Done:** both rounds have complete accounting, independent grading and a supported product decision.

### R4. Complete missing workflows

- **Choose** work from a miss on a real repository or a named blocked user task.
- **Bundle** the forms one capability needs. Do not march through syntax one operator at a time.
- **Check** each capability with positive, negative, ambiguous and unsupported cases under independent execution.
- **State** what stays open in the scope and the coverage guide.

Earlier R4 work delivered the [existing Rust proof](https://github.com/e6qu/fun-refactor/pull/670),
[spec-first Rust proof](https://github.com/e6qu/fun-refactor/pull/671),
[cross-file Python analysis](https://github.com/e6qu/fun-refactor/pull/673),
[TypeScript refactoring](https://github.com/e6qu/fun-refactor/pull/675),
[checked Go translation](https://github.com/e6qu/fun-refactor/pull/676) and
[browser-to-native handoff](https://github.com/e6qu/fun-refactor/pull/678).
Later PRs gave each analysis capability an independent check and fixed what those checks found.

**Done:** R4 closes when these three hold.

- Every capability has a published agreement rate on the pinned repositories.
- Each miss has a fix or a limit stated in its scope.
- Two consecutive real-test rounds find no new class of miss.

### R5. Integrated release acceptance

- [v0.113.1](https://github.com/e6qu/fun-refactor/releases/tag/fun-refactor-v0.113.1) first passed this gate.
- The [release checks](docs/product-qualification.md#first-verified-release) bind the installed replay to the published assets.
- Regular releases continue. Packaging success alone does not declare the product complete.

**Done:** every promised workflow has its evidence, and published claims disclose limits and measured agent outcomes.

## Target agents

| Application | Exact model | Required setting |
| --- | --- | --- |
| Codex | `gpt-6-luna` | Fast mode; record the effective service tier |
| OpenCode2 | `zai-coding-plan/glm-5.3-flash` | High reasoning |
| OpenCode2 | `kimi-code-plan-global/k3` | Non-Pro Kimi K3; high reasoning |

- Freeze client versions and effective settings before calls. Reject model substitutions.
- The [local sessions](docs/real-tests.md#local-opencode-sessions) use the two OpenCode2 rows.
- The [comparison policy](docs/product-review.md) owns accounting and interpretation.

## Generalization requirements

- Fix independent requirements before extending support. Production rules never depend on benchmark names, paths or expected answers.
- An incomplete analysis cannot establish absence. A model proof cannot establish its own source connection.
- Keep familiar development examples apart from reserved validation tasks.
- Preserve failures and original acceptance rules. A scope change never rewrites historical success.
- Run checks that establish the requested behavior. Refactoring preserves behavior; a repair changes it on purpose.

## Working rules and record ownership

- [Development](docs/development.md#working-on-a-shared-desktop) owns workstation limits. A guard refusal stops local work.
- [Dogfood fr](docs/development.md#dogfood-fr-on-its-own-development) on suitable tasks and record friction in the capability PR.
- One PR per capability. Fold related fixes into the open PR.

| Record | Owns |
| --- | --- |
| This plan | Priorities, dependencies and completion gates |
| [Real-test protocol](docs/real-tests.md) | Pinned repositories, questions, pass rules and local agent sessions |
| [Critical review](docs/completion-review.md) | Decisions to keep, simplify or replace |
| [Coverage guides](docs/README.md#find-supporting-details) | Supported forms, checks and limits |
| [Handoff](docs/continuity.md) | Starting state and operational blockers |
| [Bug list](BUGS.md) | Actionable defects |
| [Evaluation index](docs/evaluations.md) | Original studies and their interpretation |
| [Earlier qualification report](docs/roadmap-status.md) | Original A–D acceptance, apart from active priorities |

The [previous plan](https://github.com/e6qu/fun-refactor/blob/f4d12b61ed140542c9f012dd97aebdcd92ef46fd/PLAN.md)
keeps the merged PR chronology and the original M1–M3 conditions.
