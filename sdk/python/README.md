# Use fr from a Python agent program

This package lets your agent find code, inspect reports and prepare reviewed changes through Python.
Use it to carry the reports needed by a refactoring, code-change or Lean proof workflow.
Python is optional. Its loading, serialization and process work belong in the cost comparison against direct fr commands.
For example, find `render`, keep its full report in the Python process, and show the agent only
the caller or source lines needed for its next decision.

The SDK is a Python library that invokes the installed `fr` command; it is not another Python analyzer.
Create a `FrClient` with the project folder. Its methods return structured reports.
A handle is the full returned reference to selected code. A pointer such as `/diff` selects a field from a report.
A review shows the proposed change; execution applies that same reviewed operation.
Install the package in the Python environment running these examples. Fragment snippets reuse `client` and earlier returned values.

The examples below explain the Python calls and their limits. Read [result meanings](../../docs/understanding-results.md)
when deciding whether a finding establishes a location, a possible input connection or a checked repair.

Install the wheel from the same GitHub release as the native binary. Check the exact package,
binary and report-format agreement before starting a long agent session:

```python
from fr_ir.runtime import FrClient

client = FrClient(".", executable="fr")
print(client.compatibility().version)
```

`FrClient` keeps reports and reviewed changes as Python objects.
Use `client.call("graph")` for the complete call-graph report, including source digests,
unresolved calls and coverage gaps. Use `client.project("calls", handle)` for a selected declaration.
The [interface inventory](../../docs/interface-coverage.md) links graph, recovery and browser-patch checks.
It invokes the local `fr` binary without a shell. Your program chooses which parts to send to the agent.
For example, keep the full map in memory and return only one caller while deciding what to read next.

For this example, your project must contain one function named `render`.
For a small trial, create `app.py` with `def render(value): return value + 1`, then run the Python code from that folder.
An object store keeps report data outside the conversation. Each piece has a fingerprint calculated from its contents.
Requesting that fingerprint retrieves the same piece and checks that its contents still match.
Use an empty store outside the project so writing the cache does not change the source being inspected.

```python
from fr_ir.context import DirectoryObjectStore
from fr_ir.runtime import FrClient

client = FrClient(".")
found = client.project("find", "render", "--signature")
target = found.definition_target()
handle = target.handle
session = client.context(
    handle, view="evidence",
    store=DirectoryObjectStore("/tmp/fr-objects"),
)
code_map = session.materialize_section("code_map")
packet = session.packet({"code_map": "/model/code_map"}, max_bytes=4096)
```

`found` keeps the full lookup report. `definition_target()` requires one matching definition;
an absent or ambiguous `render` refuses. Choose the intended declaration before opening a session.
The code map stays in Python until your program sends or prints `packet`.

Keep a directory object store outside the analyzed project so cache creation does not invalidate
its revision. See [the runtime contract](../../docs/agent-runtime-sdk.md) and
[context workspace](../../docs/agent-context-workspace.md) for bounded calls, selected packets,
storage adapters and the reviewed session API.

The directory store uses one SQLite database named `objects.sqlite3`.
SQLite ships with Python and needs no separate server. Saving an answer commits its pieces
together, with disk synchronization enabled. Start with an empty directory; existing stores
must contain the current database format. Custom stores implement `read()` and
`put_many(records)`. A read session yields a function that fetches a piece by its fingerprint.
`records` maps content fingerprints to pieces in publication order.

For a remote content-addressed endpoint that accepts `GET` and idempotent `PUT` at
`<base>/<sha256>`, use the zero-dependency adapter. The application supplies authorization headers;
the SDK bounds responses, refuses redirects, verifies every content address during restoration and
reads each stored record back through `store_merkle_value`.

```python
from fr_ir.http_store import HttpObjectStore

store = HttpObjectStore(
    "https://objects.example/v1/fr",
    headers={"Authorization": "Bearer session-token"},
)
session = client.context(handle, view="evidence", store=store)
```

Start with a structured goal when the agent has not chosen a command or protocol:

