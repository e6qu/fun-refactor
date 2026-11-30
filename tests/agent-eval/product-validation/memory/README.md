# Proof memory and admission

The current [proof profile](../README.md#proof-resource-profile) allows 1.5 GiB with a 128 MiB admission reserve.
The [comparison protocol](../README.md#preparation-and-grading) owns current admission status.
Earlier measurements and decisions retain their original ceilings. The revised profile does not turn failures into passes or establish memory reduction.

## Native workflow qualification

The [release run](https://github.com/e6qu/fun-refactor/actions/runs/46297611019) passed all 24 hosted rehearsals.
The exact [resource summary](hosted-release-admission.json) and [artifact provenance](hosted-release-admission-provenance.json) bind its candidate and tools.
Its six proof cases sampled 1,137.4–1,195.3 MiB aggregate RSS, below the 1,408 MiB admission threshold.
Non-proof peaks stayed below 506.1 MiB. Every case retained the original CPU, time, disk and output limits.
These scripted results establish hosted integration. Local admission and the live comparison remain separate gates.

All 24 [local release rehearsals](local-release-admission.json) also passed on the recorded candidate.
The six proof peaks were 753.3–940.3 MiB; non-proof peaks stayed below 443.1 MiB.
The complete receipt validator checked source, tools, Python packages, guard, qualified archives and the resource reserve.
Local admission resumed after authorized cleanup of 8.1 GiB of regenerable Go cache restored the 64 GiB disk floor.
No resource limit changed. Shared implementation bindings appear once in the record; restoring them in each receipt
reproduces the validator's canonical digest. Raw native streams remain private.
The later [initial comparison](../initial/README.md) completed 48 slots without a memory stop;
its largest sampled aggregate RSS was 937.5 MiB. This observation does not establish a memory reduction
or replace the larger hosted admission measurements. The approved proof ceiling remains 1.5 GiB.

| Retained record | Outcome and scope |
| --- | --- |
| [Client home](hosted-setup-stop.json) | Setup failure before task execution |
| [HTTP transport](hosted-transport-stop.json) | Protocol mismatch before task execution |
| [HTTP fallback](hosted-http-fallback-stop.json) | Linux negotiation failure and source-based diagnosis |
| [Shell completion](shell-completion-probes.json) | Synthetic command timeout and correction within the existing client budget |
| [Command and sandbox diagnostics](hosted-command-stop.json) | Missing completion marker; isolated checks then found missing Bubblewrap and a namespace refusal |
| [Sandbox qualification](hosted-sandbox-qualified.json) | Workspace writes allowed, outside writes and network access refused, temporary profiles removed |
| [Debug-build CPU stop](hosted-debug-cpu-stop.json) | Five workflows passed, one exceeded the original CPU limit, eighteen remained unstarted |
| [Release qualification](hosted-release-admission.json) | All 24 hosted workflows passed; no local admission or live model calls |
| [Local release admission](local-release-admission.json) | All 24 local workflows and complete receipt validation passed; no live model calls |

## Original 768 MiB experiment

The [original native stop](native-stop.json) retains six passing Codex non-proof
controls and the proof control that exceeded the 768 MiB ceiling. Lean accounted
for about 545 MiB of the 807 MiB sampled peak. The sequence stopped with 17 controls
unstarted and no live calls. The 128 MiB admission reserve remains required.

The hosted diagnostic asks which part of that check needs the memory. It uses the
original qualified seed and reference patch from run
[44542024683](https://github.com/e6qu/fun-refactor/actions/runs/44542024683):

- Build the unchanged proof package with the original public checking command.
- Check the same proof source directly with Lean, to isolate Lake overhead.
- Check a separate trivial example importing `Std`, to isolate import cost.
- Check the same trivial example importing `Init`, as a smaller import control.

Run these serially on Linux and ARM macOS with the same pinned Lean 4.28.0 release
and the existing 60-second, 768 MiB, 25 CPU-second, 64 MiB growth and 128 KiB output
limits. Use fresh package outputs for each case. This does not reset the OS file
cache. Repeat once only if all four cases complete; never retry a stopped case.
Keep per-process samples and every failure.

These are checker-only measurements. They omit the native client and cannot grant
admission, close the live comparison or establish a product speedup. A smaller
import control cannot replace the task's protected imports. A direct proof check
cannot replace the required complete package check. Linux results cannot admit a
macOS workload.

If the unchanged checker cannot leave enough room for the client and admission
reserve, keep local execution blocked. Do not raise limits, narrow the claim,
change the task imports or hide checking outside the complete-attempt measurement.

## First hosted result

The [Linux job](https://github.com/e6qu/fun-refactor/actions/runs/44560547064/job/135688313793)
completed both repetitions. The original [artifact](2026-11-19/linux.zip),
[summary](2026-11-19/linux.json) and [download provenance](2026-11-19/linux-provenance.json)
are retained. Both platform jobs and the final retry have now completed.

| Checker-only case | Sampled peak RSS across two repetitions |
| --- | ---: |
| Original package build | 758–764 MiB |
| Same proof checked directly | 659 MiB |
| Trivial example importing Std | 562–659 MiB |
| Trivial example importing Init | 407–415 MiB |

Every Linux case completed within the diagnostic limits. Even direct checking of
the unchanged proof exceeded the 640 MiB available after the admission reserve,
without a client. Package checking used almost the entire 768 MiB ceiling.
The import controls indicate a substantial import cost, but these short runs use
100 ms sampling and can miss brief peaks. They do not isolate exact heap costs.

**Decision:** keep native proof admission blocked. This diagnostic has not shown
a correction that preserves the complete task, checking requirements and limits.
Do not start the live comparison or substitute the smaller import control.
The [final hosted run](https://github.com/e6qu/fun-refactor/actions/runs/44564485493)
retains both platforms, including a Linux package-check memory refusal:

| Final checker-only case | ARM macOS sampled peak | Linux sampled peak |
| --- | ---: | ---: |
| Original package build | 589–605 MiB | 755 MiB completed; 770 MiB stopped |
| Same proof checked directly | 538–548 MiB | 659–667 MiB |
| Trivial example importing Std | 509 MiB | 534–659 MiB |
| Trivial example importing Init | 308–335 MiB | 397–412 MiB |

The [original macOS artifact](2026-11-19/macos-first.zip),
[final macOS artifact](2026-11-19/macos-final.zip) and
[final Linux artifact](2026-11-19/linux-final.zip) keep all samples and command outputs.
Each has a neighbouring JSON summary and provenance record with its original GitHub checksum.
The macOS Lean executable hash matches the original workstation admission record.
The checker leaves only about 35–51 MiB below the 640 MiB admission budget after its
reserve, before adding the client and controllers. The original full native check
already exceeded the ceiling. Keep the block; these measurements do not admit a retry.
No live calls or reserved validation sources were used.

Replay the retained samples without running Lean:

```sh
PYTHONPATH=tools python3 -B -m agent_eval.product_memory audit tests/agent-eval/product-validation/memory/2026-11-19/linux.zip
```

On the workstation, run this command through the required local guard. The audit
checks every case, resource verdict, process sample and output hash. It refuses
changed limits, missing cases, retried stops and any claim of native admission.

## Allocator result

The [allocator comparison](allocator-comparison.md) freezes one possible reduction:
immediate purging of unused allocator pages. It checks the same complete package
with baseline and candidate environments, retains every resource refusal, and
requires unfinished and incorrect proofs to fail. The [completed comparison](2026-11-21/README.md)
did not demonstrate a usable reduction: ARM macOS measured 599–606 MiB baseline
and 605–617 MiB with immediate purging; Linux's candidate stopped at 775 MiB.
Do not adopt the setting or retry native admission. The original records above,
resource limits and then-current 0/96 live-attempt count remain part of that original record.

## Upstream toolchain result

The [4.28.0 versus 4.36.0 comparison](2026-11-27/README.md) also found no usable
reduction. ARM macOS used 590–607 MiB with the baseline and 646–662 MiB with the
candidate; Linux stopped the candidate at 803 MiB. Keep existing pins and native
admission unchanged. The report reviews the hypothesis after two unsuccessful
reduction experiments and retains every failure and unstarted case.
