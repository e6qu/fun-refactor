# Continue work toward completion

This page gives a contributor the starting state. It keeps no backlog of its own.

- [PLAN.md](../PLAN.md#next-work) owns priorities and completion gates.
- The [real-test protocol](real-tests.md) owns the pinned repositories and the local agent sessions.
- The [critical review](completion-review.md) records what to keep, simplify or stop.
- The [coverage guides](README.md#find-supporting-details) own supported behavior. [BUGS.md](../BUGS.md) owns defects.

## Starting state

- **Capabilities.** Each one names an independent check. Read them with [`fr capabilities`](../CLI.md#fr-capabilities).
- **Checks.** The analysis checks run small programs and real tools, and compare the outcome with the report.
- **Evidence.** The [evidence refresh](evidence-refresh.md) collects affected reports and publishes them in order.
- **Agent study.** The [reserved validation](../tests/agent-eval/product-validation/validation/README.md) accepted 19/24 ordinary and 15/24 fr attempts. No profile met the benefit rule.
- **Proofs.** The approved profile allows 1.5 GiB. The [Gruszka package check](gruszka-checks.md) passed under 1 GiB.
- **Real tests.** The [first round](real-tests-baseline.md) found 331 of 699 recorded calls in the graph of three Python projects. Two rounds of fixes raised that to 509.
- **Next.** Fix the [unused and unreachable misses](real-tests-baseline.md#classes-of-miss-in-unused-and-unreachable-code), then the [remaining call classes](real-tests-baseline.md#after-the-first-fixes) that have a fix.

## Deliver one change

```mermaid
flowchart LR
    A[Change and checks] --> B[Fast workflow and wasm check pass]
    B --> C[Evidence refresh]
    C --> D[Full CI on refreshed evidence]
    D --> E[Mark the PR ready]
    D -- real failure --> A
    D -- macOS runner cancelled --> D
```

1. Put implementation, checks, examples and documentation in one capability PR.
2. Wait for the fast workflow and the wasm check before you refresh evidence.
3. Run the [evidence refresh](evidence-refresh.md) last. A source change after it makes the reports stale again.
4. Run full CI on the refreshed evidence. Rerun a macOS job that found no runner.
5. Use the [hosted documentation review](development.md#review-documentation-changes-on-github) after you change guides or skills.

## Rules that stay in force

- Use the mandatory guard and the [workstation rules](development.md#working-on-a-shared-desktop). Full builds and fr runs happen on GitHub.
- [Dogfood fr](development.md#dogfood-fr-on-its-own-development) and use the [portable skill](../skills/fr/SKILL.md) where fr supports the task.
- [Historical studies](evaluations.md#historical-agent-milestones) keep their outcomes and limits. The original M3 timing gate stays unmet.
- The 96-slot study stays closed. Local opencode sessions follow the [real-test protocol](real-tests.md#local-opencode-sessions).
- Credentials, prompts, provider exports and raw transcripts stay local. Unknown charges stay unknown.