```python
from fr_ir.guide import AgentGoal, GoalOperation, GoalSelector

guide = client.guide(AgentGoal("understand", selector=GoalSelector(name="render")))
evidence = client.follow_guide(guide.actions()[0])
definition = guide.target.location
if definition is not None:
    print(definition.name.range.start.line, definition.name.range.start.col)
    session = client.context(guide.target.handle)
    print(session.source_text(definition.definition))
```

The remaining snippets continue with `client`, `handle` and the `render` project above.
They illustrate separate operations; they are not one program to execute in sequence.

`AgentGoal` mirrors `fr-agent-goal-1`, including operation, constraints, checks, proof expectations,
context limits and delivery. `AgentGuide` verifies the goal identity and Merkle report; following an
action first revalidates its basis and then checks the exact response contract and byte ceiling.
Exact declaration targets expose typed `DefinitionLocation`, `TextLocation`, `TextRange`,
`TextPosition` and `ByteSpan` values from `fr_ir.runtime`. Byte spans and 1-based Unicode
line/column ranges remain bound to the report revision; `location.text(source)` verifies both
coordinate forms and slices matching UTF-8 source without treating byte offsets as Python character indexes.
`ContextSession.source_text(location)` follows only exact source actions returned by that bound
session, validates every fragment against its source commitment and stops once the requested typed
location is covered. `SourceFragment.location`, `span` and `source_span` remain file-relative, so
`fragment.text_at(location)` accepts a covered AST location directly. Its `offset` remains relative
to the committed declaration for exact protocol paging. The fragment and session verify line ranges
and source byte ranges against revealed text and the target definition. Syntax-tree source locations stay file-relative for capability authoring.
`ByteSpan` also serves as the optional range of `CapabilityOperation`, so an AST name or definition
span can flow into a reviewed capability without rebuilding a raw mapping.
Direct `project find`, `select`, `map`, `explore` and `show` reports expose typed definitions as
well. `definition_targets()` checks the report revision, response shape, handle and coordinates before
returning the same `AgentTarget` used by guide, disclosure and intent workflows.
`definition_target()` additionally requires exactly one definition and refuses absent or ambiguous
lookups.
`complete_guide` follows read and preview actions without writing. Every writable route instead
uses one `GuideReview`: author the route's typed `TaggedIntentAction`, pass it with the retained
guide to `client.review_guide`, inspect the native review, then pass that unchanged review to
`client.execute_guide`.
For a complete semantic scalar goal, `guide.semantic_scalar_action()` returns the exact typed task
operation already committed by the guide, avoiding a second agent-authored manifest.
See [the language-aware route contract](../../docs/agent-workflow-guide.md) for authored fields,
specialized workflows and the measured freshness cost.

Declare a high-level evidence projection after selecting its exact target:

```python
from fr_ir.intent import AgentIntent

compiled = client.compile(AgentIntent(handle, "trace"))
call_traces = compiled.at("/selected/call_traces")
```

`understand`, `trace`, `change`, `migrate` and `prove` select report sections for those tasks.
Use `IntentNeed` to name a section or a pointer inside a section allowed for that purpose. Native compilation
uses one project snapshot and no progressive subprocess calls. Pass a `MemoryObjectStore` or
`DirectoryObjectStore` to verify and retain each selected subtree. `client.prepare` keeps the
progressive action traversal available for protocol testing and parity checks.

Use tagged actions for intent-bound planning and delivery:

```python
from fr_ir.intent_actions import TaggedIntentAction, TaskChangeOperation

compiled = client.compile(AgentIntent(
    handle, "change", packet_limit=65536,
    action=TaggedIntentAction(TaskChangeOperation(change)),
))
# Inspect compiled.at("/action/review") before executing.
result = client.execute_intent(compiled)
```

`TaskChangeOperation` permits the existing bounded requests and multiple targets. Other operation
mirrors are `AuthorBatchOperation`, `RecipeOperation`, `CapabilityOperation`,
`FrameworkMigrationOperation`, `ApplicationMigrationOperation`, `ProjectQueryOperation`,
`SurfaceEditOperation`,
`PropertyTaskOperation`, `FormalPlanOperation`, `ProofTaskOperation` and
`ProofSubmissionOperation`, all in `fr_ir.intent_actions`. Their fields match the public tagged IR.
Formal plans write scaffolds only when a package, checks and delivery are supplied. Proof properties
and tactics remain agent-authored; checked model theorems retain explicit implementation obligations.

