# Unfamiliar tasks and complete costs

This is the product comparison, originally roadmap PR 5 and now [R3](../../../PLAN.md#r3-unfamiliar-task-evaluation). The user authorized at most 96 new live attempts: 48 initial
attempts and 48 validation attempts on a separately reserved set. No attempt has run yet.

Each round compares three selected agents on four tasks with ordinary tools and
ordinary tools plus fr, twice each. The tasks cover refactoring, code/call-graph
investigation, deliberate behavior changes and a proof of unchanged executable Lean code.
The project tasks use the upstream revisions in [reservation.json](reservation.json).
The proof tasks are newly authored examples; they are not unread upstream projects.

## Keep the validation set separate

The reservation was committed before opening any of these projects in this milestone.
This records the order of our work, not a claim about a model's training data.
Do not open validation project source until the product implementation and the decision
from the initial round are frozen. Task authoring after that freeze cannot change fr.
Retain source archives, licenses and exact content hashes when preparing each task.

Freeze each round's requests, source, independent checkers, wrong-answer controls,
native client checks, implementation, client versions, model settings, order and limits
before its first model call. Preparation does not launch a model. A changed input
requires a new checked freeze before calls, never a silent replacement of prior results.

## Compare complete attempts

Use the roadmap's Luna Fast, GLM Flash and non-Pro Kimi K3 profiles. Both tool setups
receive the same task, settings, limits and checking commands. Rotate setup order by
profile, task and repetition. Run serially in fresh application state.

Keep the complete attempt at 150 seconds, including preparation, checking, accounting
and delivery, with a ten-second finishing reserve. Use 768 MiB attempt memory for non-proof tasks and the approved 1.5 GiB for proof tasks.
Preserve 75 sampled CPU seconds, 512 MiB workspace growth and 1 MiB transcript
limits. The workstation's outer limits remain stricter where applicable, including
its 180-second ceiling, 1 GiB aggregate RSS outside the explicit proof exception, 2 GiB target ceiling and 64 GiB free disk.
Builds, full gates, task preparation and independent grading run on GitHub.
Credentials, prompts and raw client transcripts remain local.

Retain all 96 scheduled slots, including unstarted work, failures, timeouts and
resource refusals. Never retry a failed slot. Report independently accepted outputs
separately from attempts completed within limits. Missing usage or charges stay unknown.
Report setup costs, matched successful times and total spending per success separately.
A successful ordinary edit without a contributing fr step does not establish fr use.
Both setups must include tracked edits and new files in `change.patch` without writing
Git metadata. Scripted admission uses ordinary Git diffs and checks the complete patch
in a fresh checkout; Codex's protection of `.git` remains in place.

## Improve only what the evidence identifies

The current [session comparison](../../../docs/project-session-cost.md) is the
development baseline. All 135 answers agree; Python and saved-answer sessions still
take longer than the direct CLI in those familiar examples.
Profile before changing code, retain the original measurements, and reject a faster
implementation that changes complete answers, invalidation, corruption detection or delivery.

The initial live round identifies workflow obstacles. Freeze one proposed correction
and its prediction before changing the product. Use at most two small deterministic
diagnostic cycles for the same obstacle. Then freeze the implementation before
opening the reserved validation sources and run the validation round once.

A benefit claim needs preserved correctness and a corresponding measured improvement
on the reserved tasks. Separate results by agent and task family; two repetitions
do not establish a general success rate. Publish negative or inconclusive results
and an explicit keep, revise or discard decision. A larger wall-time limit, dropped
failure or missing cost cannot count as an improvement.

The exact task checkers and decision thresholds must be committed and checked before
calls. Neither this preparation nor a scripted rehearsal closes the live comparison.
The original M3 gate, the stopped CodeGraph study and list reversal remain unchanged.

## Preparation and grading

The `Unfamiliar product tasks` workflow prepares the four initial tasks on GitHub.
Each task retains its unchanged seed, source hashes and license, then checks a
reference solution and deliberately flawed answers. It replays the reference patch
in a fresh checkout and verifies exact reversal and replay. The shared private grader
also checks the delivered control patches without network access or runner credentials.
Reference solutions and private observations are separate from the live seed archive.

The report keeps artifact correctness, complete-attempt acceptance and measured fr
contributions separate. It applies the frozen timing rule only to matched families
with both repetitions accepted in both setups and contributing fr actions. Unknown
charges remain unknown even when all other checks pass.

Validation stays locked until the initial summary and independent grading receipts
are committed and the product implementation is frozen. The release binds both
records and the checker source used to produce the independent verdicts.

The initial round uses `selected_local` and `selected_guarded`, with the existing
`algorithm_admission` scripted provider. Admission requires all 24 combinations of
agent, task and setup to finish checking, patch delivery and accounting without a
model call. Each admission keeps a 128 MiB memory reserve within its task-specific ceiling.
The live freeze binds these receipts, the task seeds, native binaries and hosted checks.
No hosted control or passing protocol test authorizes a model call by itself.

`product_results export` accepts reviewed notes and the frozen execution plan. It
publishes summaries and exact delivered patches, including every unstarted or failed
slot. The `Independently grade product comparisons` workflow restores the qualified
private checker image and grades all 48 original patches. A valid patch delivered late
remains a failed complete attempt. Neither exporter nor grader starts a model session.

Local admission and attempts use the required workstation guard and cannot proceed
below its 64 GiB disk floor. Cleanup restored that capacity on November 19. With
[hosted controls](https://github.com/e6qu/fun-refactor/actions/runs/44540267464), six Codex
non-proof checks passed before the proof check reached 807 MiB aggregate RSS and
stopped at the unchanged 768 MiB ceiling. The remaining 17 checks were not started.
Private process records retain the failure; further memory investigation belongs on
hosted runners. All 24 current local checks still need to pass before calls. Full builds and
independent grading stay on GitHub.

The [hosted memory diagnostic](memory/README.md) retains the original stop, both
platform measurements and a replay audit. ARM macOS checking alone takes 589–605 MiB;
the final Linux run also retains a memory refusal. The native admission block remains.

## Proof resource profile

The user approved up to 1.5 GiB for proof workloads on November 29, 2026.
The committed `proof-1536-mib-v1` revision applies equally to both tool setups and every selected agent.
Only the two scheduled proof tasks use that ceiling. Unknown tasks refuse; other tasks retain 768 MiB.
Admission keeps 128 MiB unused, so a proof rehearsal must stay at or below 1,408 MiB sampled aggregate RSS.
The complete process tree includes controller, client and Lean workers. This is a sampled bound, not a claim about unsampled peaks.

Rehearsals retain 60 seconds, 25 sampled CPU seconds, 64 MiB disk growth and 128 KiB transcript output.
Live attempts retain 150 seconds, 75 sampled CPU seconds, 512 MiB disk growth and 1 MiB transcript output.
The finishing reserve, 96-slot schedule, serial execution, grading and no-retry rules remain unchanged.
No live slot has run under either profile. A higher ceiling is not a memory optimization.

The [original protocol](memory/native-768-protocol.json) and [original failure](memory/native-stop.json) remain immutable.
Old receipts cannot pass under the new profile. New receipts also bind Codex’s companion process binary. Freeze new inputs and obtain all 24 current local receipts before live calls.
Local proof controllers explicitly select `FR_LOCAL_PROOF_PROFILE=proof-1536-mib-v1` for the required guard.
They clear that flag for non-proof tasks. The default workstation ceiling remains 1 GiB.
The guard retains its 180-second deadline, serial lock, CPU throttle, disk floor and target limit.
A guard or process-monitor refusal stops local work; use hosted qualification without claiming local admission.

The existing `Unfamiliar product tasks` workflow accepts `native_admission=true` on explicit dispatch.
It first qualifies the task archives and independent checker, then runs the 24 native scripted workflows serially.
It also builds the macOS candidate. Set `build_local_candidate=false` only when reusing a hosted artifact
whose recorded native source inputs still match; the local build verifier enforces that identity.
Each uses a fresh client state, fixed reference patch, public checks, patch replay and session accounting.
It retains sampled resource attribution and stops at the first failure, preserving every unstarted combination.
Hosted receipts identify their source and binaries and explicitly report `local_admission=false`.
They cannot substitute for the exact local guard, client binaries and environment required by the live freeze.
Hosted adapter failures retain the [missing client home](memory/hosted-setup-stop.json) and
[HTTP transport mismatch](memory/hosted-transport-stop.json), each with 23 unstarted cases.
The [Linux fallback stop](memory/hosted-http-fallback-stop.json) preserves the later handshake failure and its source-based protocol review.
The scripted HTTP server now returns HTTP/1.1 status 426 for bounded WebSocket negotiation, as the pinned client requires for HTTP fallback.
The separate [shell probes](memory/shell-completion-probes.json) preserve OpenCode's ten-second cutoff and the tested correction.
Product scripts use the existing 45-second native-client budget for shell completion; historical controls retain their ten-second argument.
The observer, client, CPU, disk and output limits remain unchanged. These synthetic probes establish no task or proof admission.
The corrected HTTP adapter passed bounded native exchanges, including a yielded command.
Those probes do not replace complete task admission.
The later [command stop](memory/hosted-command-stop.json) reached HTTP tool-result validation but lacked the completion marker.
Its matching macOS case passed; 23 local cases remained unstarted. That does not identify the Linux failure.
Use `native_environment_only=true` to diagnose the pinned Linux sandbox with fixed commands and no provider requests.
This single job skips builds, task preparation and grading. It records failures without granting admission.
The first diagnostic found the missing Bubblewrap resource. Hosted product setup now installs it from the same
checksum-pinned Codex release and checks sandbox startup before any task rehearsal.
The second diagnostic reached Ubuntu's AppArmor namespace refusal. Setup uses temporary profiles for the exact
Codex and Bubblewrap paths on disposable GitHub runners, leaving global sysctls unchanged.
It removes those profiles after the run and requires sandbox canaries to accept workspace writes while refusing
outside writes and connections to a listening host socket. This hosted setup does not change the workstation guard.
The [sandbox canaries passed](memory/hosted-sandbox-qualified.json), including profile removal.
The subsequent [debug-build run](memory/hosted-debug-cpu-stop.json) passed five workflows before stopping at the CPU limit.
Hosted admission now builds an optimized release executable; that correction must pass the same limits before admission is claimed.
The proof task checks executable Lean directly; it does not use a source translator or Gruszka exporter.
