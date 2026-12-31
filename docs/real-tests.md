# Test fr on real repositories and real agent sessions

The [plan](../PLAN.md#next-work) now chooses work from real tests.
For example, a project's own test suite shows that `sign` calls `derive_key`. The call graph must show that call too.
A miss there names the next fix better than an open form in a scope statement does.

This page owns the protocol. It has two parts:

- [Real-repository checks](#real-repository-checks) compare fr with what a shipped project does when its tests run.
- [Local opencode sessions](#local-opencode-sessions) ask whether fr helps an agent finish a task on those projects.

```mermaid
flowchart LR
    P[Pinned project] --> T[Its own tests run under a recorder]
    P --> F[fr answers the same question]
    T --> C[Compare]
    F --> C
    C --> M[Misses, by class]
    M --> X[Fix, or state the limit]
    C --> S[Agent session on the same project]
```

## Why the earlier checks are not enough

- The [independent checks](../CLI.md#fr-capabilities) run small programs written for each form.
- They prove that a mechanism works. They do not show how often it works on code somebody shipped.
- Shipped code mixes forms: decorators around methods, re-exports, properties, descriptors and callbacks.
- The agent study measured finished tasks, and fr did not raise that number. Later fixes have no new measurement.

## Real-repository checks

### Projects

The first round uses the three projects that [the repository inputs](../tests/agent-eval/opencode/repositories/README.md) already pin.
Each archive holds a complete upstream snapshot with its license. `provenance.json` records the revision and digest.

| Project | Revision | Source | Tests |
| --- | --- | --- | --- |
| `tkem/cachetools` | `3c082c654c28` | `src/cachetools` | `tests` |
| `pallets/itsdangerous` | `672971d66a2e` | `src/itsdangerous` | `tests` |
| `jd/tenacity` | `3e58094d3bc4` | `tenacity` | `tests` |

Later rounds add one project each for TypeScript, Go, Java and Rust. Choose each by these rules:

- A permissive license and a test suite that runs offline in under two minutes.
- Between 1,000 and 20,000 source lines, with few native or generated files.
- No project that fr's own fixtures or documentation already quote.
- Pin the revision and digest before anybody reads the results.

### Questions and oracles

An oracle is the independent source of the right answer. Here the project's own test run supplies it.
`tools/real-repository-trace.py` runs the tests under a recorder. It writes each function that ran and each call between project functions.

| Capability | Question | Oracle | A miss is |
| --- | --- | --- | --- |
| `fr graph`, `fr callees` | Which functions call which? | Calls the recorder saw | A recorded call that the graph lacks |
| `fr unused` | Which declarations does nothing use or reach? | Functions that ran | A function that ran and that fr lists as unused or unreachable |
| `fr refs`, `fr impact` | Who depends on this name? | Callers the recorder saw | A recorded caller missing from the impact |
| `fr type` | What type does this binding hold? | The type at run time | A stated type that differs |
| `fr rename` | Does a rename keep behavior? | The project's tests after the rename | A test that passed before and fails after |
| `fr duplicates` | Can one copy stand in for another? | The project's tests after the swap | A swap reported as safe that breaks a test |

The recorder shows only what the tests exercised. So each comparison runs one way:

- A recorded fact that fr lacks is a miss.
- A fact that fr reports and the tests never exercised is unknown. Count it; do not call it wrong.

### Pass rule and classes of miss

- Report an agreement rate for each capability and project: recorded facts that fr also has, over all recorded facts.
- Classify every miss. Use the smallest class that explains it, such as `decorator`, `property`, `re-export` or `callback argument`.
- A class with a fix becomes one capability PR. That PR adds a small case to the capability's own check.
- A class without a sound fix becomes a stated limit in the scope and the coverage guide.
- No rate has a target yet. The [first round](real-tests-baseline.md) set the baseline, and the hosted run fails below it.

### Where it runs and what it saves

```mermaid
sequenceDiagram
    participant W as Hosted workflow
    participant R as Recorder
    participant F as fr
    W->>R: unpack the pinned archive and run its tests
    R-->>W: functions that ran and calls between them
    W->>F: ask each question on the same checkout
    F-->>W: JSON answers
    W->>W: compare, classify and write the report
```

- The comparison runs on GitHub, because full builds and fr runs stay there.
- The recorder alone is plain Python and runs on a workstation.
- Each round saves the recorder output, the fr answers, the comparison and the classified misses.
- Results join the [evaluation index](evaluations.md) with their revision, tool version and limits.

### Prepared and remaining work

| Step | State |
| --- | --- |
| Pinned Python projects with provenance | Ready; the archives already exist |
| Recorder for functions and calls | Ready: `tools/real-repository-trace.py` |
| Comparison of the recorder with `fr graph` and `fr unused` | Ready: `tools/real-repository-compare.py` |
| Hosted workflow and first baseline report | Ready: the [baseline](real-tests-baseline.md) |
| Fixes for the baseline's classes of miss | Next PR, one for each class with a fix |
| Types, renames and duplicates on the same projects | After the call-graph fixes |
| One project each for TypeScript, Go, Java and Rust | After the Python misses have owners |

## Local opencode sessions

The maintainer authorized agent tests with local opencode on December 31, 2026.
The authorization covers sessions on this workstation through the installed client.
It does not reopen the [closed 96-slot study](../tests/agent-eval/product-validation/README.md), and it changes none of that study's results.

### Purpose

- Learn where an agent stalls or goes wrong while it uses fr on a real project.
- Feed each stall back into fr's own output, since agents read that output and not the reference pages.
- Measure finished tasks only after the real-repository checks agree. A wrong answer cannot help an agent.

### Setup

| Item | Rule |
| --- | --- |
| Client | The installed OpenCode2, with its version frozen before the first call |
| Models | `zai-coding-plan/glm-5.3-flash` and `kimi-code-plan-global/k3`, as the [plan](../PLAN.md#target-agents) names them |
| Projects | The pinned projects above, restored from their archives for every session |
| Arms | Ordinary tools alone, and ordinary tools with fr |
| Limits | 300 seconds for each session under the [workstation guard](development.md#working-on-a-shared-desktop) |
| Tool | `tools/opencode-rehearsal.py` freezes, runs and reports, as in the [earlier rehearsal](opencode-rehearsal.md) |

### Tasks

Each task names a behavior and never an edit location. The project's own tests grade it, plus one test the agent never sees.

| Kind | Example on a pinned project | Grade |
| --- | --- | --- |
| Find | List every caller of one function | The recorder's callers |
| Rename | Rename a public function and keep the suite green | The project's tests and a search for the old name |
| Repair | Fix a seeded mistake in one function | A hidden test that rejects the mistake |
| Explain | Say which input reaches one output | A fixed factual rubric with source lines |

### Rules

- Freeze tasks, graders, limits and the fr build before the first call.
- Keep every attempt, including failures and timeouts. Never retry for a better outcome.
- Judge a session by whether the agent keeps progressing and finishes, not by the clock alone.
- Keep credentials, prompts, provider exports and raw transcripts on the workstation. Publish only reviewed records.
- Record unknown charges as unknown.
- Start with a pilot of four sessions: two models, two arms, one task. Review it before any larger round.

### What a result may claim

- A pilot shows whether the setup works and where agents stall. It supports no claim about savings.
- A larger round may compare finished tasks between the arms on these projects alone.
- Familiar projects do not establish behavior on unfamiliar ones. Say so in every report.

## Related records

- [Baseline](real-tests-baseline.md): the first round's rates, classes of miss and owners.
- [Plan](../PLAN.md#next-work): the order of work and the rule that closes R4.
- [Critical review](completion-review.md): why real tests replaced open forms as the source of work.
- [Evaluation index](evaluations.md): where each round's results go.
- [Study protocol](agent-study.md) and [OpenCode tools](opencode-native-tools.md): how earlier attempts ran.
- [Product review](product-review.md): accounting and interpretation rules.