`client.review_guide(guide, TaggedIntentAction(operation))` binds an authored operation to its
retained goal and returns the common immutable review. Native compilation checks that goal and
basis in the same snapshot as evidence.
Every `fraa2:` review commits selected evidence, secondary targets, exact changes, check
configuration, proof expectation and delivery. The SDK independently verifies those identities and
stores all selected Merkle roots when given an object store. `execute_guide` refreshes the guide and
executes only that unchanged `fraa2:` review. Execution preserves checks, requested undo/redo and
patch delivery. Read-only plans cannot execute. The lower-level `compile_guided_intent` remains
available for inspection-only integrations. The legacy `IntentAction` and `fraa1:`
wire format remain available for one direct task target without project requests.

The package root is deliberately empty. Import IR constructors from `fr_ir.ir`, the subprocess
client from `fr_ir.runtime`, progressive storage from `fr_ir.context`, and high-level requests from
`fr_ir.intent`, with workflow goals in `fr_ir.guide`. The package has no `__main__.py` and publishes
no mutable `__all__` registry.

For language-neutral HTTP authoring, `fr_ir.application` provides `RouteBundle`,
`HttpRoute`, `HttpInput`, `Literal`, `Path`, `Input`, `Object` and `Array`. Required query values and
JSON-body fields use explicit string, integer or Boolean scalar contracts. Its exclusive IR-file
write feeds
the reviewed `migrate application` planner. Application hierarchies also support
`FrClient.context(handle, view="application")` and checked Merkle subtree storage.
`StaticComponent`, `StaticElement` and `StaticText` mirror the bounded React/Next.js
intrinsic JSX subset.
See [the application IR contract](../../docs/application-ir.md) for exact boundaries.

Install the current test extra and run the suite with pytest:

```sh
python3 -m pip install -e './sdk/python[test]'
python3 -m pytest -q sdk/python/tests
```

