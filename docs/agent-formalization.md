# Turn a small code question into a proof task

Start with the [complete first-proof lesson](first-lean-proof.md) if Lean, goals or tactics are new to you.
This reference explains the current commands and admitted source forms.
The [completion roadmap](../PLAN.md#r4-complete-missing-workflows) owns remaining source-connection work; [proof coverage](proof-coverage.md) records current checks.

Suppose you want to check an access rule: permission requires either staff access or ownership. `fr` can prepare a Lean proof task for supported functions.
The agent still writes the property and proof. An accepted proof establishes the stated property of the translated model; check its connection to the source before relying on it.

Lean is a proof checker. A property is the precise claim you ask it to check.
For example, “access requires staff status or ownership” is a property of an access function.
A model is a description of supported source behavior in Lean. A theorem proves a claim about that model under stated assumptions.
Checking the theorem and checking that the model describes the actual source are separate responsibilities.

## Commands, results and limits

`fr spec` prepares a Lean workspace from supported functions or recorded file structure.
It returns the translated model, the assumptions and commands for the next step.
The agent states the property and writes its proof.

For example, choose a Boolean access function, inspect its translated rule and state the permission
property you need. After Lean accepts the proof, read the remaining source-connection requirements.
`source_implementation_proved: false` means the result still does not prove the original function.

## Supported kernel

A typed function has known input and result types.
The admitted pure functions return values without external reads or writes.
The synchronous subset completes without pausing for asynchronous work.

Typed, synchronous pure functions can formalize from Rust, Go, Java static methods, Python,
TypeScript, TSX, Zig and Lean. Bodies admit immutable bindings, complete conditionals, returns,
Boolean operations, selected integer arithmetic, strings, tuples and homogeneous lists.
Candidate discovery retains refusals for untyped JavaScript/JSX, Bash, async handlers and other
excluded declarations. Calls, effects, implicit receivers, mutation, defaults, floating-point
coercion, partial source access and division policies require separate models.

The direct `fr-pure-kernel-1` evaluator additionally represents records, options, results, field
access and indexing. It uses nearest-first indexed bindings and checked signed-64 arithmetic.
Division truncates toward zero; remainder follows the dividend sign. Overflow, division by zero,
missing bindings, type errors and missing fields/indexes produce explicit failures.
Fuel ranges from 1 to 256, with 64 environment values, 4,096 input nodes and depth 64.
Request and response ceilings limit serialized bytes separately.

Generated source models use mathematical Lean `Int` or `Nat` arithmetic. Numeric source widths,
overflow and language coercion remain separate obligations. Evaluation and translation alone
supply no implementation equivalence proof.

## Structural targets

For HTML, CSS, SCSS, Sass, HCL, JSON, YAML, Helm, XML and Markdown, use
`PATH::__fr_structure__`. The model checks retained source byte ranges, name containment and ordered
immediate parent links. Each fact kind retains at most 32 rows; gap diagnostics retain 16.
The IR records omitted counts, clipped names, confidence and its provenance policy.
Parser completeness, omitted facts, rendering, configuration behavior and embedded execution remain unproved.
Markdown containing Mermaid and HTML carrying Tailwind classes use this structural boundary.
A file selector with a `formalize` guide goal selects this same workflow.

Choose `retained-facts-wellformed` to create the structural validity obligation. Choose `ir-model`
to relate the reviewed evaluator to the generated model. Both require agent-written tactics.

## Kernel/model correspondence

`ir-model` accepts at most eight Boolean inputs and a Boolean output, including structural snapshots.
Its theorem states that Lean's reviewed kernel evaluator at fuel 256 returns the generated model's value.
Named term definitions keep the theorem context small for large admitted snapshots.
Goal identities include the selected model module outside generated proof bodies and the reviewed library.
The package includes the exact reviewed semantic library. Scaffolding elaborates before history writes;
proof checking needs no manual dependency build. Regeneration preserves the written proof regions.
Strict checks refuse a changed semantic library. Typed targets anchor declarations; structural targets
anchor the complete source file.

`spec evidence` reports `kernel_correspondence` rows with separate source, IR, term, model and
semantic-library identities. A row reaches `checked_by_lean` only when the checked package retains
the current generated model, named term definition and exact proposition connecting the evaluator to that model.
`source_implementation_proved` remains false. Parser extraction and source semantics still require evidence.
General Lean laws cover binding resolution, shadowing (a nearer declaration hiding an earlier name), lifted indices, literal substitution,
evaluation determinism, short-circuit behavior and arithmetic bounds. A conditional multiplication/addition
law and a concrete grouping fixture cover operator-tree evaluation; parser lowering (converting source into the structured code model) remains separate.
Execution tests compare tested cases with executable Lean and installed source toolchains.
They do not prove general source implementation equivalence.

## Rust scalar connections

Use `fr --json spec plan src/lib.rs::function --property rust-scalar-model` to request a bounded arithmetic connection.
Save its JSON plan, scaffold it, then write and check tactics through the normal proof workflow.
Candidate discovery suggests this property only when the source passes its admission rules.

The theorem compares two descriptions of the function for every input within its declared bounds.
The generated model uses mathematical `Int` or `Nat` values.
The checked evaluator enforces Rust `i64` or `u64` bounds at each arithmetic operation.
It preserves bindings, branches and short-circuit evaluation.
Division by zero, signed minimum divided or reduced modulo `-1`, and out-of-range arithmetic return failure.
Proving equality with a successful model result therefore excludes those failures on every evaluated path.
The evaluator uses the expression's exact depth, up to 64, rather than searching for a larger budget.

For a tail-expression guard built from `u64` parameters, subtraction, `<=`
and `&&`, a second reader checks the parameter order and reconstructs the
term directly from the Rust syntax tree. A disagreement prevents a checked
claim. Evidence identifies this check as `source_term_cross_check`. The two
readers still share the Rust parser, and Lean does not verify the compiler.

This property admits at most eight inputs, Boolean values and one integer type throughout the signature.
The source gate checks local type declarations and literal forms before extraction.
Mixed integer widths, suffixed literals, casts, calls, mutation and collections need separate rules.
Unsuffixed decimal literals must also fit the existing expression reader.
Unsigned inputs still cover the complete `u64` range.

The [connection tests](../tests/rust_scalar_model.rs) cover the existing page-count function and the new `fits_window` function.
They include independent Rust and Lean executions at integer boundaries.
The window proof checks why subtraction is safe only after `offset <= total` succeeds.
The page-count proof checks division, remainder and the final increment, including invalid inputs.

`spec evidence` adds a `rust_scalar_correspondence` row after finding the exact current model, term and theorem.
Each row identifies the source, input types, arithmetic, model, proof module, toolchain, semantic library and trusted components.
`checked_by_lean` requires a successful package check and the current source admission rules.
Source, model, property and dependency edits invalidate the corresponding proof receipt.

This is a checked operational-model connection under explicit trust in parsing, extraction and the scalar rules.
It does not prove the Rust compiler or authenticate the source repository.
The broad `source_implementation_proved` flag remains false.
Historical proof-writing reports retain their original, weaker source connection and their original timing outcomes.

### Check the exact page-count source

One case goes further. The [independent Lean reader](../tests/fixtures/scalar/source-connection.lean)
starts from the raw bytes of the [existing Rust fixture](../tests/agent-eval/proof-writing/fixtures/src/pages.rs).
It checks the whole two-argument function and resolves the local binding without fr's
parser or typed extraction. Lean checks that the result is the fixed scalar term,
then checks the existing arithmetic argument for every pair of signed 64-bit inputs.

The reader admits one ASCII function with a guard, a local binding, an optional second guard and direct returns.
It implements the relevant precedence and signed arithmetic rules. It refuses other
syntax, including method calls and additional items, rather than approximating it.
The hosted test also compiles the exact file with Rust and checks boundary examples.
The case trusts file reading and byte delivery, the declared semantics of this Rust
fragment, the Rust compiler and runtime, and Lean. It does not verify the compiler.

The [hosted controls](../tests/fixtures/scalar/source_connection.rs) accept a renamed
function with fresh evidence, reject a fresh proof for wrong rounding, and expire
the receipt after a source or proof-module edit. A receipt binds the checked bytes,
complete Lean module and toolchain identities. It is not a signature or a replacement for replay.

The proof-connections workflow retains the source, complete Lean module and receipt in
the `page-count-source` directory of its `scalar-proofs` artifact. Replay the module
with the recorded Lean version using `lean -j 1 -DwarningAsError=true PageCountSource.lean`.
This evidence applies to the fixture and does not change fr's general source-proof flag.

### Specify and deliver a new last-page function

[LastPageIndexSpec](../tests/fixtures/scalar/last-page-index-spec.lean) names the
zero-based page containing the last item. For 20 items at 10 per page that is
page 1. Empty input and invalid page sizes return `-1`. The specification uses
mathematical page bounds and precedes the [Rust implementation](../tests/fixtures/scalar/last-page-index.rs).

The [Lean proof](../tests/fixtures/scalar/last-page-index-proof.lean) connects the
exact new source to that independent specification for every signed 64-bit input
pair. It also checks that evaluated arithmetic cannot fail. An off-by-one
variant compiles, but has a checked counterexample at 20 items and 10 per page.
The same reader still checks the original page-count case. Both cases retain
the trust assumptions above.

The hosted test delivers a patch with the source, specification, Lean module
and receipt, applies it in a fresh Git workspace, and reruns the proof and Rust
examples. Editing the delivered source or specification makes the receipt stale.
Find the files and patch in `last-page-index-source` in the `scalar-proofs` artifact.
Replay the Lean module with `lean -j 1 -DwarningAsError=true LastPageIndexSource.lean`.
This case adds no production CLI behavior.

## Direct evaluation and Python mirror

This complete Python fragment needs the installed client and a matching `fr` binary.
It evaluates an illustrated expression without reading project source.
`let` introduces a local value, `3`. Indexed bindings count outward from the nearest value:
`bound(0)` reads that local value and `bound(1)` reads the supplied `7`. The addition therefore returns `10`.

```python
from fr_ir.formal_kernel import KernelRequest, KernelTerm, KernelValue
from fr_ir.runtime import FrClient

term = KernelTerm.let(
    KernelTerm.literal(KernelValue("int", 3)),
    KernelTerm.binary("add", KernelTerm.bound(0), KernelTerm.bound(1)),
)
result = FrClient(".").kernel(KernelRequest(term, (KernelValue("int", 7),)))
assert result.passed and result.value == KernelValue("int", 10)
```

`fr spec kernel --from REQUEST --report-bytes 65536` accepts a regular JSON file or stdin (`-`).
It reads no project source and writes no history. An admitted evaluation failure returns
`passed: false` and a tagged failure; malformed requests or response ceilings fail the command.
The SDK checks exact fields, native value bounds, policies, request identity and result identity.
`FormalKernel.evaluation` mirrors language-neutral `SourceBinding` and `KernelEvidence` metadata.
`FormalBinding.rust_type` is the current wire field; `source_type` exposes that value in Python.

## Agent workflow

Initialize the checked package once:

```sh
fr --json spec init --write
```

Discover candidates without reading their source text:

```sh
fr --json spec candidates src --limit 32
```

Each row states eligibility, the reason, a declaration hash, property shapes that fit the
signature, and an exact `spec plan` action. Create a plan with only built-in properties you intend
to prove:

```sh
fr --json spec plan src/lib.rs::keep \
  --property identity --property idempotent > formal-plan.json
```

`fr-formal-plan-1` contains typed bindings, normalized semantic IR, the generated Lean definition,
property propositions, assumptions, remaining obligations and exact actions. Its `object_digest`
is the Merkle address of every semantic field; presentation actions are excluded from the address.
The Python `FormalPlan` class reads, validates, round-trips and stores this exact shape.

For a project-specific property, ask for the current model signature and proposition grammar:

```sh
fr --json spec property-task src/lib.rs::both --token-limit 4096 > property-task.json
```

`fr-property-task-1` contains no source body, theorem or proof. It binds the source declaration,
generated model name, input/output types, allowed term and proposition nodes, 8-parameter,
64-node and 16-level ceilings, empty templates and exact actions to one Merkle digest. The agent
authors `fr-formal-property-1` with that digest. Terms can name declared property parameters, call
the model, carry typed integer and Boolean literals, use admitted unary/binary operations and form
typed conditionals. Propositions provide equality, inequality, numeric ordering, Boolean truth,
negation, conjunction, disjunction and implication.

The zero-dependency Python mirror keeps the authored shape adjacent to the protocol:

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

Create the plan with the unchanged property tree:

```sh
fr --json spec plan src/lib.rs::both --property-from property.json > formal-plan.json
```

The agent owns the property name, parameters, proposition and every later proof tactic. `fr`
rejects stale task identities, unsafe or duplicate names, types outside the disclosed signature,
unknown variables, model argument count errors, type errors and oversized trees. The rendered theorem and
authored tree are both committed by the plan digest.

Scaffolding reparses the plan with unknown-field rejection, regenerates it from the current source
and requires exact equality before preparing a write:

```sh
fr --json spec scaffold --from formal-plan.json --write
```

A changed declaration, type mapping, model, proposition, authored property tree, assumption,
obligation or digest makes the plan stale. Regeneration only changes marked generated regions.
Before a scaffold write, the pinned Lean toolchain elaborates the exact generated module. Named
proof regions retain their bytes, and the existing handwritten extension region remains outside
generated content.

List compact proof commitments, then reveal one exact goal:

```sh
fr --json proof list specs --bytes 4096 --limit 8
fr --json proof list specs --goal DIGEST --bytes 4096 --limit 8
```

The catalog carries stable content addresses and reveal vectors. A selected detail discloses the
theorem header, source and signature anchors, proof-region name, proof command and verify command.
Copy its qualified `target`; `name` is the declared name and `qualified_name` includes the namespace.
Short theorem and marker aliases work only when they identify one region. Namespace and section scope remain distinct.
The serialized report stays within the requested byte ceiling. Clients can retain goal details by
digest in the same object-storage pattern as project disclosure.

Create a proof task without reading or reproducing the model file:

```sh
fr --json proof show specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity --bytes 4096
```

An exact target also works after a direct proof edit removed its unfinished marker.
For example, replacing `sorry` with an incorrect `exact false` still leaves the named theorem available
to `proof show` and `proof check`. Discovery lists all marked proofs, including completed or invalid drafts,
without requiring a separate debt label. Its counts distinguish unmarked theorems, absent theorems and omitted targets.
An empty catalog does not establish Lean acceptance. Keep the paired proof-region markers around the complete `by` body for repair.
See the [CLI discovery contract](../CLI.md#fr-proof) for scope limits and configuration exclusions.

`fr-proof-task-1` binds the selected goal, input contract, checker and exact actions to one content
address. Its direct and calculation templates contain only positions for agent-written tactics.
They do not contain a proof. To work interactively, start `proof.lean` with `skip`
(no `by`) and inspect after it:

```sh
fr --json proof state specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity --draft proof.lean --at 1:5 --bytes 4096 --timeout-seconds 30
```

The report contains the original `theorem`, current `goals` with available assumptions,
`goal_id`, `proof_digest` and `draft_location`. Coordinates start at one and count Unicode
characters. Inspect the end of each new step; before it, Lean can show the previous state.
`actions.inspect` in task and attempt reports supplies the command with cursor and deadline slots.
`goals` means work remains at that cursor. `closed-at-position` closes only that local branch;
`no-tactic-at-position` asks you to move into a tactic. All states say `acceptance: "not-checked"`.
The complete goal context is returned or the response ceiling fails explicitly.
The [interactive lesson](first-lean-proof.md#inspect-your-progress-after-each-step) shows two branches.

Replace `skip` with tactics that solve the actual goal, then check the whole draft without saving:

```sh
printf 'rfl\n' > proof.lean
fr --json proof check specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity --draft proof.lean --bytes 4096 --timeout-seconds 30
fr --json proof save specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity --draft proof.lean --bytes 4096 --timeout-seconds 30
fr --json spec verify specs
```

`proof check` returns `fr-proof-attempt-1`. A successful receipt binds the current goal, normalized
inserted tactics, pinned Lean checker and exact local package inputs through `checker_context_digest`.
For example, changing an imported access-policy definition expires the old task and receipt even when
the theorem's own file has not changed. The checker builds that module's current dependencies before
checking the proposed tactics; an old compiled import cannot stand in for changed source.

The package snapshot includes local `.lean` files, `lakefile.toml`, `lean-toolchain` and
`lake-manifest.json`. It excludes generated `.lake` data and history. Collection refuses symlinks,
more than 4,096 directory entries, more than 256 collected files, a file over 1 MiB or a total over 8 MiB.
These limits bound this check; a larger package needs a deliberately designed check, not a silent omission.
External dependency contents and the installed compiler remain declared trusted inputs; a package
fingerprint alone does not prove their correctness.

A failed attempt returns structured diagnostics within the selected
byte ceiling and no apply action. `proof save` repeats that Lean check before it prepares history.
When Lean rejects the draft, `proof save` returns the same report and writes nothing.
It rejects a leading `by`, admissions such as `sorry`, debt markers and ambiguous proof regions.
Temporary goals such as `refine ?_` are allowed when later tactics solve them; Lean rejects any goal left open. The
transaction supports `history undo`, `history redo`, plan review and Git patch export. `spec verify`
remains the authority for strict anchors and a warnings-as-errors Lake build.

## Verification boundary

`FrKernels.FormalPlan` proves the Boolean admission policies and abstract property operator and
relation rules. The Rust test compares 574 finite admission inputs with the Lean executable.
The resource-policy comparison adds 135 shared Rust/Python/Lean inputs.
The pure evaluator corpus adds 913 Rust/Lean executions, including arithmetic edges and structured values. Integration tests cover candidate exclusions,
plan addressing, plan tampering and drift, output without source text, proof preservation, bounded goal
disclosure, agent-authored multi-input properties, failed and corrected proof attempts, exact proof
replacement, undo and redo. Python independently recomputes plan, property-task, proof-task and
receipt addresses and rejects mutation.

Lean checks the proposition over the generated Lean definition. Source anchors check declaration
identity, signature maps check the declared type surface, and executable cases can test selected
Rust/model inputs. Parser correctness, semantic-IR extraction, source-to-Lean lowering, SHA-256,
Lean's implementation, source compilers and filesystem operations remain trusted or tested
components. General implementation equivalence remains an explicit obligation until a verified
generation or correspondence proof covers it.

## Retaining verification across revisions

`spec verify` and `spec evidence` now check every selected module after the package build.
An unimported module cannot inherit a successful build's theorem status.
Use `spec retain PACKAGE` for a review of bounded, dependency-free packages generated by `spec init`.
Execute with `--run --basis DIGEST` to retain a clean build and direct module results with their inputs.
[Investigation proof requirements](agent-investigations.md#retained-model-proofs) bind named theorems to resumable steps.
Retained reports distinguish Lean model proofs from source implementation correspondence.
