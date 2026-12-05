# Qualify affected evidence before full CI

Freeze implementation and tests before collecting reports. Reports can bind native sources,
shared tests, Python client code and collector workflows. Later edits can invalidate a successful collection.
The [completion plan](../PLAN.md#r2-repeatable-qualification) owns the outcome;
this guide owns the operating procedure.

## Preview and execute

Use **Qualify current evidence** on the working branch. Its default `operation=plan` reads the current
selectors and reports which families need collection. It does not dispatch collectors or publish commits.
The `qualification-state` artifact contains the complete plan, reasons and dependency order.

```sh
gh workflow run qualify-evidence.yml --ref YOUR_BRANCH -f operation=plan
gh workflow run qualify-evidence.yml --ref YOUR_BRANCH -f operation=advance
```

Before this workflow reaches the default branch, use **Refresh refinement evidence** with
`group=qualification-plan` or `group=qualification-execute` and a unique `prefix`.
Both entry points call the same implementation.

Execution freezes the plan and source commit, collects at most four families concurrently,
then publishes sequentially through the existing independent auditors.
The scalar family remains atomic. Related reports share existing collector builds;
the coordinator does not introduce a second collector or cache system.
Current reports stay selected without recollection. Unknown selectors and corrupt records stop planning.

Each publication returns an authenticated receipt binding its request, run, source and resulting commit.
Unexpected branch changes stop execution. Keep the branch idle until qualification finishes.
The final documentation refresh follows publication, then preflight checks the resulting commit.
The coordinator runs on GitHub; local execution of publication is disabled.

Use `advance` when runner capacity is tight. Each pass reconciles existing child runs,
dispatches ready work, saves a checkpoint and releases its runner. A successful GitHub run with
a **waiting** summary is a handoff, not a passed gate. Once a child finishes, continue from the
latest completed coordinator run on the same branch:

```sh
gh workflow run qualify-evidence.yml --ref YOUR_BRANCH -f operation=advance -f resume_run=RUN_ID
```

Continue one pass at a time until the summary says **qualified**. A pass that resumes a
checkpoint does not repeat the initial control job. Use `operation=execute` to wait on one
runner instead, or to continue a checkpoint without further handoffs. Both modes use the same
source bindings, collectors, publication audits and final freshness check.

Keep `run_ci=false` when opening the PR will start its full gate.
For deliberate revalidation without opening a PR, `run_ci=true` requests full CI once after freshness passes.
The checkpoint records its run identity. A successful qualification does not establish full CI success.

## Resume and diagnose

Download `qualification-state` and read `qualification-summary` after a stopped run.
A cancelled collector stays recorded as a failed attempt. Resume the latest completed
coordinator run on the same branch, using the same operation as before:

```sh
gh workflow run qualify-evidence.yml --ref YOUR_BRANCH \
  -f operation=execute -f resume_run=RUN_ID
```

For the refinement wrapper, pass the saved run ID as `collection_run`.
Use a new dispatch with that checkpoint; GitHub's **Re-run jobs** cannot resume the coordinator.
Successful stages retain their authenticated run IDs; pending work continues without recollection.
A failed stage gets one further attempt only through explicit resume.
The coordinator preserves dispatch intent before contacting GitHub, so a lost response cannot cause a blind duplicate.
Resume can adopt a publisher that finished after its coordinator stopped.

Two failed attempts require a hypothesis review. Missing or expired artifacts, rerun child jobs,
changed sources, ambiguous dispatch identities and unauthenticated publications refuse reuse.
If a publisher failed after changing the branch, inspect its diff and audits before starting a new plan.
If a collector needs a source fix, the old checkpoint cannot resume on the changed branch.
Account for every dispatched child, then retain compatible successful collections through the existing manual publishers and their independent source audits.
Start a new plan after those serialized publications. Preserve the stopped checkpoint and failed run; never mark them successful or edit their recorded source.
Do not edit a checkpoint to mark work successful. Do not cancel or rerun children to erase their first outcomes.
Stopping a coordinator does not cancel children already submitted; account for those runs before retrying.

Checkpoints expire after 30 days. Final reports remain in the repository under their existing retention rules.
The summary records observed child job duration, dispatch-to-first-job delay, compressed
artifact bytes, failed attempts and coordinator execution time. For a cost comparison, add
the occupied job time from every coordinator run ID, including setup and controls. Compare
that total, child work, end-to-end wall time and artifact bytes on the same qualification.
The dispatch-to-first-job interval includes scheduling overhead and is not pure queue time.
Job duration is not CPU work or billed cost. `advance` releases the runner during child waits,
but a late continuation can increase wall time.

## Matched hosted comparison

Both modes started from `df3c6ca6ac65c1602f79b58c6448a79018b680e2`. An SDK version
change made one saved-answer storage report stale. Both modes ran the same collector,
the independent storage audit and the documentation review. Both passed final freshness
on the published branch.

| Measurement | Blocking `execute` | Checkpoint `advance` |
| --- | ---: | ---: |
| Coordinator runner time, including controls and setup | 117m 0s | 3m 0s |
| Child runner time | 22m 53s | 23m 3s |
| Total runner time | 139m 53s | 26m 3s |
| Total job queue time, summed across jobs | 100m 33s | 88m 32s |
| End-to-end elapsed time | 120m 50s | 209m 47s |
| Compressed artifacts, bytes | 7,018,164 | 7,015,921 |

Checkpoint mode reduced total runner time by 81.4% in this run and left child work
nearly unchanged. The elapsed time includes a 98m 13s operator pause between
storage publication and the next dispatch. Job queue intervals can overlap. The run
does not establish a wall-time or billed-cost advantage.

The [blocking run](https://github.com/e6qu/fun-refactor/actions/runs/47528547775) and the checkpoint passes
([dispatch](https://github.com/e6qu/fun-refactor/actions/runs/47528762760), [retain](https://github.com/e6qu/fun-refactor/actions/runs/47530605371),
[review](https://github.com/e6qu/fun-refactor/actions/runs/47547909641), [freshness](https://github.com/e6qu/fun-refactor/actions/runs/47548738267))
retain the source commit, child IDs and audit results. Totals use GitHub job creation,
start and completion timestamps and the compressed artifact sizes for each run.
The checkpoint run reused its successful collector and adopted both publication receipts.
[Hosted controls](https://github.com/e6qu/fun-refactor/actions/runs/47525503743) inject a cancelled collector,
retain its successful sibling and reject changed source. The matched runs did not
cancel a live collector.

## Scope and maintenance

The [planner](../tools/qualification_plan.py) maps the preflight's active selectors to existing workflow families.
[Regression controls](../tools/test-qualification.py) cover selection, failure, resume and publication boundaries.
Adding a current report family requires its preflight selector, orchestration mapping and independent behavior gate.
The workflow also [dogfoods fr](development.md#dogfood-fr-on-its-own-development) on its Python orchestration code.
Its artifact retains the released binary identity, bounded answers and independent source checks.

CI still requires evidence preflight before native tests, static checks and current project/session/package replays.
Freshness proves recorded inputs match; behavior, corruption, archive and replay checks must still pass.
Historical studies keep their original sources and outcomes. Unbound reports remain labelled `not-source-bound`.
Native admission and live-agent studies remain separate protocols with their own budgets.
Publish evidence before final native admission: its current bindings include Python test files whose
report selectors publication changes. Qualify product controls on the published tree, then collect local receipts.
Reuse a hosted executable only when its recorded native inputs still match that tree.

For diagnosis, **Evidence preflight** provides the complete changed-input list even on failure.
Manual **Refresh refinement evidence** groups remain available for reviewed recovery.
For saved-answer storage, use **Find and reduce saved answer costs**, first `phase=measure`,
then `phase=publish` with its successful `collection_run`. Serialize all publishers.
Run preflight again before the full gate.

On an admitted workstation, run `python3 -B tools/evidence-preflight.py` through the local guard.
If the guard refuses, use GitHub. Do not raise limits or bypass it.