`FormalPlan.from_json(...)` also mirrors `fr-formal-plan-1`, validates every nested field and
independently recomputes its Merkle content address. Agents can inspect and store a plan without
handling source text, then pass the unchanged JSON to `fr spec scaffold --from`.
`ProofTargets.from_data(client.call("proof", "list", "specs", "--limit", "8", "--bytes", "4096"))`
validates discovery counts, omissions and the returned target actions. Import `ProofTargets` from `fr_ir.ir`.
Select the actual Lean file or package. Copy the selected row's `target` unchanged when calling `proof show` or `proof start`.
The catalog includes completed marked proofs; an empty catalog does not establish Lean acceptance.
See the [native discovery contract](../../CLI.md#fr-proof) for supported regions and scope limits.

`ProofTask.from_json(...)` validates a bounded `fr-proof-task-1` context and its Merkle address.
Its goal includes the declared `name`, `qualified_name`, canonical `target` and separate `proof_region` marker.
The parser also accepts retained records from before qualified names were disclosed.
Its `claim.parameters` retain the theorem's parameter groups, and `claim.parts` list the assumptions
and conclusions for each part. For a bounded page count, the item-count upper bound and page-size
lower bound appear in separate entries. Alternatives and bound variables retain their scope.
The view describes syntax; it supplies no proof steps. The content address also binds this claim view.
`ProofAttempt.from_json(...)` verifies that an accepted attempt's receipt binds the goal, normalized
agent-written tactics and pinned checker. Neither class generates proof tactics.
Rejected attempts distinguish `draft_location` in the supplied tactics from `checked_location`
in Lean's generated file. Each location has `path`, one-based `line` and `column`, and
`source_excerpt`; unavailable locations or excerpts are `null`.
fr converts Lean's zero-based columns to these one-based locations.
For example, an unknown tactic on draft line 2 stays line 2 even when Lean checks it on generated line 31.
Each diagnostic also has `code`, Lean's error category, or `null` for an untagged message.
For example, `exact missingLemma` reports `lean.unknownIdentifier` and points to that name in the draft.
Diagnostics retain the goal in `context` and count omitted context lines in `context_omitted_lines`.

`PropertyTask.from_data(...)` validates `fr-property-task-1` and independently recomputes its Merkle
address. `PropertyTerm` and `PropertyProposition` mirror the Rust proposition IR. The task's
`property(...)` method checks names, disclosed types, model argument count and the 64-node/16-level ceilings,
then returns an `AgentProperty` with the exact `fr-formal-property-1` wire shape:

```python
from fr_ir.ir import PropertyProposition as Prop, PropertyTask, PropertyTerm as Term

task = PropertyTask.from_data(property_task_json)
x, y = Term.variable("x"), Term.variable("y")
property_ = task.property(
    "commutative",
    [{"name": "x", "lean_type": "Bool"},
     {"name": "y", "lean_type": "Bool"}],
    Prop.equals(Term.model(x, y), Term.model(y, x)),
)
property_.write("property.json")
```

The property tree contains a theorem proposition and no tactics. Rust revalidates it against the
current model task before planning, and the proof remains agent-authored.

```python
from fr_ir.ir import BinaryOp, Expr, SemanticBody, Stmt

change = SemanticBody([
    Stmt.Return(
        Expr.Binary(BinaryOp.MUL, Expr.Name("value"), Expr.Int(2))
    )
])
change.write("change.json")
```

Inspect only the needed contract variant, validate the emitted value, and preview it against a
revision-bound function handle:

```sh
fr author semantic-schema statement --kind return
fr author validate-semantic --from change.json --canonical
fr author replace-body-semantic HANDLE --from change.json
```

`Type`, `Stmt`, `Expr` and `TemplatePart` reject values from another node category. The SDK exposes
no constructor for either `unsupported` variant and detects cycles during serialization. Rust
performs the final strict field, schema, size and absence-of-source checks.

Build a smaller change when the agent already has a semantic body. The SDK computes the canonical
body identity and infers the replacement category from the typed node:

```python
from fr_ir.ir import Change, Expr, SemanticChange

delta = SemanticChange(change, [
    Change.Replace("/body/0/value/value/right", Expr.Int(3)),
])
delta.write("delta.json")
```

Apply it without scanning a project. Each operation addresses the result of the preceding operation:

```sh
fr author semantic-schema change
fr author apply-semantic-change --body change.json --change delta.json --canonical
```

For scalar edits, role locators avoid serialization-only `value` segments and complete replacement
nodes. The object hierarchy mirrors `fr-semantic-intent-1` directly:

```python
from fr_ir.ir import Intent, LocatorStep, NodeCategory, Role, SemanticIntent

intent = SemanticIntent(change, [
    Intent.SetInt([
        LocatorStep(Role.STATEMENT, index=0, category=NodeCategory.STATEMENT, kind="return"),
        LocatorStep(Role.RESULT, category=NodeCategory.EXPRESSION, kind="binary"),
        LocatorStep(Role.RIGHT, category=NodeCategory.EXPRESSION, kind="int"),
    ], "2", "3")
])
intent.write("intent.json")
```

`LocatorStep` accepts a role plus optional index, category, kind and label witnesses. Rust remains
the authority for resolution against a body and compiles accepted intents through the checked delta
engine. Python rejects malformed portable scalars, invalid roles, empty locators and no-op edits
before serialization.

When `project disclose` returns an opaque scalar edit capability, keep that identity instead of
reconstructing its locator. `DisclosedEditRequest` mirrors the two fields accepted by author batch,
project-task and task-change manifests:

```python
from fr_ir.ir import DisclosedEditRequest

request = DisclosedEditRequest("frde1:<64 lowercase hex digits>", "7")
operation = {"op": "edit-body-disclosed", "handle": handle,
             "disclosed": request.to_data()}
```

The SDK checks the wire shape. Rust rebinds the opaque identity to the current revision,
declaration, body, scalar value and typed role locator before it plans an edit.

Structural disclosure capabilities use the same IR constructors as complete bodies and deltas.
Pass a typed node for replacement or insertion; omit it for a deletion capability:

```python
from fr_ir.ir import DisclosedIrEditRequest, Expr

replacement = DisclosedIrEditRequest(
    "frdi1:<64 lowercase hex digits>", Expr.Int(7)
)
deletion = DisclosedIrEditRequest("frdi1:<64 lowercase hex digits>")
operation = {"op": "edit-body-disclosed-ir", "handle": handle,
             "disclosed_ir": replacement.to_data()}
```

The opaque identity determines the operation, position, and accepted node category. Rust checks
that the optional value shape agrees with that capability and with the current Merkle commitment.

Build one complete reviewed change session without separate fragment files. These classes mirror
the `fr-task-change-1` wire shape and validate request order, target inputs, required conditions after the edit, checks,
paths and byte ceilings before writing JSON:

```python
from fr_ir.ir import ProjectReference, ProjectRequest, TaskChange, TaskDelivery, TaskTarget

request = ProjectRequest("target", ["find", "render", "--signature"])
change = TaskChange(
    [request],
    [TaskTarget("body", ProjectReference("target", "/rows/0/0"),
                "replace-body", fragment="{ value.to_uppercase() }")],
    {"files-changed": 1, "edits": 1, "changed-operations": 1,
     "paths-changed": ["src/lib.rs"]},
    ["unit"],
    TaskDelivery(patch="artifacts/change.patch"),
)
change.write("task-change.json")
```

`TaskDelivery` defaults to original-state checks, compact successful evidence and reversal. Rust
revalidates the complete manifest, handles, source, fragments and check declarations under the
reviewed task-change basis.

Use `ChangeScope.inspect(client, [handle])` from `fr_ir.change_scope` for bounded indexed consumers
and test candidates. Declare exact file-to-check associations in `.fr/check-scopes.json`, then use
`client.review(scope.bind(change))` to require fresh scope inputs, supported targets and candidate checks.
Persist the scope and attach its dependency to a task plan; incomplete discovery cannot satisfy a step.
See [consumer scopes](../../docs/change-scopes.md) for boundaries and explicit refresh after a change.

Use `TaskChange(..., acceptance_checks=["behavior"])` for checks that must pass only after the change.
They run after apply and redo; failure stops patch delivery and retains the applied state for diagnosis.
`fr_ir.investigation_delivery.run_delivery` retains the receipt and attaches its final checks to an
explicit outcome step. See [checked outcomes](../../docs/checked-outcomes.md) for new-process
completion, invalidation, failure handling and the distinction between lifecycle and acceptance checks.

For example, save a small answer about `render` and restore it by its content fingerprint:

```python
from fr_ir.context import MemoryObjectStore, store_merkle_value
from fr_ir.ir import merkle_object_digest, restore_merkle_object

object_store = MemoryObjectStore()
project_evidence = {"function": "render", "callers": ["checkout"]}
saved = store_merkle_value(object_store, project_evidence)

with object_store.read() as fetch:
    restored = restore_merkle_object(saved.digest, fetch)
assert merkle_object_digest(restored) == saved.digest
```

The callback fetches only objects reachable from that root and each digest at most once, so a client
can retain or evict branches independently. Equal subtrees deduplicate automatically.
`verify_disclosure_commitment` checks an advertised object digest against an opt-in
`project disclose --proofs` path;
`verify_disclosure_proof` hashes a complete fetched value before checking the same path.

The bounded formal evaluator lives in `fr_ir.formal_kernel`. `KernelValue`, `KernelTerm` and
`KernelRequest` mirror the native tagged IR; `FrClient.kernel` returns a validated `KernelResult`.
`KernelEvidence` and `SourceBinding` expose separate IR, term, model and language-neutral signature identities.
`FormalBinding.source_type` aliases the retained legacy wire field.
See [formalization](../../docs/agent-formalization.md) for structural targets and agent-written correspondence proofs.

Typed `Occurrence` values expose exact use sites. `fr_ir.investigation` provides `TaskPlan`,
`TaskStep`, dependencies, evidence records and flow witnesses. Plans persist through the existing
Merkle object store and revalidate dependencies on resume. See the
[investigation contract](../../docs/agent-investigations.md) for supported semantics and boundaries.

`fr_ir.origins.SemanticOrigins` links semantic and authoring pointers to exact, multiple or absent
source origins. `TaskStep.from_guide` retains ready guide arguments and structured input.
`TaskStep.checked` and `fr_ir.investigation_checks.run_checks` bind reviewed check results to source,
configuration and executable identities. Failed checks remain available through verified storage.

Use `FlowCache.analyze(..., standard_library=(), summaries=True, steps=4096)` for symbolic function summaries with bounded recursion.
`analysis.summaries` exposes typed `FunctionSummary` records, parameter transfer and explicit return, sink and raise effects.
Check both `complete` and `converged` before interpreting missing flows. A converged model does not prove runtime termination.
Cache reuse covers the whole defining file and renews nested summary occurrences after unrelated edits.

Use `imports=True` with `summaries=True` for static workspace-local Python modules, regular packages and namespace packages:

```python
from fr_ir.flow import FlowCache
from fr_ir.investigation import TaskPlan, TaskStep

analysis = FlowCache(store).analyze(client, target, standard_library=(), rules=rules_path,
                                   summaries=True, imports=True, steps=4096,
                                   max_bytes=1_048_576)
plan = TaskPlan("Explain imported flow", ("explained",), (
    TaskStep("flow", "Which helpers carry the value?",
             (analysis.dependencies.dependency,), satisfies=("explained",)),
))
resumed = plan.resume(client)
```

`analysis.dependencies` validates file digests, import candidates, member resolutions and closure coverage.
Select standard-library assumptions explicitly: `standard_library=()` uses none;
`standard_library=('builtins', 'math')` selects the checked built-in and math operations.
See the [original-package examples](../../docs/original-package-questions.md) for the number
and date questions, supported operations and competing local imports.
`FlowDependencies.entry` exposes the selected `ImportResolution`; lookups include target paths, parent packages and call prefixes.
The SDK independently derives admission from all candidate statuses and checks closure coverage.
It requires the current `fr-flow-modules` record and all declared fields.
`FlowDependencies.namespaces` lists retained namespace directories separately from source files.
Each `ImportResolution` and `ImportLookup` also exposes its namespace paths. The SDK checks their
directory candidates, absent initializers, closure coverage and shared module budget.
Each current member lookup retains `binding_chain`, a tuple of `ImportBinding(path, name)` values.
The SDK checks chain bounds, source closure and each hop against the retained re-export lookup.
Module aliases expose `terminal_module`; package child fallback exposes a separate `submodule` resolution.
Both candidate sets enter the input digest. The validator checks child selection, terminal identity
and every module binding hop, including records with a recomputed digest.
The captured dependency rechecks source, package parents, missing imports, configuration, rules and analyzer identity on resume.
Use a workspace-local rules path for plan dependencies. External rule files remain valid for analysis alone.
Summary names include the module, such as `pkg/relay.py::forward`. `FlowFacts.inspect(..., imports=True)`
retains cross-file occurrences and semantic follow actions. Read the [import contract](../../docs/agent-investigations.md#static-local-imports)
for initialization assumptions, package boundaries and resource limits.

## Save and revisit Python trace results

Suppose you already checked whether user input reaches `send`. `FlowCache` can save a complete
answer and ask the native tool whether its inputs still match before reusing it. Changes to
relevant code require another analysis. This stores whole answers; it does not reuse individual
parts of the analysis. The reader accepts only the current manifest and chunk format.

See the [reuse rules](../../docs/agent-investigations.md#verified-result-reuse) for the details.

## Paged flow explanations

If a trace report is large, request the part needed to explain the next step. Keep the
unfinished sections visible; a small page does not establish that the whole search is complete.

`fr_ir.flow_facts.FlowFacts` provides typed fact headers and bounded explanations.

```python
from fr_ir.flow_facts import FlowFacts

page = FlowFacts.inspect(client, target, rules=rules_path, context="html", limit=2)
facts = page.collect(client, max_pages=16)
for fact in facts.facts:
    if fact.kind == "witness":
        detail = page.explain(client, fact).collect(client, max_pages=16)
        for point in detail.evidence:
            if point.mapping["items"]:
                origins = point.semantic(client)
```

Check collection coverage before interpreting absence. `collect` requires a page budget of 1–64;
it retains the continuation when the budget ends. Analysis, disclosure and origin lookup coverage
remain separate. The SDK validates fact and occurrence identities, input digests, page continuity,
authoring pointers and fully collected trace digests. Semantic follow actions check the same snapshot
and exact occurrence. Read actions cannot invoke mutation routes.

`persist(store)` and `FlowFacts.restore(store, digest)` use the existing verified Merkle object store.
Restored pages keep their revision and stale actions. See the [fact contract](../../docs/agent-investigations.md#bounded-flow-facts)
for model boundaries, query limits and independent acceptance.

## Compiler evidence

If a source expression looks valid but the build fails, inspect the compiler message and its
source location. Keep the declared command and build inputs with that result.

`fr_ir.compiler_evidence.CompilerEvidence` converts retained, toolchain-bound check output into typed
Rust diagnostics. It preserves failed compilation and syntax acceptance as separate observations.

```python
from fr_ir.compiler_evidence import CompilerEvidence

page = CompilerEvidence.inspect(client, retained_checks, check="compiler", format="rustc-json", limit=2)
diagnostics = page.collect(client, max_pages=16)
for diagnostic in diagnostics.items:
    for span in diagnostic.spans:
        if span.occurrence is not None:
            location = span.occurrence.location
```

Use `format="cargo-json"` for Cargo protocol output. `next` and `collect` preserve page and byte
budgets. They recreate temporary input files from retained checks and revalidate native identities.
Changed source, build configuration, executable or declared external inputs refuse stale evidence.
`persist(store)` retains both the page and check report in the verified Merkle store; `restore`
verifies stored objects. It grants no mutation authority.

`page.attach(plan, client, step)` revalidates inputs and attaches check outcomes plus a compiler
observation. Use `TaskStep.checked` and declare the checks present in the retained report. A failed
compiler check cannot satisfy a passing-check requirement. Partial disclosure cannot supply a complete
compiler observation. Attachments retain the original report digest and plan dependency identities.
`span.reveal(client)` explicitly requests a bounded source slice when an exact source action exists.

See the [compiler contract](../../docs/project-checks.md#retained-compiler-diagnostics) for trust,
protocol limits, input declarations and coverage distinctions.

## Durable investigation targets

When resuming a checkout repair, relocate the selected function in the current code before
relying on an earlier finding. A saved name or reference can become ambiguous after another edit.

`DeclarationSnapshot` separates declaration content identities, current handles and verified storage roots.
Capture can include nested parameters and locals. Select the intended handles explicitly.

```python
from fr_ir.correspondence import DeclarationSnapshot
from fr_ir.investigation import TaskPlan, TaskStep
from fr_ir.investigation_session import InvestigationSession, target_inputs

snapshot = DeclarationSnapshot.capture(client, "subject.py")
selected = snapshot.subset((target.handle,))
plan = TaskPlan("Diagnose the result", ("diagnosed",), (
    TaskStep("diagnose", "Which declaration supplies this value?", target_inputs(),
             satisfies=("diagnosed",)),
)).resume(client).plan
session = InvestigationSession.bind(plan, {"diagnose": selected})
root = session.persist(store)
reopened = InvestigationSession.restore(store, root).resume(client)
comparison = reopened.correspondence["diagnose"]
```

Inspect `comparison.matches`, candidate reasons and `complete` before selecting a current handle.
Pass an explicit mapping to `reopened.refresh(client, "diagnose", choices, inputs=target_inputs("moved.py"))`.
Refresh revalidates the selection and clears old evidence and actions. It preserves acceptance requirements.
New guide actions and mutation reviews remain necessary. Neither equal content nor a stored Merkle root authorizes a write.
See [correspondence and checked delivery](../../docs/agent-investigations.md#correspondence-and-checked-delivery) for bounds and trust assumptions.

### Retained model evidence

`ProofReport.review(client, "specs")` reviews a generated local Lean package.
`run_proofs(plan, client, step_id, reviewed, store)` executes it and attaches named `ProofRequirement` records.
Use `TaskStep.proved(...)` to declare the requirements and package dependencies.
Persist reports with `ProofReport.persist`; restore them through verified Merkle records with `ProofReport.restore`.
Resume a plan before relying on its proof state. Changed inputs invalidate dependent evidence.
See [retained model proofs](../../docs/agent-investigations.md#retained-model-proofs) for execution bounds and trust assumptions.

## Journaled transition failures

After an interrupted task step, inspect its recorded progress. Determine which changes reached
the files before retrying, restoring or delivering anything.

A native apply, undo, redo or recovery failure may include `error.history` in `FrRuntimeError.report`.
It identifies the transaction, action, phase, outcome and observed `journal_pending` state.
`recovery_error` retains a failed automatic rollback separately from the original error.
Read `fr history` after uncertain finalization and recover only a transaction the journal reports pending.
See the [host recovery contract](../../docs/host-recovery.md) for field meanings and limits.

`RefactorRequest` in `fr_ir.structural_change` renames Rust, Python and TypeScript functions and changes supported Rust parameter lists.
Bind its targets with `ChangeScope.bind` before reviewed task delivery. See the
[structural change contract](../../docs/structural-changes.md) for refusals and preservation limits.

`ModelSnapshot` and `ModelComparison` in `fr_ir.refinement` retain old/new pure Boolean models.
Explicit parameter maps support Rust refactors and Rust/Python comparison. Review the generated
relation, author its `preserves` proof, then attach it with `comparison.requirement()` and
`run_proofs`. [Model comparisons](../../docs/model-comparisons.md) describes the domain, freshness
checks and source-correspondence limits.

### Ordered Python expression transfers

Summary analysis now follows `and`, `or`, `not`, conditional expressions and comparison chains.
Boolean and `None` literals select operands; unknown selectors retain both alternatives.
`result.summaries.expression_control` exposes the required expression contract for
`python-scalar-summaries`. Reports must declare every current capability.
See [the expression contract](../../docs/expression-control.md) for effects, cache identities and limits.


`FunctionSummaries.call_binding` exposes the current parameter contract.
Explicit keyword arguments bind independently to positional-or-keyword
and keyword-only parameters (slots that calls must supply by name); `/` preserves positional-only parameters (slots that calls must supply by position). Argument expressions run in
source order before declaration-order summary substitution. Missing or invalid bindings leave the
analysis incomplete. Evaluated defaults, argument unpacking, referenced variadic values and keyword
calls to external rules remain unsupported.
See [Python call binding](../../docs/call-binding.md) for evaluation and refusal boundaries.

The contract supports immutable literal defaults.
`FunctionSummary.signature` exposes typed names, parameter kinds and exact parameter/default
occurrences. Reports must retain signatures. `SummaryParameter.required` distinguishes
required slots from admitted defaults. Entry parameters remain symbolic even when defaults exist.
See [literal defaults](../../docs/literal-defaults.md) for definition-time effects and cache boundaries.

Summary analysis supports literal sequence unpacking and chained local assignments.
`FunctionSummaries.assignment_control` exposes `AssignmentControl` with evaluation order, binding
and resource limits. The reader requires this contract in the report and analysis inputs.
See [scalar assignments](../../docs/scalar-assignments.md) for exact origins, explicit raises and refusal boundaries.

The current contract permits unused, unannotated `*args` and `**kwargs` declarations
when every call binds only fixed parameter slots. The body must contain no identifier with
the variadic parameter's name. `CallBinding.variadics` describes this required boundary.
Extra arguments still cause incomplete analysis after their expressions run.
Referenced variadic values, unpacking and definition-time effects remain unsupported.

`CallBinding.definitions` discloses the current declaration contract. Uncalled unannotated functions
with immutable literal defaults defer their bodies, including referenced variadics. Calling them
still requires scalar fixed-slot summaries. Coroutine and generator executions remain incomplete;
their bodies do not transfer during ordinary call construction.

`CallBinding.initialization` requires the current module initialization contract. Distinct ASCII
names may bind immutable scalar literals without making summary analysis incomplete. Rebinding,
function/import/rule collisions, annotations, special module attributes and evaluated or mutable
values stay refused or incomplete. Global value reads and imported literal values remain unsupported.
