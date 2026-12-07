# What does using Python and saving answers cost?

Suppose you ask where `glob_with` is declared and what code a change might affect. You ask again without editing, then change its name in one source file and ask about the old name. The last question checks whether the saved answer expires. It does not deliver a complete rename.

We repeat that session on glob (Rust file matching), Boltons (Python utilities) and JMESPath (Python JSON queries). Each of five approaches gets three sessions per project and must return the same complete answers. All 135 answers agree, including missing names and answers limited by the declared search bounds.

## What we compare

- **CLI:** a small Python script runs the compiled `fr` command and reads its JSON output. It imports no fr Python library.
- **Python, restarted:** start the installed fr Python library for every question, then exit.
- **Python, kept running:** keep that library in one Python process for all three questions.
- **Saved, restarted:** restart Python for each question, save the answer and its dependencies, and validate them before reuse.
- **Saved, kept running:** do the same saved-answer work in one Python process.

The Python library is also called the SDK. A dependency is an input an answer relies on, such as a source file or import search. Validation checks whether those inputs still match. A kept-running Python process still starts the compiled `fr` command for each native request. This experiment adds no daemon or new user interface.

All approaches start with separate empty fr caches and keep those caches across their three questions. A cache stores analysis so later requests can avoid repeating work. Only the saved approaches also retain answers and task plans. Order rotates by project and repetition; operating-system file caches remain uncontrolled.

## Complete session time

Seconds below include the coordinator, source copy, Python starts, questions, edit, validation, evidence recording, explicit shutdown and cleanup. Each value is the median: the middle of three measurements. Percentages compare that median with the CLI median in the same row.

| Project | CLI seconds | Python restarted | Python kept running | Saved restarted | Saved kept running |
|---|---:|---:|---:|---:|---:|
| glob | 0.614 | 0.916 (+49.1%) | 0.735 (+19.7%) | 1.096 (+78.5%) | 0.863 (+40.5%) |
| boltons | 2.120 | 2.397 (+13.1%) | 2.211 (+4.3%) | 2.505 (+18.1%) | 2.278 (+7.4%) |
| jmespath | 0.749 | 1.067 (+42.4%) | 0.882 (+17.7%) | 1.327 (+77.0%) | 1.088 (+45.2%) |

The CLI baseline includes a Python coordinator. These percentages measure the added library, process and saved-answer work in this procedure; they do not compare Python with Rust as programming languages. All approaches use the same optimized native executable.

## Processor work, memory and stored data

CPU seconds sum user and system processor work for the session and its waited-for children, from GNU time, rounded to 0.01 seconds. Elapsed seconds also include waiting. The separate process monitor uses a coarse CPU clock that can report zero for short processes; those samples remain in raw diagnostics and do not supply this table. Memory is the largest sampled sum of resident memory, meaning memory present in RAM, for that group of processes. Sampling can miss short peaks; shared pages can count twice. One MiB is 1,048,576 bytes and one KiB is 1,024 bytes.

| Project / approach | Median CPU seconds | Maximum sampled memory MiB | Median final fr cache KiB | Median final saved data KiB |
|---|---:|---:|---:|---:|
| glob / cli-fresh | 0.60 | 57.3 | 153.7 | 0.0 |
| glob / sdk-fresh | 0.89 | 75.2 | 153.7 | 0.0 |
| glob / sdk-running | 0.72 | 80.2 | 153.7 | 0.0 |
| glob / saved-fresh | 1.04 | 79.3 | 153.7 | 508.1 |
| glob / saved-running | 0.83 | 81.4 | 153.7 | 508.1 |
| boltons / cli-fresh | 2.11 | 79.7 | 908.9 | 0.0 |
| boltons / sdk-fresh | 2.38 | 107.2 | 908.9 | 0.0 |
| boltons / sdk-running | 2.19 | 106.8 | 908.9 | 0.0 |
| boltons / saved-fresh | 2.46 | 114.0 | 908.9 | 196.1 |
| boltons / saved-running | 2.24 | 112.4 | 908.9 | 196.1 |
| jmespath / cli-fresh | 0.74 | 58.3 | 297.9 | 0.0 |
| jmespath / sdk-fresh | 1.05 | 82.3 | 297.9 | 0.0 |
| jmespath / sdk-running | 0.87 | 82.0 | 297.9 | 0.0 |
| jmespath / saved-fresh | 1.27 | 84.5 | 297.9 | 852.1 |
| jmespath / saved-running | 1.06 | 89.2 | 297.9 | 852.1 |

Full answers remain local; clients reply with content fingerprints, which identify the answer bytes. Equal evidence objects share one recorded file. Evidence hashing, database snapshots and recording are instrumentation included in elapsed time. Evidence archives are separate from the production caches and saved data above. Directory and filesystem block overhead are unmeasured.

## Setup and limits

The installed SDK has precompiled modules checked against its exact source. These one-time setup costs are outside session totals:

| Setup | Seconds |
|---|---:|
| boltons download seconds | 0.113 |
| bytecode compile seconds | 0.119 |
| glob download seconds | 0.065 |
| jmespath download seconds | 0.087 |
| wheel build seconds | 0.665 |
| wheel install seconds | 0.315 |

Native compilation, dependency provisioning and runner startup are workflow setup; inspect their durations in the linked run. Source archives, their licenses, exact versions, invocation arguments, individual timings and limits are retained in the raw record. Each session remains bounded by 20 elapsed seconds, 10 sampled CPU seconds, 512 MiB sampled memory and 16 MiB workspace growth. These trusted-runner process limits are sampled controls, not a security sandbox.

All three projects were already familiar. The original first JMESPath evaluation remains unchanged and separately audited. Three repetitions cannot establish general savings. There is no live agent, model-token, billing or CodeGraph comparison here. Earlier measurements use different procedures and runners; compare approaches within this run.

[Raw record](../tests/agent-eval/results/2026-10-22-project-sessions-47890694940/result.json) | [Workflow run](https://github.com/e6qu/fun-refactor/actions/runs/47890694940) | [Previous saved-answer comparison](distinct-answer-hashing.md)
