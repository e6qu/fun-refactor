# The command line

Use this reference after choosing the question you need to answer. The command names and
field names below match the tool; the examples explain why you would use them.

| Your question | Commands to start with |
| --- | --- |
| “Where is the checkout calculation?” | `project find`, `project show` |
| “Who calls it?” | `project calls`, `callers`, `refs` |
| “Can I rename it or change its parameters?” | `rename`, `signature`, or [coordinated changes](docs/structural-changes.md) |
| “Can this input reach the output?” | `project dataflow` for supported Python; read [result meanings](docs/understanding-results.md) |
| “What would the fix change?” | `author`, `rename`, or a task guide; inspect the preview |
| “Did the requested behavior improve?” | `checks`; choose a declared behavior test |
| “How do I write and check a Lean proof?” | `spec plan`, `proof list`, `proof start`, `proof state`, `proof check`, `proof save`, `spec evidence`; start with the [complete lesson](docs/first-lean-proof.md) |
| “How do I undo or deliver it?” | `history`, `workflow`, `git` |

A refactoring preserves the required behavior. A repair or feature deliberately changes it.
Prefer preserving comments, formatting and source outside the intended change; inspect any wider rewrite in the preview.
A name lookup, a possible trace, a passing behavior test and a checked Lean theorem establish different things.
See [what you can conclude](docs/understanding-results.md) when interpreting the output.

The binary is `fr`. It reads a workspace, answers questions about it, and
changes it. Ordinary analysis needs no daemon, index warmup or configuration file.
Optional project checks use `.fr/checks.json`.

The portable [fr skill](skills/fr/SKILL.md) teaches an agent how to select bounded queries, review changes and use recovery evidence.

## Read the examples

Run commands from the project folder unless an example supplies `-C PATH`.
The [tutorial](TUTORIAL.md) creates runnable sample files. This reference uses names such as `calculate` to illustrate a command.
Substitute names and files from your project; most reference snippets depend on earlier query results.

| Word or notation | Meaning in the examples |
| --- | --- |
| Declaration or symbol | A named piece of code, such as the function defined by `def calculate(value):` |
| Caller or reference | Code that calls the function, or another use of its name |
| Workspace or root | The project folder being inspected |
| `<HANDLE>` | The full returned reference to selected code; copy it instead of inventing one |
| `<TX>` | The returned ID of a saved source change, called a transaction |
| Basis or `TOKEN` | A returned reference connecting an action to the result you reviewed; copy it unchanged |
| Manifest | An input file describing the requested action and its parameters |
| Schema or contract | The exact fields and values a command accepts or returns |
| Omission or cutoff | Something the answer leaves unread or unchecked; inspect it before concluding the search finished |

Replace bracketed placeholders, including their brackets. A basis for one operation cannot authorize a different operation.
For example, a caller report's reference cannot replace the reference returned by an edit preview.
Data field names stay exact below so you can find them in JSON output.

Use these conventions when reading the commands below.

**Every command takes `--json`.** The text output is for reading and the JSON is
for a program. Both carry the same facts. Analysis records commonly use absolute `file` paths.
Project, history, Git and check reports also use paths relative to their reported root.

**Source edits start with a preview.** Commands such as `rename` and `author` show proposed changes without applying them.
Pass `--write` to apply an edit. `--save-plan` records the proposal without changing source.
`openapi --out` also authorizes writing its named output. See [Write guarantees](#write-guarantees) for failure and recovery behavior.
`checks --run` executes declared project commands; their side effects do not enter source history. `--record-for <TX>` can attach a passing receipt to one applied transaction.

**Read the reason and the operation stage after an error.** A refusal before applying an edit
leaves source unchanged. A check can fail after an edit reaches the files. Inspect the saved
result before retrying or undoing it; see [write guarantees](#write-guarantees).

## Structured workflow guidance

### `fr compatibility`

Check that the installed Python package and binary belong together before starting an agent session.

```sh
fr --json compatibility
```

`compatibility` reports the native distribution version, the exact compatible
`fun-refactor-ir` Python distribution version, the agent protocol revision and the
request and response schema sets. An agent should compare this report through
`FrClient.compatibility()` before relying on SDK types or wire contracts. The JSON
schema is `fr-sdk-compatibility-1`; the text form prints the versions and protocol
revision for a person.

### `fr audit`

Before asking for a trace or migration, check what the installed tool supports and what remains uncertain.

```sh
fr audit
fr --json audit workflows
```

`audit` summarizes support in the installed binary. It gives commands to open the `capabilities`,
`workflows`, `recipes`, `semantic`, `frameworks`, `proofs` or `boundaries` section.
The report comes from the same support rules the commands use.

For example, a supported Python edit can still refuse your function because its body contains
an unsupported construct. Read that reason before choosing another edit.
A listed test names a check to run; it does not say the check passed on your project.
A listed theorem states a property of its model; read how that model connects to the source.
See [the completion audit contract and deterministic sweep](docs/completion-audit.md).

### `fr guide`

If the next command is unclear, describe the task and ask for suggested steps.

```sh
fr guide --from GOAL.json
fr guide --from -
```

`guide` accepts `fr-agent-goal-1`: a purpose, optional full handle or exact selector, operation,
constraints, checks, proof expectation, context ceilings and optional task delivery policy. It
returns compact `fr-agent-guide-1` JSON in both output modes. It selects an existing language-aware
read or preview route and lists exact argument arrays, stdin input, output contracts and fields
the agent must author. Ambiguous selections and unsupported routes contain no actionable commands.

No guide action writes source or saves a plan. Exact scalar goals with checks contain one complete
task-change preview; other routes lead through direct refactoring, recipe, semantic, surface,
migration or proof contracts. Source requires explicit permission and a bounded reveal. The guide
binds the project revision, normalized goal, live capability forms/support, recipe vocabulary and
semantic catalog in a `frag1:` basis. Review the underlying complete preview before execution.

The Python `FrClient.guide` and `follow_guide` methods retain data, verify
the Merkle report identity, check response ceilings and revalidate guidance before following a ready
action. See [the goal, route and SDK contract](docs/agent-workflow-guide.md).

## Write guarantees

Native source editing commands record a transaction in `.fr-history/state.json` before changing source.
Ordinary analysis and the complete source-history workflow do not require Git to be installed.
The journal stores before/after text, existence, Unix permission modes, validation labels and source digests.
Replacements use staged files and filesystem renames. Other processes can observe intermediate states.
A handled failure restores the starting snapshots when the current files still match this transaction.
A conflicting file prevents recovery; the journal retains the source needed for manual repair.
The next invocation reports pending recovery. Further writes refuse until recovery succeeds.

`fr history recover <ID> --write` restores an interrupted operation to its starting state.
It checks all affected files before writing and accepts only the recorded before or after state.
Recovery can itself fail or stop; the same command can resume it.
Journal checkpoints, replacement contents and directory updates use filesystem sync operations.
These guarantees assume the filesystem honors sync and atomic rename.
Directory locks coordinate `fr` writers. Another program can still race a check and its subsequent rename.
Changes must stay inside the selected workspace and must not traverse parent symlinks. Only the explicit `file symlink` operation may create or replace a symlink leaf.
With a single file as `-C`, its parent owns the journal.

The native library's `edit::commit` retains handled-failure recovery without a persistent journal.
The browser workspace has no durable filesystem transaction.
A successful JSON write report follows the commit and includes its `transaction` identity.
A failed commit emits one error object. Run `fr history` to inspect pending recovery.
Journaled transition errors include `error.history` with phase, outcome and observed pending state.
See [host recovery](docs/host-recovery.md) for the error contract, fault matrix and limits.
Syntax validation rejects new parser errors; compilation and behavior require their own checks.

## Naming what to act on

Most commands take a `<TARGET>`. Write it one of two ways.

- A position: `src/parse.rs:120:8`. The line and column are 1-based and land on
  the identifier.
- A bare name: `parse_file`. Where the workspace declares that name once, the
  command proceeds. Where it declares it more than once, the refusal lists every
  declaration and asks for a position.

A position is always unambiguous. A bare name is convenient and sometimes
ambiguous, and the tool tells you which case you are in.

## Global options

| Option | What it does |
|---|---|
| `--save-plan` | Store a change plan and return its transaction ID. Conflicts with `--write`. |
| `--context-basis <BASIS>` | Omit context retained from a matching full project report or saved source transaction. Stale or conflicting bases refuse before writes. |
| `--plan-basis <BASIS>` | Persist a complete author or migration plan while omitting payload already reviewed under its exact basis. |
| `--json` | Machine-readable output instead of text |
| `-C`, `--root <ROOT>` | The workspace to act on. Naming a single file scans that file alone. Default `.` |
| `--max-file-size <BYTES>` | Skip files larger than this. Default 4 MiB. Every command warns when a scan skipped one |
| `--no-ignore` | Read files `.gitignore` excludes, and hidden files. Generated and vendored trees are refactoring targets like any other |
| `--no-cache` | Parse and extract every file instead of reusing cached facts |
| `-V`, `--version` | Print the version |

See the [agent context protocol](docs/agent-context-protocol.md) for exact reconstruction rules and the separate project and transaction basis namespaces.

`--max-file-size` matters more than it looks. A skipped file is invisible to
every analysis, so a rename can miss uses inside it. The warning is there so a
silent gap cannot read as a clean answer.

## Understanding a workspace

### `fr checks`

For a rounding fix, inspect the available test commands and select the one that checks rounding.

List `.fr/checks.json` declarations without execution, then select names with `--run NAME --basis TOKEN`.
The listing provides the configuration token, argv, working directory, timeout and declared coverage.
Execution reports bounded output, individual failures and checks that did not run.
See [project checks](docs/project-checks.md) for the schema, limits and process boundaries.
Use `--quiet-success` to omit successful stream text while retaining bounded failure diagnostics.
After reviewing the listing, add `--no-declarations` to omit repeated command metadata; names, basis, outcomes and diagnostics remain.
Execution hashes the supported-source snapshot before the first check and after every selected check. Source or check-configuration drift makes the report fail.
Add `--record-for <TX>` to record a passing `frce1:` receipt on an applied source-history transaction whose affected files still match.


### `fr scan`

Find the files and languages present before choosing where to investigate.

List the files `fr` can act on, and count the ones it cannot.

```
fr scan [--lang <LANGUAGE>]
```

Files in no supported language count by extension rather than listing one by
one. A build that omits a grammar says so here rather than calling the file
unsupported.

### `fr parse`

Check whether the tool can read a file before relying on relationships extracted from it.

Parse every file and report syntax health.

```
fr parse [--lang <LANGUAGE>] [--stats]
```

A file with syntax errors still reaches the index, carrying partial facts. Run
this to find out which files those are. `--stats` adds node counts per
language.

### `fr symbols`

List declarations when you need to find the part of a project related to the task.

List what the workspace declares.

```
fr symbols [PATHS]... [--lang <L>] [--name <N>] [--kind <K>] [--stats]
```

`--kind` takes the kinds the model has: `function`, `struct`, `enum`, `key`,
`selector`, `element-id` and the rest. `--name` filters by name.

### `fr def`

Find the declaration for a name you encounter in the code.

Show every place a symbol is defined.

```
fr def <TARGET> [--first]
```

More than one definition is an ordinary answer: Java overloads, a name declared
per platform, a key set in two values files. `--first` takes the first and is
for scripts that want one.

### `fr type`

Inspect the type information available for the selected name.

Show a symbol's type: what the source declared, or what follows from what it
did.

```
fr type <TARGET>
```

Where the source wrote a type, that is the answer. Where it did not, the
assignments and call sites settle one. The report says which of the two you are
reading.

A value follows the language's own rules too, in Python, TypeScript, Go, Java and Rust.
The rules cover common built-in functions and methods of text, numbers and lists.
They cover indexing, slicing, comparisons, negation, casts and typed number literals.
A name unpacked from a pair, an array or a call with two results gets its own part.
A Go `range` gives the index and the element their types.
A Python list or dictionary written with items of one type gives that type to its items.
That holds while the file never adds to it or stores into it.

A Python dictionary is a `dict`.
Some values stay without a type: a TypeScript object literal, and a Rust value whose type
the compiler works out from later use.

### `fr implementations`

When several types implement an interface, find the implementations you may need to inspect.

Show the concrete implementations of an abstract declaration.

```
fr implementations <TARGET>
```

Reads the four declared hierarchies. A Rust `impl Trait for Type`, a Go
interface a type covers, a TypeScript `implements` or `extends`, a Python base
class. Zig and Bash declare no such relationship, and the refusal says so.

### `fr usages` and `fr refs`

Before renaming a helper, inspect its known uses and the confidence of each match.

Show every use of a symbol.

```
fr usages <TARGET> [--include-unresolved]
fr refs   <TARGET> [--include-unresolved]
```

`usages` groups by file and is for reading. `refs` is flat and is for scripts.
Both carry a confidence per reference: `exact`, `import-qualified`,
`field-based` or `name-only`. `--include-unresolved` adds the references that
resolved to nothing, which is what you want before deleting anything.

### `fr callers` and `fr callees`

Ask which functions call this helper, or which helpers it calls.

Walk the call graph.

```
fr callers <TARGET> [--depth <N>]
fr callees <TARGET> [--depth <N>]
```

Each edge carries its confidence and its origin. The output marks an edge from
a hierarchy fan-out, and one through a function held in a field. A walk stops at an
unresolved call and says so rather than guessing past it.

### `fr graph`

View the reported function relationships when a problem spans several calls.

Export the whole call graph.

```
fr graph [--dot]
```

`--dot` writes Graphviz. The JSON carries every node, every edge, and counts by
confidence and by origin.

A call through a parameter reaches each function some caller passes in that position.
A call through `table[key]()` reaches each function the table's literal holds.
A call to a decorated Python function also reaches the wrapper its decorator returns.
An `implied` edge covers a method the language calls without naming it.
Examples are Python `__init__`, `__len__`, operators and `with`, Rust operators, `to_string` and `drop`, and Java `toString` in joined text.
The graph adds one where the site writes the type, as in `len(Box())`.
A Python call of a name that resolves to a class reaches its `__init__`, or the nearest base's.
A subscript, membership test, operator or property read on `self` reaches the class's method and each override below it.
A call through a parameter also reaches the function that its default names.
A field that a class only ever assigns one constructed class counts as that class, as in `with self.timer`.
The same holds for a field of a base class in the same file, and for a property that only returns such a field.
A property read on `super()` reaches the getter of the nearest base.
A class attribute assigned `staticmethod(f)` or `classmethod(f)` holds `f`.
A member of a builtin type or of a module outside the workspace gets no edge, as in `tuple.__hash__(self)`.
A parameter named like a builtin, such as `len`, is not that builtin.
An import of a Python module prefers the `.py` file over a `.pyi` stub beside it.
A call through any other value held in a field or a list gets no edge.
A name built from text at run time stays open.

### `fr entrypoints`

Find likely places where a request, command or test enters the project.

List the detected entry points.

```
fr entrypoints [--kind <K>] [--catalogs <PATH>] [--unreachable]
```

Entry points are data and not hardcoded rules: per-framework catalogs say what
one looks like. `--catalogs` points at your own. `--unreachable` inverts the
question and lists what no entry point reaches.

### `fr flow`

Investigate where a configuration value comes from and which setting wins.

Trace where a value comes from or goes to.

```
fr flow <backward|forward> <TARGET> [--depth <N>]
        [--set K=V] [--set-string K=V] [--set-file K=PATH] [--set-json K=JSON]
```

For imperative languages this is dataflow. For a configuration language with a
substitution model it is provenance: which document overrode which. The `--set`
family supplies Helm values the way `helm` itself takes them, so a chain that
depends on one still resolves.

Terraform loads `terraform.tfvars`, then `terraform.tfvars.json`, then every
`*.auto.tfvars` and `*.auto.tfvars.json` file by name. The trace ranks them in
that order and leaves out any other `.tfvars` file. A forward trace from an
entry of a loaded file continues into the variable it sets. A read of one
attribute of an object follows that attribute alone.

A value passed as a module argument continues into that module's variable and
out through the outputs that read it. Each `module` block is its own instance:
the trace leaves a module through the call it entered. A variable's default
reaches only the calls that pass no argument for it.

In a Helm template the trace follows a value held in a `$variable`. A template
that reads a whole map depends on every key under it. A line under an `if`,
`with` or `range` depends on the value the condition reads. With `-f` or
`--set` given, the answer names the winning source even when only one sets
the key.

### `fr stitch`

Connect a configuration setting to a code use that the tool can identify.

Trace configuration into the code that reads it.

```
fr stitch [--env <NAME>] [--orphaned] [--files] [--flags]
```

Three questions, one command.

- With no flag: environment variables. A manifest or a compose file declares
  one, and this finds every `getenv` that reads it. `--orphaned` lists the ones
  nothing reads. The search covers Python, TypeScript, Go, Java and Rust. It
  follows an import under another name, an object held in a variable and a name
  kept in a constant. TypeScript names unpacked from `process.env` count too. A
  name the program builds at run time has no read. A chart that writes its
  variables in a `range` over a map in its values gets one chain per key the
  values file lists. A `range` over a list of `name` and `value` entries, or
  `toYaml` of such a list under `env:`, gets one chain per entry. The chain names
  the entry by its place, as in `.Values.extraEnv[0].value`. A chart's own
  values file declares no variable. A list a named template builds gets no
  chain.
- `--files`: the file a path names. The script a CI step runs, the template a
  Terraform resource renders, the file a Markdown link points at. A path either
  exists or it does not, so this edge is exact.
- `--flags`: the program that declares a `--flag` a script passes. clap, Go's
  `flag` package, `argparse` and commander. The report names a flag something
  passes and nothing declares, which is what a renamed flag looks like.

### `fr impact`

Before changing a declaration, inspect the reported code that depends on it.

Show everything a change to a symbol could affect.

```
fr impact <TARGET> [--caller-depth <N>]
```

References, callers to a depth, and the config and contract edges that reach it.
This is the command to run before agreeing to a change, not after.

### `fr capabilities`

Check whether the requested edit is supported for the selected language.

Show what this tool can do, per language.

```
fr capabilities [--capability <C>] [--lang <L>] [--markdown | --qualification]
```

Support comes from the rules the commands use. An unsupported operation includes its reason.
For example, ask whether fr can rename Lean names:

```sh
fr --json capabilities --capability rename --lang lean
```

The filters apply to JSON, plain text and `--markdown` tables.
Plain-text totals count only the selected operations and languages.
With `--qualification`, the `fr-capability-qualification-1` object contains `rows` with `qualification`: selected forms, linked checks, coverage guide, remaining obligation and roadmap owner.
Implementation, candidate qualification, unfamiliar-task validation and release have separate status fields.
Each `independent_check` names the test that runs real programs or tools, and the forms it covers.
These records name checks to run. They do not claim a passing result for the installed binary.
The [coverage guides](docs/README.md#find-supporting-details) own the detailed semantic contracts.

### `fr intent`

Ask a specific supported question about the selected code and inspect the result before acting.

`fr --json intent --from INTENT.json` compiles one `fr-agent-intent-1` request directly from one
verified project snapshot. Pass `-` to read at most 64 KiB from standard input. The manifest names
one full file, directory or declaration handle, an `understand`, `trace`, `change`, `migrate` or `prove` purpose, and
one through 32 named evidence projections:

```json
{"schema":"fr-agent-intent-1","target":"frp1:...","purpose":"trace","needs":[{"name":"map","section":"code_map","pointer":"/target"},{"name":"calls","section":"call_traces","pointer":""}],"token_limit":4096,"call_limit":192,"packet_limit":8192}
```

Each purpose admits only its declared sections. A pointer is relative to that section and follows
RFC 6901. The result is one `fr-agent-context-1` packet containing selected structured values and their content fingerprints, without source text.
It also binds the exact manifest, project and view identities, and measured
compact JSON bytes. It performs no progressive-disclosure subprocess calls. Missing pointers, stale
handles, cross-purpose sections, unknown fields and packets beyond the requested 1–64 KiB limit
refuse without returning a partial selection.

A `change` intent may also carry one direct reviewed task change under `action.task_change`. Its
`requests` array must be empty, it must contain exactly one target and that literal target must equal
the intent target. `action.diff_bytes` defaults to 4,096; `action.report_bytes` defaults to 65,536.
Preview returns the evidence selections and an `fr-agent-action-1` review under the same packet
ceiling:

```json
{"schema":"fr-agent-intent-1","target":"frp1:...","purpose":"change","needs":[{"name":"map","section":"code_map","pointer":"/target"}],"token_limit":4096,"call_limit":192,"packet_limit":65536,"action":{"task_change":{"schema":"fr-task-change-1","requests":[],"targets":[{"id":"body","handle":"frp1:...","op":"replace-body-semantic","fragment":"{\"schema\":\"fr-semantic-body-1\",...}"}],"postconditions":{"files-changed":1,"changed-operations":1},"checks":["unit"],"delivery":{"check-original":true,"compact-success":true,"exercise-reversal":true,"patch":"artifacts/change.patch","check-output-bytes":2048}},"diff_bytes":4096,"report_bytes":65536}}
```

Execute the unchanged review with `fr --json intent --from INTENT.json --write --basis <FRAA1>`.
The outer basis commits the exact intent and task-change basis. Preview remains read-only. Write
rebuilds all evidence before the established task-change lifecycle records history, runs declared
checks, exercises requested undo/redo and delivers the Git patch. Wrong purposes, indirect targets,
stale source, changed manifests and mismatched bases refuse before history creation.

Tagged actions use `action.schema = "fr-intent-action-2"` and
`action.operation = {"kind": KIND, ...}`. `diff_bytes` and `report_bytes` keep the existing bounds;
`proof_expectation` is `none` or `model`. Implementation expectations refuse without separate evidence.

| Kind | Purpose | Authored fields |
|---|---|---|
| `task-change` | `change` | `task_change`: existing manifest; 0–16 requests and 1–32 targets |
| `author-batch` | `change` | `author_batch`, `checks`, `delivery` |
| `recipe` | `change` | Inline `recipe` DSL, `checks`, `delivery` |
| `capability` | Any for reads; `change` for writes | `capability`, scalar `parameters`, optional byte `range`, writing `checks`/`delivery` |
| `framework-migration` | `migrate` | `feature`, `to`, `out`, `checks`, `delivery`; optional registration, dependency and cutover fields |
| `project-query` | Any | 1–16 existing project-batch `requests`, including the exact intent target |
| `surface-edit` | `change` | Returned `edit` ID, `to`, `checks`, `delivery` |
| `property-task` | `prove` | No additional fields |
| `formal-plan` | `prove` | `properties`, optional typed `agent_properties`; writing `package`, `checks`, `delivery` |
| `proof-task` | `prove` | Exact `obligation` |
| `proof-submission` | `prove` | Exact `obligation`, agent-written `tactics`, response `bytes`, `timeout_seconds`, `checks`, `delivery` |

A capability range is the public `{"start": BYTE, "end": BYTE}` span and must lie in the selected
source/declaration. Extraction uses the full span; call inlining, rewrites and flow use its start.
Direct capabilities use the existing planners and retain their original scope:
restructuring, entry-point discovery and stitching can cover the workspace. Recipes anchored to a
declaration must resolve only the selected declaration through the recipe selector. Equal names that the
DSL cannot distinguish refuse; task and capability actions retain exact handles.

Optional `action.guide = {"goal": ORIGINAL_GOAL, "basis": GUIDE_BASIS}` binds a navigator route.
Native compilation revalidates goal, admission, target, purpose and authored operation in the same
snapshot. Capability goals accept a byte `range` for extraction or a call/rewrite/flow position.
Each secondary task target has `additional_evidence` with its exact view identity,
selected values and Merkle digests, under the same final packet ceiling. File/directory evidence
returns structural code maps and exact declaration continuations for calls, impact and value flow.

Preview returns `fr-agent-action-2` under `/action`. Its `fraa2:` identity commits the complete
outer packet, exact-change commitment, checks, proof expectation and delivery. Execute unchanged
input with `--write --basis FRAA2`; the normalized `fr-agent-action-result-2` includes checked
workflow evidence and explicit claims. Read-only plans and task packets cannot execute.

Lean must accept agent tactics before history creation. Formal scaffolds and proofs additionally
pass strict source/signature checks and a Lake build of their planned package in an isolated copy.
Named scaffold obligations remain explicit build warnings. `fr spec verify` still treats warnings
as errors. Proof receipts establish acceptance of the submitted theorem; implementation
correspondence (the stated connection between two descriptions) remains false; the report lists remaining obligations.

## Finding work

### `fr duplicates`

Find similar code when deciding whether a repeated helper needs a shared implementation.

Find code written more than once.

```
fr duplicates [--min-tokens <N>] [--exact] [--lang <L>] [--path <P>]
```

Structural by default, so two copies that differ in their names still match.
`--exact` demands the same tokens.

A copy can be one whole block or a run of statements that two longer bodies
share. Each finding states how its copies relate. `identical` copies have the
same tokens. `renamed` copies differ only in their own names and in names each
declares and reads inside itself, so one can stand in for the other. `shape`
copies differ in a value or in a name the surrounding code reads; compare them
before you merge them. With `--json` each copy that is one whole declaration
carries its `name`.

Whole declarations with the same text can still mean different things. One file
may set its own `LIMIT`, or import `scale` from another module. The finding then
adds `The copies read different definitions of LIMIT.` and `--json` lists the
names under `apart`. Keep such copies apart, or pass the name in as an argument
before one definition serves both.

### `fr unused`

Find declarations that appear unused, then review the search limits before deleting them.

List symbols nothing appears to use.

```
fr unused [--catalogs <P>] [--lang <L>] [--path <P>] [--internal]
```

"Appears" carries weight. A symbol reached only through a hierarchy fan-out or a
function value is spared, and the report says which. `--internal` restricts the
answer to symbols the workspace does not export.

## Changing code

Every command here prints a diff and needs `--write` to apply it.

### `fr rename`

Preview a new name and the references the tool proposes to update.

```
fr rename <TARGET> <NEW_NAME> [--write]
```

Renames the declaration and every reference that provably points at it. A
reference the tool cannot prove stays where it is, and the report names it.

Some forms hold the name as text, and the edit follows three of them.
They are a Python keyword argument, an `__all__` entry and a Rust format-string capture.
A destructuring shorthand keeps its property name: `{ count }` becomes `{ count: total }`.
A Go name that another package reads refuses a lower-case name.
A lookup by text, such as `getattr(box, "get")`, stays as written. A warning names its line.

### `fr extract`

Move a selected code region into a helper while reviewing the required inputs and outputs.

```
fr extract <RANGE> <NAME> [--function] [--all] [--write]
```

An expression becomes a named binding. With `--function`, a run of statements
becomes a function. Its parameters come from what the selection reads, and its
return from what the rest of the body needs. `--all` extracts every occurrence
of the same expression. An expression behind `and`, a branch or a loop condition
refuses when evaluating it first could change the result.

A region holding a `return` leaves the enclosing function, and a call does not.
Every target extracts one anyway. The new function answers, and the call site
does the returning. Each says it its own way.

| Target | The new function answers | The call site |
|---|---|---|
| Rust | `Option<T>` | `if let Some(answer) = f(…) { return answer; }` |
| Go | `(T, bool)` | `if answer, ok := f(…); ok { return answer }` |
| Zig | `?T` | `if (f(…)) \|answer\| { return answer; }` |
| Java | `Optional<T>` | `var answer = f(…); if (answer.isPresent()) …` |
| TypeScript | `[T, true] \| [null, false]` | `const [answer, ok] = f(…); if (ok) …` |
| Python | a pair | `answer, ok = f(…)` then `if ok:` |

Where the enclosing function answers nothing, the new one answers a flag and the
call site returns bare.

TypeScript takes a discriminated pair rather than `[T \| null, boolean]`. Strict
mode refuses to return the nullable half. Go declares a zero on the way out,
since nothing here knows a named type's zero.

A region that both returns and produces a value the code after it reads refuses.
One answer cannot carry both, and the refusal names the bindings.

### `fr inline`

Preview replacing a helper call with its implementation.

```
fr inline <TARGET> [--call] [--write]
```

The inverse. A variable's uses take its value; with `--call`, a call takes the
callee's body. Precedence is restored from structure, so an inlined `a + b`
inside a multiplication keeps its brackets.

Both forms refuse when the program would evaluate a value earlier, later, twice
or never. For example, `old = a; a = 2; return old` keeps its variable.
See [evaluation order](docs/refactoring-coverage.md#evaluation-order) for the checks and limits.

### `fr signature`

When changing arguments, review the declaration and the callers that need corresponding edits.

```
fr signature <TARGET> <CHANGE> [--write]
```

Change a function's parameters and update every call site. The change takes one
of three forms.

| Form | What it does |
|---|---|
| `remove:<i>` | Drop the parameter at index `i`, and its argument at every call |
| `move:<from>:<to>` | Move one parameter, shift the intervening parameters, and update calls to match |
| `add:<i>:<declaration>:<argument>` | Insert a parameter, and pass `<argument>` at every call |

`remove:1` drops the second parameter. `add:0:limit: int:50` puts `limit: int`
first and passes `50`.

Moving position 0 to 2 changes `(a, b, c)` to `(b, c, a)`.
Removed arguments must be literals; moved arguments must be literals or plain reads throughout the moved range.
Calls, property access, indexing and other expressions with unchecked evaluation refuse.
Retained arguments keep their order and source bytes. Shell substitutions with effects also refuse.
Python keyword arguments follow their parameter names. A partially omitted moved range refuses rather than changing default bindings.
An index never counts `self`. A method call counts when the receiver's type is known.
Go parameters that share one type, as in `a, b int`, come out with one type each.
See [refactoring coverage](docs/refactoring-coverage.md) for checks and remaining limits.

### `fr move`

Preview moving a declaration and updating the references the tool can resolve.

```
fr move <TARGET> <DESTINATION> [--write]
```

Move a top-level symbol to another file and repoint every import. Refuses where
moving would change what a name means: Java ties a file to its public type, and
markup has no import to repoint.

### `fr delete`

Check known references before previewing removal of a declaration.

```
fr delete <TARGET> [--write]
```

Delete a symbol, refusing if anything still uses it. A file that failed to parse
counts as possibly hiding a use, so the refusal states what it could not see.
Deleting an unused `x = send()` also refuses, because it would remove the call.

### `fr imports`

Preview a cleanup of imports in the selected file.

```
fr imports [FILE] [--write]
```

Remove unused imports and sort the rest. Per file, or across the workspace.

### `fr remove-flag`

Preview the code that remains when a supported flag has one chosen value.

```
fr remove-flag <FLAG> [--value <BOOL>] [--write]
```

Remove a feature flag and everything that only existed to serve it. The branch
not taken goes, the condition goes, and the code that only that branch called
goes with them.

### `fr rewrite`

Preview a supported change to an expression or statement.

```
fr rewrite <TARGET> [REWRITE] [--write]
```

Apply a local transformation. With no rewrite named, lists the ones that apply
at that position.

### `fr restructure`

Preview a supported change to the organization of selected code.

```
fr restructure <PATTERN> <TEMPLATE> [--lang <L>] [--write]
```

Rewrite every occurrence of a code shape. Write the pattern and the template in
the target language, with metavariables for the parts that vary.

### `fr recipe`

Repeat a group of related edits and review their combined result.

```
fr recipe <FILE> [--write] [--explain] [--catalogs <P>]
fr recipe --vocabulary [--json]
```

Run a refactoring recipe: find, do, expect. Failed planning prevents the write.
Accepted plans use the shared commit and recovery path.
`--explain` prints what the recipe would do without doing it. The language is
documented in [RECIPES.md](RECIPES.md).

`--vocabulary` prints the language itself. Every verb with the form its arguments
take. The predicates a step takes for a symbol, and the fewer it takes for a
file. The rewrites this build has, and the languages. Every list comes from the
code that reads a recipe. With `--json`, a program writing a recipe reads what it
may write.

### `fr spec`

State the property you want checked, then inspect the proof task and its source connection.

```
fr spec init [PATH] [--write]

fr spec kernel --from REQUEST [--report-bytes BYTES]
fr spec candidates [PATH...] [--limit COUNT]
fr spec property-task SOURCE::SYMBOL [--token-limit BYTES]
fr spec plan SOURCE::SYMBOL [--property KIND]... [--property-from FILE]...
fr spec scaffold SOURCE::SYMBOL [--package PATH] [--write]
fr spec scaffold --from PLAN [--package PATH] [--write]

fr spec ci [--package PATH] [--max-debt COUNT] [--write]

fr spec check [PATH...]
fr spec check [PATH...] --strict --max-debt COUNT
fr spec sync [PATH...] [--write]
fr spec verify [PATH...]
fr spec evidence [PATH...]
```

Use `spec candidates`, `property-task`, `plan` and `scaffold` to select a source function,
describe a claim, and create its Lean model. Use `proof` to write the proof.
The [complete lesson](docs/first-lean-proof.md) walks through a staff-or-owner access rule.
The agent authors the claim and tactics; fr checks them without inventing either.

`kernel` evaluates `fr-pure-kernel-1` terms without reading project source or writing history.
Its report states checked signed-64 arithmetic, partiality and indexed binding policies.
`--from -` reads stdin; request and result byte ceilings apply separately.
Evaluation failures return a successful report with `passed: false` and a failure tag.
Malformed requests and oversized reports fail the command.

Generated plans admit typed pure declarations from the shared imperative readers.
Declarative sources use `PATH::__fr_structure__`, with explicit retained-fact limits and omissions.
`retained-facts-wellformed` proves structural validity; `ir-model` relates Boolean models to the reviewed evaluator.
The agent supplies the tactics. `evidence.kernel_correspondence` names checked relations and their independent identities.
Source implementation equivalence remains a separate obligation.

`rust-scalar-model` compares checked Rust scalar evaluation with the generated mathematical model.
It admits `bool` and one integer type, `i64` or `u64`, with at most eight inputs.
The theorem covers every input within that type's bounds and excludes arithmetic failure on evaluated paths.
`evidence.rust_scalar_correspondence` records its status, identities, scope and trusted components.
See [Rust scalar connections](docs/agent-formalization.md#rust-scalar-connections) for the source boundary.

`init` plans a minimal Lake package at `specs/`, or at the selected workspace-relative
path. It pins the supported Lean toolchain and creates `lakefile.toml` plus the
`FrSpecs` library root. The library is a default checked target. The command refuses
to leave the workspace, traverse a symlink or replace a differing file. It is a dry
run until `--write`; `--save-plan` records the three absent-file snapshots for later
`history apply`. Ordinary history undo and redo remove and restore them together.

`scaffold` selects one qualified Rust function from a source file. It creates a model
module, a full source anchor and an explicit signature map, then imports that module
from `FrSpecs.lean`. Supported types are booleans, strings, integer families, unit,
references, tuples, `Option`, `Result`, `Vec` and `Box` compositions. Other types and
parameter patterns refuse before history records a change. The generated body contains
one `sorry`, inside a handwritten region, so `spec verify` fails until the user defines
the model and proves the selected property. JSON separates that model obligation from
the anchored signature evidence and makes no implementation-correspondence claim.
Run the same scaffold command after a source change to refresh its generated anchor,
map and declaration signature. It replaces only the uniquely marked generated region
and checks that the model still belongs to the selected source declaration. The marked
handwritten region remains byte-identical. Missing or duplicate ownership markers
refuse the full transaction.

`ci` generates `.github/workflows/fr-lean.yml` for one initialized package. The
workflow installs the current `fr` version and runs strict correspondence with the
selected debt ceiling. It gives the package to `leanprover/lean-action@v1` with Lake
warnings treated as errors. It grants read-only repository contents permission.
Generation refuses a workflow-path symlink or a differing existing workflow. Preview,
saved-plan, write, undo and redo use the same source-history contract as other files.

Check that Lean models still point at the declarations they model. With no path,
the command reads `kernels/` and `specs/`. A model names a declaration with an
anchor such as `-- fr:spec src/edit.rs::apply_to_string @ 3e192284`. The hash
comes from the declaration's full source span. A changed hash is stale. A gone or
ambiguous declaration is missing. The report also counts live `sorry` obligations.
`--json` returns every anchor as data. Stale and missing anchors exit unsuccessfully. JSON failures return one report, including its anchor and signature diagnostics.

`sync` turns each stale hash into a reparse-checked Lean edit. It prints the exact
diff by default and commits every renewal together with `--write`. A missing target
stops the whole run before it writes, so a partly repaired spec cannot hide a broken
one. Sync renews the source identity only; it never guesses a Lean signature or edits
the declaration body and its proofs. Before commit, it rechecks every source declaration
it planned against.

An anchor can carry one `-- fr:signature` line. It goes before the Lean definition. Each
semicolon-separated part maps one source surface to the model surface, for example
`source: &str => source: String; return: Result<String> => return: Option String`.
`check` verifies both declarations against that explicit mapping. A stale or malformed
mapping also blocks `sync`.

Add `--strict` to require a mapping beside every anchor in the selected specs. This is
the CI mode for a kernel tree that treats a source hash alone as incomplete evidence.
Strict checks also require a `-- fr:debt NAME` marker immediately before each live
`sorry`. Every obligation appears in the bounded `debts` report with its file, line,
name or naming error. `--max-debt COUNT` fails when the current total exceeds its
reviewed ceiling. Lower that ceiling as proofs discharge; a later increase then fails.

`verify` always runs that strict correspondence check first. When it passes, the command
finds the `lakefile.lean` or `lakefile.toml` owning each selected spec and runs
`lake build --wfail` once per package. Lake can write build artifacts; `fr` does not edit source. JSON includes the strict report,
each package, its result, and Lean's output.

`evidence` runs the same strict correspondence and Lake checks, then reports theorem
and lemma declarations as covered model properties. It lists declared `axiom`,
`opaque` and `constant` assumptions, trusted components, named debt and the remaining
implementation/model proof obligation. Its axiom analysis covers declared syntax; it
does not compute each theorem's transitive axiom dependencies. The correspondence
record distinguishes anchor identity, mapped signatures, executable comparisons and
implementation proofs. The latter two stay false unless future evidence supplies them.

### `fr proof`

Inspect a claim, write proof steps, and ask Lean to check the complete draft.

```sh
fr proof list PATH... --limit COUNT --bytes BYTES
fr proof show SPEC::OBLIGATION --bytes BYTES
fr proof start SPEC::OBLIGATION --draft NEW_FILE --bytes BYTES --timeout-seconds SECONDS
fr proof state SPEC::OBLIGATION --draft FILE --at POSITION --bytes BYTES --timeout-seconds SECONDS
fr proof check SPEC::OBLIGATION --draft FILE --bytes BYTES --timeout-seconds SECONDS
fr proof save SPEC::OBLIGATION --draft FILE --bytes BYTES --timeout-seconds SECONDS
```

`proof list` returns targets such as `specs/FrSpecs/Access.lean::FrSpecs.allowedModel_access_rule`.
Copy `target` unchanged. `name` is the declared name; `qualified_name` includes its namespace.
An unambiguous declared name or region marker remains a valid short alias.
The catalog includes every explicit proof region, even without a debt label or after completing its proof.
Its `discovery` counts distinguish unmarked theorems from scopes without theorems; `omitted` counts undisclosed targets.
Proof editing requires paired `fr:proof-begin/end` comments around a named theorem's complete `by` body.
Unmarked theorems remain outside this editing boundary. Discovery does not establish Lean acceptance.
Package configuration and generated dependency directories are excluded from discovery; checking still binds package inputs.
Discovery admits at most 256 files, 1 MiB per source and 8 MiB in total. Select a smaller scope on refusal.
`proof show` explains that target's parameters, assumptions and conclusions.
`proof start` creates a draft containing `skip` (a step that leaves the goal open),
then asks Lean for the actual goal. It refuses to overwrite an existing draft.
After editing, use `proof state --at end` to inspect the last nonblank line.
For a particular branch use `--at LINE:end` or one-based Unicode `LINE:COLUMN` coordinates.
Each goal has separate `context` and `goal` text fields: available variables and facts,
then the statement still to prove.

All proof settings are explicit. `--draft` names the tactics file; omit the enclosing `by`.
`--bytes` selects 1024–16384 UTF-8 response bytes, rather than model tokens.
If a complete report does not fit, fr refuses instead of removing goals or assumptions.
`--timeout-seconds` selects 1–60 shared seconds for dependency preparation and the Lean request.

A state report is an inspection, not proof acceptance. `closed-at-position` means only the
selected branch has no remaining goals there. A second branch may still be unfinished.
`proof check` checks the entire draft without changing source. Exit 0 with `passed: true`
means accepted. Exit 1 with `passed: false` reports a rejected or unfinished proof.
`proof save` checks the entire draft and writes an accepted proof in one call.
Its `transaction` identifies the saved edit for `history patch`; `already-present` needs no repeat save.
Check the owning Lean package after saving all proofs, then export the patch.
See the [worked interactive proof](docs/first-lean-proof.md#inspect-your-progress-after-each-step).

### `fr author`

For a wrong implementation, prepare a body edit and review its resulting source diff.

```sh
fr author guide

fr author semantic-schema [body|type|statement|expression|template|binary-operator|unary-operator|record]

fr author semantic-schema statement --kind return

fr author validate-semantic --from /tmp/change.json [--canonical]

fr author plan-semantic-intent --body /tmp/body.json --operation set-int --from 1 --to 7 [--canonical]

fr author edit-body-scalar '<HANDLE>' --operation set-int --from 1 --to 7

fr author edit-body-disclosed '<HANDLE>' --edit 'frde1:<DIGEST>' --to 7

fr author replace-body '<HANDLE>' --from /tmp/body.txt

fr author replace-body '<HANDLE>' --from /tmp/body.txt --save-plan --plan-basis '<PLAN_BASIS>'

fr history apply '<TX>' --write --no-diff --context-basis '<TRANSACTION_CONTEXT_BASIS>'
```

`author guide` emits the bounded `fr-author-guide-1` JSON contract without scanning a
project. It names every batch operation and required field, size limits, required conditions after the edit and
the exact preview/save/apply/patch/undo/redo command sequence. This is a discovery surface;
the individual preview and transition reports remain the evidence for a specific change.

`author semantic-schema` exposes the `fr-semantic-catalog-1` index without scanning a project.
Request one section or one `--kind` to bound contract context. A variant report includes its exact
JSON value shape, author admission and Python SDK constructor.
`author validate-semantic` reads one input of at most 64 KiB and rejects unknown structures or records containing source text.
It enforces statement and node limits, then returns the normalized record's SHA-256 fingerprint.
`--canonical` also returns the normalized payload.

`author plan-semantic-intent` selects exactly one matching scalar from a complete semantic body and
returns a checked `fr-semantic-edit-plan-1` report containing the generated
`fr-semantic-intent-1`. `author edit-body-scalar` performs the same selection against a current
function handle and uses the normal preview, plan-basis, write and history lifecycle. Both commands
refuse zero or multiple matches, invalid scalar encodings and no-ops.

`author edit-body-disclosed` consumes one opaque scalar capability returned beside a progressively
revealed semantic value. The ID binds the current revision, full handle, canonical body, exact
scalar pointer, operation, current value and typed role locator. Equal values at different positions
therefore remain distinguishable. The command accepts only a full handle and an exact lowercase
SHA-256-shaped `frde1:` ID; stale, unknown, ambiguous, malformed and unchanged requests refuse
before mutation. Small values and the generated intent appear in the receipt. Large values remain
tagged commitments so preview does not repeat hidden content. See
[disclosure-bound editing](docs/disclosed-editing.md).

Replace a Rust, Go, Java, Python, JavaScript, TypeScript or TSX function body while preserving surrounding bytes, including its signature, decorators and attributes.
Named declarations and methods are supported, alongside TypeScript/TSX variable or class-field function initializers.
Initializers can contain parentheses, `as`, `satisfies`, postfix `!` and TypeScript angle-bracket assertions around the function.
Arrow targets accept a complete block or expression and can move between those forms. Other function forms require blocks.
Calls, conditionals and comma expressions around a function initializer remain unsupported.
Go supports named functions, `init` declarations and receiver methods; interface specifications and variables containing function literals refuse.
Java supports methods, constructors and default interface methods with bodies. Abstract and bodyless interface methods refuse.
Python supports synchronous and asynchronous functions, decorated framework handlers and methods.
Its fragment is a relative suite without the enclosing `def`. The command preserves nested indentation when it splices the suite into its destination.
Use a current project handle; this command accepts structural identities directly.
The input is a regular UTF-8 (the text encoding used to count source bytes) file containing one complete body, at most 64 KiB. The old body must also fit 64 KiB.
Both original and resulting files must parse without errors. Types, imports, callers and behavior require separate checks.
Both output modes return bounded JSON. The diff defaults to 4096 bytes and reports omitted bytes when clipped.
`--save-plan` records the exact replacement for later application; `--write` records and applies it immediately.
An untruncated preview returns `plan_context_basis`. Supplying it through `--plan-basis`
on the repeated save or write omits unchanged plan fields and refuses changed source,
fragments, options or report contents before persistence.
History provides undo/redo, recovery and patch export. A no-op produces no record.
See [body authoring](docs/body-authoring.md) for supported targets, input rules and review limits.

`fr author replace-declaration HANDLE --from FILE` replaces a complete Rust function with the same name.
It can change the signature and body, retaining outer attributes and surrounding source.
Supply exactly one function without outer attributes or trailing comments; both complete declarations must fit 64 KiB.
Callers and imports need separate changes and checks. The same preview, saved-plan and history flags apply.

`fr author insert-declaration HANDLE --from FILE` adds one Rust function, preserving every existing file byte.
Use a Rust file, inline module or trait handle. To select an exact `impl` or a trait through one of its members, use a direct method handle from that body.
The fragment is a function, optionally preceded by `///` or `/** ... */` documentation, at most 64 KiB total. Trait insertion also accepts one bodyless function signature.
Files append at EOF; braced containers insert before the closing brace, retaining its existing indentation when it occupies a separate line.
The trimmed fragment stays verbatim without automatic indentation. External `mod name;`, free-function, nested-function and empty-impl targets refuse.
Other outer attributes and surrounding comments refuse. The signature excludes leading documentation; a separate field reports its span, size and fingerprint.
The report accounts separately for LF or CRLF separators; container reports identify the original body span and whether it is a module, impl or trait.
Direct duplicate item names and pending outer documentation or attributes in the selected container refuse.
Imports, macro expansion and full name resolution remain unchecked. Saved plans, undo/redo and patches use source history.

`fr author batch --from MANIFEST` combines 1 through 32 disjoint authoring operations into one preview and source-history transaction.
The JSON manifest contains `operations` entries with `op` and `handle`; fragment operations also require `from`.
`edit-body-scalar` uses `scalar: {operation,from,to}`. `edit-body-disclosed` uses
`disclosed: {edit,to}` and requires the full handle paired with that capability.
An optional shared `revision` permits short IDs.
An `organize-imports` entry uses a file handle and omits `from`. It removes and sorts imports through the existing conservative import planner.
Operations use the original revision and existing language restrictions. Relative fragment paths resolve from the workspace root.
Optional `postconditions` can require exact `files-changed`, `edits`, `changed-operations` and normalized `paths-changed` outcomes.
Every declared postcondition appears with expected, actual and held values. A mismatch refuses before history or source changes.
The manifest and each fragment must fit 64 KiB. Unknown fields, overlapping selections and shared insertion boundaries refuse.
Use `--save-plan` or `--write`; the combined diff shares one `--diff-bytes` budget.
The `fr-author-batch-1` report shares coverage once and gives original spans, sizes, hashes and signatures per step.
Apply, undo/redo and patch export use one transaction ID. See [coordinated batches](docs/body-authoring.md#coordinated-authoring-batches) for the manifest and limits.

### `fr task-change`

Prepare related edits, required checks and patch delivery as one reviewed task.

```sh
fr task-change --from .fr/task-change.json
fr task-change --from .fr/task-change.json --write --basis 'frtc1:<DIGEST>'
```

This command joins project queries, exact authoring targets, concrete fragments, required conditions after the edit,
declared checks, reversal and patch delivery under one reviewed basis. Its manifest uses this shape:

```json
{
  "schema": "fr-task-change-1",
  "requests": [
    {"id": "target", "arguments": ["find", "render", "--signature", "--source", "--bytes", "2048"]}
  ],
  "targets": [
    {"id": "render-body", "handle": {"request": "target", "pointer": "/rows/0/0"},
     "op": "replace-body", "from": ".fr/render.fragment"}
  ],
  "postconditions": {"files-changed": 1, "edits": 1, "changed-operations": 1,
                     "paths-changed": ["src/lib.rs"]},
  "checks": ["unit"],
  "delivery": {"exercise-reversal": true, "patch": "artifacts/change.patch",
               "check-original": true, "compact-success": true,
               "check-output-bytes": 2048}
}
```

The query, target and fragment rules match `project task` and `author batch`. Fragment operations
require one file path in `from` or complete UTF-8 text in `fragment`. The manifest and each fragment
remain bounded to 64 KiB. `requests` may be empty when every target uses a full
revision-bound handle retained from earlier discovery. `edit-body-scalar` requires `scalar`; `edit-body-disclosed` requires `disclosed`;
`organize-imports` forbids all three inputs. The command requires at least one declared check and
one real source change. The manifest and each fragment can contain at most 65,536 bytes.

Preview writes no source, history, check output or patch. It resolves every reference from one
verified snapshot, validates fragments, reparses the combined result and enforces all required conditions after the edit.
Its report contains the complete diff, exact selected checks, planned workflow stages and an
`frtc1:` `task_change_basis`. A clipped diff refuses because it cannot support complete review.

Write requires the exact complete basis. The command recomputes the project, manifest, fragments,
diff, checks and patch destination before recording one planned transaction. It then uses the
existing verified workflow to apply, check, optionally reverse and recheck, and deliver the patch.
Any input drift changes the basis and refuses before history or source mutation. A failed check
retains the workflow's structured current state and withholds the patch.

`delivery.check-original` runs the selected checks while the transaction is still planned, before
apply. `delivery.compact-success` keeps check names, outcomes, source stability and durable receipt
identity while omitting empty successful stream envelopes. Failed checks always keep bounded
diagnostics. Together with `exercise-reversal`, one reviewed write checks original, applied,
restored and reapplied states in order.

The write report omits reviewed task and author fields and names them in
`reviewed_context_omitted`. It retains the task-change basis, transaction identity, reuse status and
complete workflow stage outcomes. The preview and compact write report together describe the full
execution.

## Crossing languages

### `fr translate`

Preview a small function in another language and inspect every part the tool cannot translate.

```
fr translate <FILE> [LANGUAGE] [--write] [--out <PATH>] [--force]
```

Rewrite a file as another language, beside the original. With no language named,
lists what this file could become and why each is possible.

Two different promises share this command.

- Where one grammar contains another, the result is the same bytes under the
  target's extension, checked by the target's parser. A `.ts` becomes a `.tsx`,
  a CSS file becomes SCSS, a YAML manifest becomes a Helm template.
- Between programming languages, the result is a draft. Signatures carry with
  their types where the source gave them. The output marks every construct without
  a counterpart, and the report counts it. The intermediary language
  this goes through is documented in [IR.md](IR.md).

A Python `range` loop with plain bounds becomes a counted loop. So does a TypeScript loop that steps by one.
A power of an `int` parameter by a literal from 1 to 16 becomes multiplication.
A Python power of numbers or typed number parameters otherwise uses the target's own power arithmetic.
The report counts each such power in `computed_differently` and does not call that result complete.
A float power can differ in its last digit, and a negative whole power does not carry. Other powers stay untranslated.
Languages write a printed float differently: Python prints `3.0` where Go prints `3`.
A translation prints such a float through a helper that keeps the source's form.
That holds from Python, TypeScript, Go and Java into Python, TypeScript, Go and Rust.
Elsewhere the report counts the print in `printed_differently` and does not call that result complete.
A printed list of numbers or truth values from Python or Go keeps the source's form too. So does a Go list of text.
The report counts any other printed list, set, map or tuple in `printed_differently`.
TypeScript and Rust targets reformat only arguments of a known type.
A printed truth value keeps the source's word, and so does a float or truth value written into text.
From Python, many everyday forms translate exactly into TypeScript, Go and Rust.
A `range` with a literal step becomes a stepped loop, and `0 < n <= 10` becomes two comparisons.
`sum`, `min`, `max`, `abs`, `sorted`, `sort` and `reverse` use the target's own spelling for a list of numbers.
Words sort by code point in every target.
A literal index from the end of a named list counts back from its length.
A slice of a named list or text clamps its bounds the way Python does, and it copies.
A list, text or number used as a condition becomes an explicit test against empty or zero.
`a or b` and `a and b` over two numbers or two texts choose a value the way Python does.
Text times a literal count repeats the text, and a one-item list times a count fills a list.
Two lists joined with `+` make a new list, and `==` between lists compares their content.
One letter out of text, and a loop over text, count letters where Go and Rust count bytes.
`round` with one argument rounds a half to the even neighbour.
`//` and `%` over floats round the way Python does.
`print` with a literal `sep` or `end` writes that separator and ending.
A map lookup with a default and a key test work in Rust too.
From Java, a printed list of numbers keeps Java's form, and text methods cross into TypeScript.

Some forms run differently in the target even when every construct has a counterpart.
From Python, TypeScript, Go and Java into Python, TypeScript, Go and Rust, the report counts them in `unchecked_forms`.
A note names each one: a call the file does not declare, a list under two names, a condition that is not a truth value.
The command still writes the file, and its header says that it may behave differently from its source.
A whole number that outgrows the target's range at run time stays unreported.

`--out` chooses the destination and `--force` overwrites. The original always
stays: nobody can read a deleted input back out of the diff.

### `fr migrate`

Preview a supported framework change, then test the resulting route or application.

```sh
fr migrate feature <FEATURE-ID> --to fastapi --out service/routes/telemetry.py \
  --register-with service/main.py::app --dependency-manifest service/pyproject.toml \
  --dependency-requirement 'fastapi>=0.115,<1' --check migration --cutover --save-plan

fr migrate feature <FEATURE-ID> --to nextjs --out web/app
```

Plan one route-centered migration from a revision-bound `fr project features` ID.
`fr migrate application --ir FILE --to ADAPTER --out DIRECTORY` authors or converts
bounded JSON HTTP behavior. `FILE` may contain a route bundle, application model, or
complete `project application` report. Its bounded IR has Next.js, FastAPI, Express
and Go HTTP readers and writers for literal JSON responses and path bindings.
Use `--project TARGET` instead of `--ir FILE` to normalize and preview within one
snapshot. FastAPI accepts explicit registration and PEP 621 dependency options;
Express accepts explicit TypeScript app/router registration and npm dependencies. Go accepts an
explicit package-level ServeMux and generates a mount file using its captured module path.
Recognized Next.js App Router placement supplies checked integration evidence.
The same command converts one selected static intrinsic JSX component between React
and Next.js; dynamic rendering remains an explicit manual boundary.
When the guide selects this planner, it advertises an `application-migration`
`fr-intent-action-2` operation. An agent can preview and execute the same plan from
the selected handle without carrying source text.
With `--project`, `--cutover` can remove one recognized whole-file source feature
after connected integration and external-reference checks. Mixed application files
refuse. `project application` includes the complete adapter-pair/feature capability
matrix and a reason for every unsupported cell.
`fr project application` and `project disclose HANDLE --view application` expose the
application hierarchy. See [the application IR contract](docs/application-ir.md) for
schemas, SDK constructors, manual integration and formal/runtime evidence boundaries.
The current subset supports Next.js App Router to FastAPI and FastAPI to Next.js when every selected method shares one source file.
A FastAPI destination names one `.py` file. A Next.js destination names an `app` directory, beneath which the command creates route files.

The command compares the semantic endpoint set with the translator output and refuses any difference.
Its report groups facts and work into `automatic`, `agent-decision` and `unsupported` classes.
The source remains present while the caller validates runtime behavior and reviews cutover.
For a FastAPI destination, `--register-with PATH::APP_SYMBOL` can import and mount the generated router in one recognized application file as part of the same transaction.
The command refuses an unknown binding, invalid module path or direct endpoint conflict.
`--dependency-manifest PATH` selects one PEP 621 `pyproject.toml` that owns the FastAPI destination.
Repeat `--dependency-requirement SPEC` for every missing generated runtime import.
The command preserves existing strings and refuses missing, duplicate, extra, malformed or unowned requirements.
It reparses TOML before the manifest joins the transaction. Package-manager resolution and requirement semantics remain unchecked.
Repeat `--check NAME` to bind declared project checks and their configuration digest to the transaction.
`checks --record-for` then refuses a different configuration or selected name set before executing project code.
Without this option, check selection remains an explicit decision and any valid declared selection can produce evidence.
Composition through other included routers remains a reviewed decision.
`--cutover` removes the source route in the migration transaction when registration is automatic and no resolved external source reference exists.
The flag records explicit cutover intent; it does not claim that project checks passed.
Use `--save-plan` to review the deletion, apply it through history, run declared checks with `--record-for <TX>` and undo the transaction if they fail.

Preview is the default. `--save-plan` records the transaction without applying it, while `--write` records and applies it.
`fr history patch`, `apply`, `undo` and `redo` then use the same checked transaction.
`--diff-bytes` bounds the report diff from zero through 65,536 bytes.
See [the feature migration contract](docs/feature-migration.md) for the modeled and fixture-tested boundaries.

### `fr openapi`

Start from a declared API description when generating a supported service skeleton.

```
fr openapi [--out <PATH>] [--yaml]
```

Derive an OpenAPI document from a route tree. Reads a Next.js `app/api`
directory, a FastAPI router, and Express, Flask, axum, gin and Spring beside
them. Paths, methods and path parameters are exact. Anything the source left
undeclared stays undeclared here, rather than invented.

For FastAPI, the document also lists the query, header and cookie parameters of each handler.
It adds what each dependency reads: `Depends(…)` in a signature, and `dependencies=[…]` on a route,
a router, a mount or the app. A model parameter becomes the request body, with its fields.
It applies every prefix on `APIRouter(prefix=…)` and `include_router(…, prefix=…)`, through nested
routers too. A prefix or path may be text, or text built from constants with `+` or an f-string.
So may the text a function returns, when a `return` is all the function holds.
A prefix read at run time gets a note, and its routes appear without it.
`add_api_route` with a named handler counts as a route.
Form fields and uploaded files become the request body too, as a form or as a multipart form.
A model marked `Form()` sends its fields as the form.
A loop over a written list of paths or handlers adds one route for each item.
A loop over anything the program computes gets a note, and its routes are missing.

## Housekeeping

### `fr project`

Find functions, inspect selected code and callers, or ask a supported Python trace question.

```sh
fr project map
fr project batch --from project-queries.json --report-bytes 65536
fr project explore parse --contains
fr project explore parse --mode behavior --target '<HANDLE>'
fr project disclose '<HANDLE>' --token-limit 4096
fr project disclose '<HANDLE>' --view evidence --depth 3 --token-limit 4096
fr project disclose '<HANDLE>' --view evidence --proofs --profile expanded --token-limit 16384
fr project disclose '<PROJECT_HANDLE>' --view project --profile expanded --token-limit 16384
fr project batch --from agent-queries.json --profile compact
fr project map src --depth 4 --limit 80
fr project map src/app.py --fields id,parent,kind,name,signature
fr project map --cursor '<NEXT>'
fr project select parse render validate --signature --source --bytes 2048
fr project select '<HANDLE>' '<HANDLE>' --source --bytes 2048
fr project show '<ID>' --revision '<REVISION>'
fr project show '<HANDLE>' --source --bytes 2048
fr project show '<HANDLE>' --source --offset 2048 --bytes 2048
fr project show '<HANDLE>' --relations --limit 40
fr project calls src --direction outgoing --limit 40
fr project calls '<HANDLE>' --direction incoming
fr project calls --cursor '<NEXT>'
fr project implementations '<ID>' --revision '<REVISION>'
fr project routes src --limit 40
fr project routes '<FILE_HANDLE>' --cursor '<NEXT>'
fr project technologies . --limit 40 --evidence-limit 4
fr project technologies '<DIRECTORY_HANDLE>' --cursor '<NEXT>'
fr project styles web --limit 40
fr project styles '<DIRECTORY_HANDLE>' --cursor '<NEXT>'
fr project diagrams docs --limit 40
fr project diagrams '<FILE_HANDLE>' --cursor '<NEXT>'
fr author edit-surface 'frse1:<DIGEST>' --to replacement
fr project contracts src --limit 40
fr project contracts '<FILE_HANDLE>' --cursor '<NEXT>'
fr project features src --limit 40
fr project features --feature '<FEATURE_ID>' --limit 40
fr project configuration deploy --limit 40
fr project configuration src/settings.py
fr project configuration --cursor '<NEXT>'
fr project tests
fr project tests src/service.py --depth 3 --limit 40
fr project tests '<ID>' --revision '<REVISION>' --depth 5
fr project packages --limit 40
fr project dependencies --manifest Cargo.toml --limit 40
fr project dependencies --cursor '<NEXT>'
fr project resolutions --manifest Cargo.toml --limit 40
fr project resolutions --lockfile Cargo.lock --limit 40
fr project package-features --manifest Cargo.toml --activate api,serde --limit 40
fr project package-features --manifest Cargo.toml --no-default-features
fr project verify-artifact --lockfile Cargo.lock --name serde --version 1.0.228 --artifact serde.crate
fr project verify-artifact --lockfile go.sum --name example.test/mod --version v1.2.3 --artifact module-dir --go-prefix example.test/mod@v1.2.3
fr project links --manifest Cargo.toml --limit 40
fr project links --cursor '<NEXT>'
fr project workspaces --limit 40
fr project workspaces --manifest crates/core/Cargo.toml
fr project gaps --limit 40
```

`fr project` prints labelled results for people. Add `--json` for compact `fr-project-1` reports.
The fields below describe those JSON reports.
Maps describe directories, indexed files and lexical symbol containment.
They do not classify packages, frameworks or architectural layers.
Variables and parameters stay hidden unless `--locals` selects them.
Named functions inside another function remain visible.

Map responses contain `columns` and corresponding `rows` arrays.
Default columns are `id,parent,kind,name,line,children`.
Other fields are `handle,path,depth,language,exported,signature,qualifier`.
IDs and map parent IDs use hexadecimal strings within the response's revision.
Use a short ID with `--revision`, or join `handle_prefix` and the ID to obtain a full handle.
`--fields handle,...` emits full handles directly.
`map` accepts a path, a full handle, or a short ID with its revision.
A scoped map treats its selected node as the root; its parent cell is null.
Other parents can refer to rows on earlier pages. `children` counts all direct indexed children, including hidden locals.

`--depth` defaults to 3 and accepts 0 through 64. Limits accept 1 through 500 rows.
Maps default to 80 rows; other pages default to 40.
`page` states the total, returned count, earlier count, remaining count and next cursor.
`omitted` counts nodes hidden by depth and local-symbol filtering.
Reuse the same query and fields with a cursor. The page size may change.
Changed source, manifest content, inventory, scan options or query scope invalidates the corresponding handle or cursor.
A short ID without its revision cannot identify a symbol for `show`.

`package-features` computes Cargo's captured manifest feature closure. It includes implicit optional
dependency features, `dep:name`, `name/feature`, `name?/feature`, dependency-declared features,
cycles and default-feature selection. Rows distinguish local features from dependency requests and
retain counts when member lists exceed sixteen entries. Target predicates, resolver-version effects,
build scripts, version selection and compilation remain outside this static activation report.

`verify-artifact` hashes at most 512 MiB of caller-selected bytes. Cargo and Python hexadecimal
SHA-256 checksums and npm SRI SHA-256/384/512 values use regular files. Go `h1` checksums use the
Go tree-hash algorithm over an extracted directory. `--go-prefix` supplies its canonical logical
root. Lock entries ending in `/go.mod` select only that file. Reports distinguish absent lock entries,
missing checksums, unsupported algorithms, mismatches and verified content. They never return file
contents. A verified result proves equality with captured lock metadata; it does not authenticate
the repository or lockfile author.

`technologies` always states all thirteen web-stack surfaces, including surfaces absent from the
selected scope. Detected rows contain no source text. Each evidence row carries its path, basis,
content address and exact map or show action. `--evidence-limit` defaults to four and accepts one
through thirty-two rows per surface. Its value participates in cursor identity.

`styles` reports CSS class definitions and direct literal `class` or `className` tokens in HTML,
JSX and TSX. A unique name match resolves to its definition ID. A literal without a captured CSS
definition becomes a Tailwind candidate only beneath a package that declares Tailwind CSS.
Computed attributes and per-attribute token overflow are explicit gaps. The report does not claim
cascade, specificity, generated utility or runtime output semantics.

`diagrams` preserves Markdown documents and ATX heading hierarchy, then nests each Mermaid fence,
node and edge beneath it. It recognizes common Mermaid diagram headers and bounded node/edge
operators without returning labels or message text. Unknown kinds, unclosed fences, unmodeled lines
and per-diagram overflow remain explicit gaps. It does not execute Mermaid or validate rendering.

Editable `styles` and `diagrams` rows carry an opaque `fr-surface-edit-1` capability.
`author edit-surface` changes one simple CSS definition or one direct HTML/JSX/TSX class token.
It can also change an ATX Markdown heading or every captured occurrence of one Mermaid node inside a single fence. The
capability binds the revision, kind, path, exact spans, current value and local scope. Invalid
tokens, stale IDs, no-ops and Mermaid name collisions refuse before persistence. Preview, reviewed
write, undo, redo and Git patch export use the normal source-history lifecycle. See
[cross-stack surfaces](docs/cross-stack-surfaces.md#exact-surface-edits).

`show` returns a bounded signature and node metadata before any source body.
Its `position` gives the name’s 1-based line and column for existing refactoring targets.
Its `span` gives the definition’s absolute byte range in the file.
A `syntax-header` is the source prefix before a grammar-recognized body.
A `name-only` result means the reader could not recover that header.
Headers can contain defaults and attributes; they do not establish a complete semantic contract.
Qualifiers report the index's owner name separately from lexical containment.
Names cap at 160 UTF-8 bytes; paths and signatures cap at 512.
A clipped cell becomes `{text, omitted_bytes}` instead of a string.

`--source` adds up to 2048 bytes by default and accepts budgets from 4 through 65536.
Offsets count bytes from the selected symbol or file's start and must land on UTF-8 boundaries.
The response includes the absolute source byte range and `next_offset`; use that value for the next page.
The final UTF-8 character may leave a page smaller than its budget.
A directory has no source slice or reference page.

`--relations` pages file imports and incoming/outgoing indexed references.
Each reference retains its kind, confidence and resolved target handle, or null when unresolved.
Outgoing references include nested source spans. Import records describe the containing file.
This view does not include call-graph dispatch expansion, route contracts or inferred architecture.
`coverage` reports indexed files, skipped files, unsupported files, syntax gaps and unresolved references.
`gaps` pages the corresponding diagnostics; unsupported extensions appear as counts.
Ignore rules and size limits bound discovery. Hidden files follow `--no-ignore`.
The workspace still requires indexing; output limits do not limit analysis to the returned nodes.

`project explore` is the server-bounded agent discovery route. Names mode is the default. It returns
only declaration identity, kind, path and line, with no source or signature. Terms accept 1 through
160 UTF-8 bytes. Exact matching is the
default; `--contains` performs a case-sensitive literal substring match. Compact mode admits twelve
name rows. Every row contains an exact `next.arguments` array that selects its full revision-bound
handle in behavior mode. Page truncation returns the exact cursor continuation.

Behavior mode requires `--target` with a handle returned by the same names query. It returns the
bounded declaration source and direct incoming and outgoing indexed relationships. Compact mode
admits eight relationship rows, 2,048 source bytes and a 16,384-byte report. Source and relationship
truncation each return an exact argument-array continuation. `--profile expanded` is an explicit,
reported mode change with ceilings of thirty name rows, twenty relationships, 4,096 source bytes and
32,768 report bytes. The command rejects stale handles, targets outside `--in`, declarations that do
not match the original term and options belonging to another mode.

Both responses report the selected profile and `enforcement: server`. Callers should execute the
returned argument arrays under the same root instead of reconstructing wider queries. Direct
relationships avoid building the complete call graph; use `project calls` only when dispatch
expansion or caller/callee graph analysis is required.

`project disclose` starts from one full declaration handle and returns two Merkle-committed holes:
the complete semantic IR without source text and the exact declaration source. It does not return either
payload initially. `semantic_shortcuts` lists bounded named/kinded nodes and their authorable scalar
descendant counts from the committed model. An agent can jump directly to a likely declaration,
body pattern or expression. Run a shortcut or
hole's exact `reveal.arguments` to expose one semantic level or a bounded
source fragment. Composite semantic children remain holes with their own exact actions. Large child
sets and strings return a cursor-bound continuation; source pages return the next source hole.

`--token-limit` applies to the complete compact JSON line, including its trailing newline. The
reported `used_upper_bound` counts serialized UTF-8 bytes. This is a conservative model-token upper
bound for byte-fallback tokenizers, not an exact count for one model vocabulary. Compact disclosure
accepts 1,024 through 4,096; `--profile expanded` explicitly raises the ceiling to 16,384. Returned
actions bind the profile, limit, target, revision and cursor. Stale or reconstructed actions refuse.
The semantic tree and exact source have separate roots under one combined commitment, so an
agent can stay without source text until source is necessary. See
[the progressive disclosure protocol](docs/progressive-disclosure.md) for verification details.
`--view evidence` uses the same bounded traversal for code-map hierarchy, callers and callees,
impact candidates, and local value origins and uses. Each subtree has a stable `object_digest`
suited to local or remote object-storage keys. Ordinary agent responses omit inclusion paths;
`--proofs` adds them for evaluators and cache audits and may require the expanded limit.
`--view project` accepts a full directory, file or declaration handle. It commits four structured
domains: technologies, applications, styles and documents/diagrams. A declaration scopes those
domains to its containing file. The initial catalog always names all four; exact shortcut and root
actions progressively reveal their versioned flat-report objects. Source stays behind handles held
by individual facts rather than becoming part of this project-wide frontier.
Authorable revealed scalars include an opaque exact-edit capability and preview action; see
[disclosure-bound editing](docs/disclosed-editing.md).
Inside `project batch`, the disclosure bound retains its standalone meaning. The batch profile and
`--report-bytes` separately bound the combined nested reports.

`project batch` runs 1 through 16 existing read-only project subcommands against one constructed
and finally verified snapshot. Its input is a UTF-8 JSON file of at most 64 KiB, or `-` for standard
input:

```json
{
  "schema": "fr-project-batch-1",
  "requests": [
    {"id": "structure", "arguments": ["map", "src", "--depth", "2", "--limit", "12"]},
    {"id": "symbols", "arguments": ["select", "parse", "render", "--signature", "--source", "--bytes", "2048"]},
    {"id": "implementation", "arguments": ["show", {"request": "symbols", "pointer": "/rows/0/1"}, "--source", "--bytes", "4096"]},
    {"id": "packages", "arguments": ["packages", "--limit", "12"]},
    {"id": "dependencies", "arguments": ["dependencies", "--limit", "24"]}
  ]
}
```

Each `arguments` array starts with the subcommand name and uses its ordinary options. A copied exact
continuation from another project command can instead begin with `project`. Global CLI options
do not belong there, and a batch cannot contain another batch or task. Request IDs are unique,
bounded ASCII identifiers. The manifest limits each request to 64 arguments and 4096 argument bytes,
with 16384 argument bytes across the batch. `manifest_basis` hashes the normalized versioned input.
`resolution_basis` additionally hashes the project revision and ordered IDs with resolved arguments.

An argument can instead be `{"request":"ID","pointer":"/JSON/pointer"}`. It resolves one string
from an earlier nested report using RFC 6901 JSON Pointer syntax. References cannot point forward,
at the current request, across batch invocations, or at a non-string value. Pointers start at the
nested report root, so `/rows/0/0` is valid and `/report/rows/0/0` is not. The resolved request keeps
the 4096-byte argument limit. In the example, `select` places the handle in column 1 because column 0 identifies the
selector. A `find` report places its handle in column 0. References can consume an earlier report
even when the output budget omits it. The shared revision and final verification still cover that
referenced report.

The outer report contains the common `schema`, `revision`, `handle_prefix`, `coverage` and
`context_basis`. Each returned request omits those fields from its nested `report`. Copy them from
the outer object to reconstruct the standalone response exactly. The nested report keeps its normal
query, cursors, omissions, scope and uncertainty. `--report-bytes` defaults to 65536 and accepts 256
through 1048576 bytes. It counts serialized nested reports. If a report does not fit, the command
returns `status: "omitted-report-budget"` and `required_report_bytes`; later smaller reports may still fit.
Common context and bounded request metadata are outside that payload budget. The command never clips
a nested report. Any invalid request or query failure refuses the whole batch before output.

`--profile compact` turns the batch into a task-scoped agent discovery surface. It admits at most
eight `explore` requests, caps their shared nested-report budget at 16,384 bytes and refuses expanded
requests. `--profile expanded` admits at most sixteen `explore` requests and caps the shared budget
at 32,768 bytes. The outer `agent_profile` records the enforced limits. Profiled manifest identities
use `frpqb2:` and bind the profile. A later behavior request can consume `/rows/0/handle` from an
earlier names response. The process reuses one constructed project and one final source verification.

`project task` prepares the bounded evidence and transition contract for one high-level change. It
uses the query and report limits from `project batch`. It then resolves 1 through 16 authoring
targets from full literal handles or string references into returned query reports:

```json
{
  "schema": "fr-project-task-1",
  "requests": [
    {"id": "target", "arguments": ["find", "render", "--signature", "--source", "--bytes", "2048"]},
    {"id": "callers", "arguments": ["calls", {"request": "target", "pointer": "/rows/0/0"}, "--direction", "incoming"]}
  ],
  "targets": [
    {"id": "render-body", "handle": {"request": "target", "pointer": "/rows/0/0"}, "op": "replace-body"}
  ],
  "checks": ["unit"],
  "delivery": {"exercise-reversal": true, "patch": "artifacts/change.patch"}
}
```

Target IDs are unique bounded ASCII identifiers. Target operations are `replace-body`,
`replace-body-semantic`, `edit-body-semantic`, `edit-body-intent`, `edit-body-scalar`,
`edit-body-disclosed`, `replace-declaration`, `insert-declaration` and `organize-imports`.
Scalar operations carry their corresponding `scalar` or `disclosed` object. A target reference names any
query in the manifest and uses a 1 through 512 byte JSON pointer. Unlike query-to-query references,
the referenced query report must fit the output budget because the task contract exposes the
evidence from which it selected the handle. Literal targets must be full handles from the current
revision. Files and declarations are accepted; directories and locals outside the requested
authoring scope refuse.

The response retains the ordinary batch `requests` and common context. `task_basis`
binds the complete input. `task_resolution_basis` additionally binds the project revision, resolved
query arguments, exact target handles, operations and check names. Each target reports path,
language, kind and `eligibility: target-supported`. This is a conservative target-level decision;
`syntax_preflighted` remains false. A real `author batch` preview is still authoritative for the
fragment grammar, exact syntax-tree shape, overlaps and no-op detection.

`checks` selects existing names from `.fr/checks.json` without executing them. It returns their
complete configuration basis, coverage and compact `checks --run` arguments. Duplicate or unknown
names refuse. `delivery` requires at least one selected check. Its optional patch path accepts only
normal relative components and cannot enter `.git` or `.fr-history`. Workflow preflight later checks
the live destination and parent directories.

`author_manifest_template` contains the resolved handles and explicit `<FRAGMENT:TARGET_ID>` values.
`workflow_manifest_template` carries the selected checks and delivery choices with explicit
transaction placeholders. These are templates rather than accepted manifests. Replace every
angle-bracketed value and write the resulting JSON. Then use `next` to preview and save the author
batch, preview the workflow, and execute it under the reviewed workflow basis. The task command
only reads the project, and final project verification still precedes its output.

`calls` and `implementations` accept a directory, file, full handle or short ID with `--revision`.
Both default to the workspace root and 40 rows, with limits from 1 through 500.
Endpoints contain bounded names, qualifiers, paths, kinds, lines and handles for subsequent inspection.
They omit source bodies. Nested definitions participate in the selected scope.

`calls --direction outgoing` selects call sites within the scope; `incoming` selects callee definitions within it.
The default `both` combines these selections. A call within both appears once with `scope_relation: internal`.
Call rows preserve the graph's confidence and origin, including dispatch and function-value candidates.
`status: indexed-target` means the index supplied a target; its confidence still governs uncertainty.
Dispatch rows have `status: dispatch-candidate` and `dispatch_candidate: true`.
Unresolved sites have a null callee and appear only in outgoing or combined queries.
A site can have both unresolved and candidate rows. Indexed file-scope calls have a null caller and `caller_scope: file`.
Site offsets count absolute file bytes; line and column are 1-based.

`implementations` selects declarations within the scope and pages their hierarchy candidates.
Each row links a declaration to an implementation with `basis: hierarchy-analysis` and `status: candidate`.
Its `confidence` is null because the analyzer supplies no per-implementation confidence or runtime guarantee.
An empty result does not establish that no implementation exists.

Both queries include workspace-wide `analysis-gap` and `coverage-gap` rows in their paged items.
The `analysis` object gives workspace totals and unsupported-language counts, including missing hierarchy support.
These queries build the workspace hierarchy, and `calls` also builds its call graph.
Page limits bound output, not analysis work. Relationships themselves are not formally verified.
Cursors bind the selection, direction, revision and resulting rows; the page size may change.
The final source and inventory checks also apply before emitting a relationship page.

`routes` pages route declaration patterns in a directory or file, including a file handle or short ID with `--revision`.
It defaults to the workspace root and 40 rows; limits accept 1 through 500.
Symbol handles require selecting their containing file instead.
Each `route` row carries a method, normalized URL, declaration line, file handle and `framework_candidate`.
The readers recognize Express, Flask, Axum, Gin and Spring patterns, plus Next.js App Router and FastAPI subsets.
They do not verify framework identity or runtime reachability.
A Flask-style decorator without sufficient FastAPI evidence can still produce a `flask` candidate.
Methods and URLs describe the reader's interpretation, with `status: candidate` and null confidence.

For the five pattern readers, the handler summary counts callable declarations with the reader's name in the same file.
Its status is `unnamed`, `unresolved`, `candidate` or `ambiguous`.
Separate `route-handler` rows carry candidate handles with `confidence: name-only` and `basis: same-file-name`.
The route row's `id` joins these rows within the revision; it is not a handle for `show`.
Candidate rows can appear on another page. No handler body or unbounded candidate array accompanies a route.
URLs and paths cap at 512 UTF-8 bytes; handler names cap at 160, with explicit omitted-byte counts.

The `nextjs-app` reader recognizes `route.ts` and `route.js` beneath `app` or `src/app` at the selected project root or supported nested packages.
Top-level named function exports identify GET, POST, PUT, PATCH, DELETE, HEAD and OPTIONS candidates.
It preserves static segments, including `/api`, removes route groups and spells `[petId]` as `{petId}` without changing the parameter name.
Static segments accept letters, digits, hyphens, underscores, dots and tildes; names beginning with an underscore produce a private-directory gap.
Handler rows use `basis: declaration-span` and null confidence; names elsewhere in the file cannot supply these matches.
The reader preserves duplicate HTTP exports as separate declaration candidates and adds a diagnostic.
It does not infer implicit methods. These conventions follow the [Next.js route reference](https://nextjs.org/docs/app/api-reference/file-conventions/route).

Terminal `[...parts]` and `[[...parts]]` segments also supply route candidates, including beneath route groups.
The URL display uses `{...parts}` for catch-all and `{...parts?}` for optional catch-all segments; these are templates, not literal request URLs.
Malformed or repeated parameter names, nonterminal catch-alls, private, parallel and intercepting paths produce `analysis-gap` rows.

Local named exports such as `export { handle as GET }` follow matching top-level function declarations in the captured file.
Unaliased `export { GET }` also matches. Their route basis is `nextjs-app-local-function-export`.
The method comes from the export name; the handler name and position come from the function declaration.
Route lines identify the export specifier, while handler lines identify the declaration. Nested functions cannot supply local export matches.
Every matching declaration remains a candidate when names repeat; duplicate HTTP exports produce a diagnostic.
The reader does not verify lexical binding validity, reassignment, declaration merging or runtime reachability.
Type-only exports supply no HTTP candidates. Other export forms do not establish HTTP handlers.
Direct exported `const`, `let` and `var` bindings also match when the initializer is an arrow function or function expression.
Their route basis is `nextjs-app-variable-export`; local export aliases use `nextjs-app-local-variable-export`.
Matching uses the binding's name and position, including named function expressions whose inner name differs.
Multiple bindings and duplicate declarations remain separate candidates. The reader does not follow rebinding, initializer aliases or wrapper calls.
Parenthesized/asserted initializers, generators, destructuring and other unsupported initializers remain gaps.
Unresolved local exports, cross-file HTTP re-exports (making an imported name available from another module), plain star exports and default exports also produce gaps.
Files without supported HTTP exports report a gap. All Next.js diagnostics share the page limit.
`analysis.nextjs_gaps` counts these diagnostics; `analysis.nextjs_limitations` records the scope.
Pages Router and custom extensions remain outside this reader.
Package identity, layout precedence, route validity, `basePath` and rewrites remain unchecked.
Both root layouts produce candidates when both exist. Empty results do not establish a complete application route inventory.

Nested package layouts require a captured `package.json` with a nonempty string `next` entry in `dependencies` or `devDependencies`.
The nearest observed package manifest bounds each candidate layout; an inner package cannot borrow an outer package's dependency evidence.
Missing dependency declarations, malformed manifests and skipped manifests produce gaps for App Router-shaped files within observed nested packages.
Nested folders without an observed package boundary do not establish an app root. Peer/optional dependencies and hoisted dependency resolution remain outside this subset.
Next.js route rows carry `nextjs_project` with bounded root/manifest paths and `basis: observed-npm-next-dependency` for nested packages.
Project-root layouts retain `basis: project-root-layout`, root `.` and a null manifest, without requiring dependency evidence.
Other frameworks leave `nextjs_project` null. URLs start at the candidate app root; route paths and handles retain workspace-relative locations.
Package version validity, installation, configuration, workspace membership and runtime framework identity remain unchecked.
Both root layouts remain candidates under each package; the reader does not apply the [Next.js layout precedence rules](https://nextjs.org/docs/app/api-reference/file-conventions/src-folder).
Package metadata comes from the project snapshot; manifest changes invalidate revisions and cursors before output.

The `fastapi` reader recognizes top-level verb decorators on a direct `FastAPI()` or `APIRouter()` assignment.
It joins valid plain literal constructor prefixes into literal decorator paths.
Dynamic, relative or trailing-slash prefixes produce explicit gaps and suppress affected route facts.
The file must contain the corresponding top-level `fastapi` import; constructor and module import aliases also match.
Repeated direct assignments to a receiver exclude it from this subset. Conditional rebinding and general shadowing (a nearer declaration hiding an earlier name) analysis remain unchecked.
One plain absolute string supplies the path, either positionally or through `path=`.
Escapes, concatenation, dynamic paths and method-list decorators produce `analysis-gap` rows for recognized receivers.
FastAPI evidence replaces the older Flask interpretation of the same decorator, including when the FastAPI reader reports a gap.
Handler matches use `basis: declaration-span`, with null confidence. Stacked decorators retain separate route IDs and metadata.
`analysis.fastapi_gaps` counts reader diagnostics; `analysis.fastapi_limitations` records the supported subset.
Imports supply syntax evidence only. Factories, nested definitions, prefixes, router includes and runtime framework identity remain unchecked.

Route analysis reads captured source only within selected files, after workspace indexing.
Syntax errors produce `analysis-gap` rows instead of route guesses from the broken file.
Unsupported languages produce count-based `coverage-gap` rows. Both diagnostics share the page limit.
`analysis` reports selected-file totals, files without patterns, reader names and interpretation limits.
The route view has no expanded request/response schemas, middleware, mounted-router prefixes or cross-file handler resolution.
An empty page does not prove the absence of routes. Route and handler inference remain outside the Lean paging proofs.
Revision checks and query-bound cursors apply, including final source and inventory verification.

`features` builds a flat, parent-linked semantic hierarchy from the bounded Next.js App Router and FastAPI readers.
The hierarchy contains application, package, feature, route, handler, contract, execution-dependency, middleware, lifecycle, configuration, service and schema facts.
Exact route paths group route candidates into provisional features inside an inferred application boundary.
This grouping does not establish business ownership.

Every fact carries `id`, `parent`, `source`, `status`, `confidence`, `evidence` and `gaps`.
The source anchor contains a bounded path, line and project handle where the underlying reader supplies them.
Evidence names the reader basis and the captured-source, syntax-tree and project-revision checks.
Null confidence preserves facts whose reader has no stronger tier.
Gap arrays keep known limitations beside the affected fact.

```sh
fr project features --limit 40
fr project features api --limit 40
fr project features --feature 'frff1:<ID>' --limit 40
```

Feature IDs belong to one project revision and selected scope.
An unknown or stale ID refuses instead of returning an empty hierarchy.
Cursors bind the feature selection as well as the source scope and revision.
Page limits bound emitted hierarchy facts.
The source reader inspects at most 500 route and contract facts per query and reports omitted facts.
Schema expansion follows no more than 64 same-file type candidates and reports omitted expansions.
Narrow the target if either counter reaches its limit.

Next.js application boundaries use the observed package root retained by the route reader.
FastAPI application boundaries currently use one route file.
An observed Next.js npm manifest adds a `package` child to its application.
Declared npm scripts become `build-setting` children with bounded names and commands.
Dependency children retain their section, requirement, target condition and unresolved package-manager status.
Existing local-manifest evidence classifies a dependency boundary as `local-package` or `unresolved-local`.
Other declarations use `external-or-unresolved` because this query does not invoke a package manager.
Package, build-setting and dependency facts use captured-manifest validation evidence.
The reader emits at most 64 build settings and 256 dependencies per application, with explicit omission gaps.
FastAPI applications report a packaging gap because the project manifest reader does not inspect Python packaging yet.
Next.js `proxy.ts` or `proxy.js` files beneath the application root become middleware children with before-route phase evidence.
The reader also reports legacy `middleware.ts` or `middleware.js` convention files as deprecated candidates; multiple convention files produce a precedence gap.
Direct FastAPI `@app.middleware("http")` and `app.add_middleware(Name, ...)` registrations become application middleware children.
Their source order and reverse request order follow the observed registration syntax, while runtime registration, response order and behavior remain unchecked.
The reader emits at most 64 FastAPI middleware facts per application; overflow produces an explicit omission gap.
FastAPI `Depends` and `Security` parameter calls become route `execution-dependency` children when their provider is a direct callable name.
Competing markers and computed providers remain unresolved, and provider bodies are not exposed.
`Security` marks an authentication candidate; `Depends` does not establish the provider's purpose.
FastAPI constructor dependency lists add application children, and route decorator lists add route children.
Unsupported or competing list entries produce gaps.
The query emits at most 256 execution dependencies and reports any omitted facts.
The scope follows FastAPI's [global dependency model](https://fastapi.tiangolo.com/tutorial/dependencies/global-dependencies/).

FastAPI lifespan constructor arguments and deprecated startup or shutdown forms become `lifecycle-hook` children.
The reader reports a conflict when lifespan and deprecated event declarations coexist.
These forms follow FastAPI's [lifespan and event rules](https://fastapi.tiangolo.com/advanced/events/).
Next.js `instrumentation.ts` or `instrumentation.js` exports add startup and request-error hooks.
Direct function, function-valued variable and local named exports form the supported subset.
Syntax errors, re-exports, missing hooks and competing convention files produce gaps.
Lifecycle output has a 64-fact application limit.
The export names follow the [Next.js instrumentation convention](https://nextjs.org/docs/pages/api-reference/file-conventions/instrumentation).

`runtime-configuration` children reuse the captured environment declaration and accessor analysis from `project configuration`.
Their consumers remain beneath the declaration, and unmatched accessors retain `no-observed-declaration` status.
The facts expose names, locations and candidate visibility without values.
For Next.js, `NEXT_PUBLIC_` names carry a client build-time candidate marker; other names retain server-default status.
These classifications follow the [Next.js environment rules](https://nextjs.org/docs/pages/guides/environment-variables).
The reader emits at most 128 configuration facts and 256 consumers per application, with explicit omission gaps.

Handler inspection recognizes plain `fetch` and axios calls in Next.js and module-qualified requests or HTTPX calls in FastAPI.
`service-dependency` facts contain the HTTP method when syntax supplies one, plus a sanitized literal target.
Sanitization removes query strings, fragments and URL credentials and records those omissions.
Dynamic targets become `service-gap` children, and nested callable bodies remain outside the handler.
Receiver identity, shadowing, request options, response use and runtime reachability remain unchecked.

Next.js `page.tsx` and `page.jsx` files add exact-path features, including frontend-only applications.
The same route-group and dynamic-segment subset used by App Router evidence determines the page path.
Malformed, private, parallel and intercepting page paths produce framework gaps.
The nearest captured npm package must declare Next.js; a project-root page without a manifest remains a candidate.

Direct named function declarations and function-valued variables with JSX become React `component` facts.
A leading `use client` directive marks every component in the file as a client boundary.
Without that directive, the reader records the Next.js server-default boundary.
Files reached below a captured client entry carry a client-transitive candidate boundary.
This follows the [Next.js Server and Client Component model](https://nextjs.org/learn/react-foundations/server-and-client-components).
Each page feature also includes existing `layout.tsx` or `layout.jsx` files from its route ancestry.
Competing page or layout convention files produce ambiguity gaps.

Component children summarize destructured prop names and declared prop types without defaults or values.
Direct `useState` and `useReducer` bindings expose state names and setters.
Direct effect hooks retain their dependency-list shape and a cleanup candidate flag.
Other direct `useX` calls become hook facts without expanding their implementations.
Known React names and possible custom hooks retain separate candidate kinds.
React documents state through [`useState`](https://react.dev/reference/react/useState) and external synchronization through [`useEffect`](https://react.dev/reference/react/useEffect).
JSX event attributes retain the event name, element and handler shape without handler source.
Class and style attributes expose only their attribute and value shape.
Capitalized JSX elements become render edges.
Unique same-file declarations resolve by name.
Unique default and named relative imports resolve to the target file and declaration line.
State and effect hooks in a server-default file carry conflict status.
Hooks below a captured client import path retain candidate status.

Relative imports expand through `.tsx`, `.jsx` and matching `index` files inside the captured package.
The traversal terminates on cycles and retains missing, ambiguous and package-crossing targets as gaps.
It includes at most 64 component files and 128 file diagnostics per feature.
The query also emits at most 128 components and 512 component details, with explicit omission gaps.
Package aliases, namespace imports, re-exports, dynamic imports, context, CSS resolution, hydration and runtime rendering remain unchecked.
The model preserves ambiguous same-file schema candidates and expands each bounded candidate separately.
Other route frameworks produce `framework-gap` facts rather than disappearing.
Unsupported middleware and authentication forms, mounted routers, lifecycle, runtime configuration, service reachability and frontend components remain explicit analysis limitations.
These facts describe captured syntax candidates; they do not prove runtime framework identity or wire correspondence.

`contracts` extends the route view with partial request and response evidence from captured source.
It accepts the same directory/file scopes, handles, revision checks and page limits as `routes`.
Route IDs and handler candidate handles agree across both views; their cursors belong to separate queries.
Each `route-contract` summary counts request fields, response fields, handler candidates and contract gaps.
Every summary has `status: candidate`, `completeness: partial` and null confidence, even when its gap count is zero.

Separate `route-contract-field` rows carry the route ID, candidate handler, direction, location, line and evidence basis.
Simple whole-segment `{name}` URL markers supply path names, with no handler or inferred type.
Path names repeat only once per route. Complex markers produce a gap row.
Next.js catch-all path fields instead use `basis: nextjs-catch-all-path` and retain the original parameter name.
Their `segment_kind` distinguishes `catch-all` from `optional-catch-all`, with `min_segments` of one or zero and no finite maximum (`max_segments: null`).
This cardinality follows [Next.js dynamic-segment conventions](https://nextjs.org/docs/app/api-reference/file-conventions/dynamic-routes); declared types and wire requiredness remain null.
The reader carries path metadata before URL clipping, without reinterpreting display templates as source annotations.
Axum-style `Path<T>`, `Query<T>`, `Json<T>` and `Form<T>` parameters expose their declared type and payload type spelling.
Qualified extractor names also match. Aliases, optional wrappers and custom extractors remain unknown.
Spring-style `PathVariable`, `RequestParam`, `RequestBody`, `RequestHeader` and `CookieValue` annotations supply candidate request locations.
Literal annotation names and parameter bindings remain separate; dynamic, escaped, empty or conflicting explicit names stay null.
Without an explicit annotation name, the parameter binding supplies a candidate name.
Requiredness stays null. Defaults and annotation values other than binding names stay outside the output.
Extractor and annotation matches carry name-only confidence; the reader does not resolve their imports or types.

Declared handler return types produce response fields with null confidence.
For direct variable handlers, contract inspection reads parameters and return annotations from the arrow/function-expression initializer.
This also applies to same-file Express handler candidates; inline handlers and cross-file targets remain unresolved.
Bare arrow parameters also report unknown input bindings. A binding's callable type annotation does not supply an inferred initializer return type.
Java array dimensions after a name join the type spelling; Rust absolute type qualifiers remain intact.
Return types can describe wrappers, context values or implementation types; they do not establish the HTTP payload, status or media type.
Unsupported parameters and absent return annotations produce `route-contract-gap` rows.
Missing, inline and unsupported handler declarations also produce gaps. Ambiguous handlers retain separate fields and handles.
Names and bindings cap at 160 UTF-8 bytes; type spellings cap at 512, with omitted-byte counts.
Fields, summaries, gaps, route declarations and handlers all share the page limit.

FastAPI request fields recognize `Path`, `Query`, `Body`, `Header`, `Cookie`, `Form` and `File` calls.
Markers can occupy a default value or `Annotated` metadata; qualified names also match by their final component.
Exactly one supported request marker must identify the binding. Conflicting request markers, aliases and implicit parameter classification remain unknown.
`binding_kind` preserves the marker name. Form and file markers use the body location without inferring a media type.
Literal aliases supply candidate names; header and body bindings without aliases leave the name null.
Dynamic, escaped, empty, competing or expanded alias arguments also leave it null. Requiredness stays null throughout.
The reader strips `Annotated` metadata before emitting the type; defaults, descriptions and validation arguments stay outside the output.
Unsupported type expressions leave `declared_type` null. These patterns follow FastAPI's [parameter declarations](https://fastapi.tiangolo.com/tutorial/body-multiple-params/).
`Depends` and `Security` calls appear separately as `route-dependency` rows.
One direct callable provider is a name-only candidate; nested provider expressions and multiple dependency markers stay unresolved.
The route analysis count is available as `analysis.route_dependencies`.
Supported handler HTTP calls appear as `route-service-dependency` rows.
Dynamic targets appear as `route-service-gap` rows; their source expressions stay hidden.

Explicit `response_model` arguments produce separate response fields with `basis: fastapi-response-model` and `location: response-model`.
Names, qualified names, generic subscriptions, unions and `None` form the supported type subset, with a depth limit of 16.
`model_state` distinguishes a declared model from explicit `None`, which denotes disabled model handling.
Python return annotations remain separate fields; the decorator model takes precedence in FastAPI's [response-model rules](https://fastapi.tiangolo.com/tutorial/response-model/).
Runtime framework identity and wire correspondence remain unchecked, and every summary stays partial.
Computed models and competing arguments produce gaps. Expanded decorator options report potentially missing response metadata.
Schema fields, status codes, serialization, model validation and implicit request classification remain outside this view.
Use `project schemas` on the route's file to inspect supported declarations separately.

This view reads signatures without analyzing handler bodies or expanding schema definitions.
Next.js candidates expose path names and declared return types through the same contract rows; request/context bindings remain unknown.
The existing route-reader limitations still apply, including mounted routers and framework uncertainty.
Output limits do not bound workspace indexing or selected-file analysis work.
The Lean page-length laws apply; contract extraction, wire correspondence and type resolution remain outside those proofs.

`contracts --types` adds bounded type-name references from supported declared handler returns and Axum request parameter types.
The type reader supports Python, TypeScript/TSX and Rust syntax. Other return languages and unsupported expressions produce `route-contract-gap` diagnostics.
FastAPI marker types, decorator response models and Spring request types remain outside reference inspection.
Ordinary contract pages omit these reference rows. `analysis.type_references_requested` records the mode; cursors cannot cross modes.

```sh
fr project contracts src/app.rs --types --limit 12
fr project schemas '<type-candidate-handle>' --limit 12
```

Inspected fields gain a revision-bound `id` and `type_reference_count`; a null count denotes unsupported syntax, while zero denotes no reference names.
Fields outside this inspection subset have neither field. Supported spellings use the schema reader's depth limit and syntax rules.
Matching uses full names before output clipping. Existing bounded type spellings remain on the contract fields even when reference inspection reports a gap.
Separate `route-contract-type-reference` rows join the route and field IDs, with bounded names, candidate counts and unresolved/candidate/ambiguous status.
Separate `route-contract-type-candidate` rows join each reference ID and provide declaration handles with name-only confidence.
Only classes, interfaces, type aliases and structs in the same file supply candidates; lexical scope, imports, qualified names and namespaces remain unresolved.
Repeated names within one field produce one reference; duplicate declarations remain separate candidates, with no recursive expansion.
Follow candidate handles through `schemas` or `show`. A candidate does not establish the serialized payload or runtime schema identity.
Fields, references, candidates and gaps share the page limit; the existing revision and snapshot checks apply.

`schemas` pages direct declared fields and type-reference candidates from captured Python, TypeScript/TSX and Rust source.
It accepts directory, file and symbol scopes, full handles, or short IDs with `--revision`.
Symbol scopes include supported declarations within that symbol; a schema handle selects its declaration and any nested declarations.
The default scope is the workspace root, with 40 rows and limits from 1 through 500.

```sh
fr project schemas src/models.py --limit 12
fr project schemas '<schema-declaration-handle>' --limit 12

fr project schemas src/models.py --cursor '<next-cursor>' --limit 12
fr project show '<type-candidate-handle>' --source --bytes 512
```

Python classes expose direct annotated assignments. TypeScript interfaces and direct object type aliases expose property signatures.
Rust named structs expose field declarations; unit structs have no declared fields, while tuple structs and Rust aliases produce gaps.
Classes need not inherit from a known model library; these are declaration candidates, with no inferred runtime schema identity.
Every `schema` summary has a declaration endpoint, field/reference/gap counts, `completeness: partial`, `status: candidate` and null confidence.
Separate `schema-field` rows join its declaration handle through `schema`, with their own revision-bound `id`.
Fields carry names, lines and supported type spellings. TypeScript `optional_marker` and `readonly_marker` record syntax only.
Python and Rust leave those markers null. Wire requiredness remains null throughout.

Supported types include names, qualified names, generic applications, unions and TypeScript arrays, tuples and intersections.
Rust also supports primitive types, references, pointers, slices and tuples, including lifetime/mutability spelling without lifetime reference rows.
Rust array-length expressions, const literals in generic arguments, associated bindings and raw type identifiers remain outside this syntax subset.
Type traversal stops beyond depth 16. Top-level Python `Annotated` exposes its first type argument without metadata.
Quoted forward references, literal values, computed types, inline object/function types and types containing comments remain unknown.
Unsupported type syntax leaves `declared_type` null and produces a gap; the reader emits no partial references for that field.
Defaults, validation arguments, decorators and method bodies stay outside the output.

Each `schema-type-reference` records a field ID, full-name matching basis and candidate count.
It has `status: unresolved`, `candidate` or `ambiguous`; repeated names within one field produce one reference row.
Separate `schema-type-candidate` rows join the reference ID and carry followable declaration endpoints with name-only confidence.
Matching uses the full spelling before output clipping and retains every matching class, interface, type alias or struct in the same file.
It does not resolve imports, qualified names, lexical scope, builtins or type parameters. Candidates can lie outside the selected symbol.
Duplicate declarations remain separate, including TypeScript interface declarations that may merge under compiler rules.
References do not recursively expand definitions, so cycles require no special traversal.
Use the candidate handle with `schemas` or `show`; field/reference IDs only join rows within a revision.

Every supported schema has a gap for unchecked wire names, requiredness, validation, serialization and runtime identity.
Additional `schema-gap` rows cover inheritance, generics, decorators, duplicate fields and unsupported members or declaration forms.
Python class/instance distinctions and inherited or computed fields remain unchecked.
Rust attributes, derives, `cfg`, visibility, generic bounds and const/type namespaces remain unchecked; attribute values stay outside the output.
Runtime schema builders such as Zod calls do not supply declared fields in this subset.
Syntax errors skip the file with an `analysis-gap`; unsupported languages produce count-based `coverage-gap` rows.
Empty results do not establish a complete schema inventory. `contracts --types` supplies optional declaration candidates without resolving types or wire models.
Names cap at 160 UTF-8 bytes, type spellings and endpoint paths at 512, with explicit omitted-byte counts.
Fields, references, candidates, summaries and diagnostics share the page limit, with query/scope/revision-bound cursors and final snapshot checks.
Output limits do not bound indexing or selected-file analysis work.
The shared Lean page-length laws apply; schema extraction and type resolution remain outside those proofs.

`configuration` pages environment declarations and candidate consumers across indexed files.
It accepts a directory, file, file handle or short ID with `--revision`; symbol handles require selecting their containing file.
The default scope is the workspace root, with 40 rows and limits from 1 through 500.
Selecting a declaration file or a candidate values file includes all matching consumers in the workspace.
Selecting a code file includes its candidate reads and their declarations, including declarations outside that file.

`config-declaration` rows preserve competing manifest declarations separately, with `basis: manifest-pattern` and `confidence: name-only`.
Each row has a revision-bound correlation ID, variable name, declaration site and total/selected consumer counts.
`config-consumer` rows join that ID and provide a file handle, line, language and the analyzer's name-only confidence.
These rows share the page limit; consumers can appear on a later page.
Correlation IDs join rows only; use file handles with `show` and declaration/read lines to narrow further inspection.
Reads without a matching declaration have a null declaration and `status: no-observed-declaration`.
Declarations without matching reads have `consumer_status: no-observed-consumer`. Neither status proves absence outside this analysis.

The reader covers YAML/Helm environment lists, Compose environment mappings/lists and selected uppercase accessor patterns in code.
Accessor text in comments or strings can produce candidates, and overlapping patterns can produce duplicate sites.
Dynamic and lowercase names can remain unseen. Name equality does not establish deployment identity, runtime use or precedence.
Helm declarations retain a bounded condition and dotted values path, plus the number of path components.
A `values_file_candidate` uses the nearest ancestor file containing the leaf key; its line is null.
Its `nearest-ancestor-leaf-name` basis does not validate the complete path, overlays or deployment inputs.
Variable names cap at 160 UTF-8 bytes; paths, conditions and dotted values paths cap at 512, with omitted-byte counts.
The response omits literal environment values and full source lines.

Configuration analysis consumes captured source and checks its indexed content hash before using source spans.
Missing, mismatched or syntactically broken inputs produce analysis gaps and cannot supply declarations, reads or values-file candidates.
Workspace-wide analysis and language gaps share the page; `analysis` includes workspace totals and selected relationship counts.
Cursors bind the revision, scope and resulting rows. Final source and inventory verification still applies.
Output limits do not bound workspace analysis work. The shared paging proofs do not verify configuration inference or the connection between source and its model.

`tests` pages test-entry candidates in a directory, file or symbol scope, including nested definitions.
It accepts full handles and short IDs with `--revision`, and defaults to the workspace root and 40 rows.
Limits accept 1 through 500. `--depth` limits call-path length, defaults to 3 and accepts 0 through 16.
Candidates within the selection appear with `basis: catalog-in-scope`, zero hops and null path confidence.
Candidates outside the selection appear when a graph path reaches a selected callable definition within the depth limit.
Each such row has `basis: catalog-and-call-path`, a target handle, hop count and one shortest witness.
At depth zero, only in-scope candidates appear.

Each `test-candidate` preserves its built-in catalog rule and an inspection handle, with `status: candidate` and null detection confidence.
The catalogs include fixtures, setup hooks and convention-matched helpers. A candidate does not establish runner discovery or execution.
`path_confidence` takes the weakest confidence along the chosen witness; it does not strengthen any edge.
Alternative paths may have different confidence. Separate `test-path-edge` rows carry the candidate ID, step number, endpoints, call site, confidence and origin.
Dispatch flags survive unchanged. Witness rows share the page limit and can appear on later pages.
Candidate IDs join rows only; use endpoint handles for `show` or `calls`.
Names and rules cap at 160 UTF-8 bytes; paths cap at 512. These pages omit source bodies.

Test-rule detection uses captured source, verifies its indexed hash and reports missing, mismatched or broken inputs as catalog gaps.
Only built-in test rules participate; this query does not load external catalogs or Python packaging entry points.
The call graph uses fresh workspace hierarchy analysis, as `project calls` does, with final source and inventory checks before output.
Catalog gaps, hierarchy gaps and unsupported-language counts share the page as workspace diagnostics.
`analysis` also reports unresolved and file-scope call counts, which do not extend witnesses.
`depth_frontier_nodes` counts visited nodes at the limit with callers outside the visited set; it does not count omitted tests.
Cursors bind the revision, selection, depth, resulting rows and analysis metadata; page sizes may change.
Page and depth limits do not bound workspace indexing or graph construction.
Empty results and call paths do not establish runtime coverage. Catalog matching and reachability remain outside the confidence and paging model proofs.

`packages` pages discovered `Cargo.toml`, `package.json`, `go.mod` and `pyproject.toml` manifests.
Each row reports the manifest path, its directory root, ecosystem, declared name/version and declaration count.
Virtual Cargo workspaces have `package_declared: false`.
These roots describe manifest locations; they do not assign source ownership or establish workspace membership.
Discovery stays within the selected scan root and does not search its ancestors.
It respects ignore rules, hidden-file settings and `--max-file-size`, and excludes `.fr-history`.
Discovery skips symlink manifests. Manifest changes participate in the shared revision and final snapshot check.
TOML manifests remain outside the source syntax index; their extension may still appear in source coverage gaps.

`dependencies` pages declarations from all discovered manifests, or from one selected with `--manifest PATH`.
Cargo rows cover ordinary, development, build, target-conditioned and workspace dependencies.
They retain aliases, version requirements, paths, Git selectors, registry names and inheritance/optional flags.
Feature lists become `feature_count`; unknown dependency fields become `unreported_fields` counts.
npm rows cover dependencies, devDependencies, peerDependencies and optionalDependencies.
Requirements stay literal, including `file:` and `workspace:` strings.
Go rows cover `require`, `replace` and `exclude`, including indirect requirements and local replacements.
Python rows cover PEP 621 dependencies, optional groups, dependency groups, build requirements and Poetry dependency tables.
They also retain uv workspace member and exclusion patterns as unexpanded declarations.
Workspace member patterns remain separate rows with `expanded: false`.
The reader includes Cargo exclude/default-member patterns and npm array or `workspaces.packages` forms.
Names and versions cap at 160 UTF-8 bytes; patterns, selectors and requirements cap at 512.

Every declaration has `basis: manifest-declaration`; dependency rows have `resolution: not-attempted`.
The declaration view does not invoke package managers, read lockfiles, follow dependency paths or expand globs.
It does not resolve workspace inheritance, evaluate target conditions or apply overrides, patches and feature activation.
Malformed manifests and unsupported shapes in inspected fields produce paged manifest diagnostics in `gaps`.
Affected dependency rows carry `declaration_status: partial` or `unsupported`.
`coverage.manifests` counts discovered manifests, parsed records and diagnostics.
This reader extracts selected fields; it does not validate complete package-manager schemas.
Pagination uses the existing Lean-checked page-length kernel.
An anchored inventory predicate caps discovery at 1,024 manifests and 65,536 declarations; Lean proves both bounds and executable cases include machine limits.
Manifest syntax interpretation and normalized dependency names remain tested parser boundaries.

`links` pages Cargo/npm local manifest links and workspace member-pattern matches.
It accepts the same `--manifest`, `--limit` and revision-bound `--cursor` options as `dependencies`.
Matching uses full manifest values before clipping output; labels and paths retain the existing byte limits.
Links use only manifests in the current snapshot. They do not run package managers or read additional dependency paths.

For Cargo, `local-dependency` rows inspect explicit `path` fields in package, target and workspace dependency sections.
A `linked` row identifies a discovered package manifest whose name matches the dependency name or explicit `package` alias.
For npm, `file:` and `./` or `../` directory specifiers identify discovered package manifests; dependency aliases may differ from target names.
`target_manifest` and `target_name` describe that local target.
`version_check: not-performed` means the link does not establish version compatibility or an installed dependency.
The view preserves target conditions without evaluating them. Cargo inherited paths use the observed membership described below.
Registry requirements, Git dependencies and npm `workspace:` protocols remain in the declaration view.

Paths resolve relative to their declaring manifest directory and stay inside the selected project root.
Every traversed directory must occur among the discovered manifests' ancestors, including before a `..` step.
Symlinks, ignored or missing directories, unreadable target manifests and escaping paths cannot produce confirmed links.
Absolute paths, home expansion, encoded paths and platform-specific path syntax remain unsupported.
Unresolved rows state a reason; missing observations do not establish that a dependency is absent from the filesystem.

`workspace-member-match` rows compare Cargo/npm member patterns with observed package directories.
Supported patterns contain literal components and whole-component `*` wildcards, such as `crates/*`.
Each wildcard matches one directory level. `**`, partial wildcards, character classes, alternatives and parent traversal remain unsupported.
Cargo exclude patterns use the same matcher; unsupported exclusions keep matching candidates unresolved.
Rows report `matched`, `excluded` or `unresolved`, with the source pattern and target or candidate manifest.
Overlapping patterns retain separate evidence rows. Unmatched patterns remain visible.
Cargo nested workspaces and explicit `package.workspace` ownership prevent confirmed pattern matches.

Every pattern-match row retains `membership: candidate`.
The separate workspace view checks observed Cargo ownership and membership.
These rules extend beyond glob matching; see the [Cargo workspace reference](https://doc.rust-lang.org/cargo/reference/workspaces.html).
The Lean matcher model proves depth preservation and literal-or-star matching, with 67,081 Rust/Lean comparison cases.
It does not prove filesystem interpretation, package-manager membership or Rust refinement for every input.

`workspaces` pages parsed Cargo package ownership and virtual workspace roots.
Its manifest filter, limits and cursors work like `links`.
Ownership uses a package's own workspace table, an explicit `package.workspace` pointer, or the nearest observed ancestor workspace.
Conflicting declarations, unavailable roots and unsupported pointers remain unresolved.
The selected project root bounds every lookup; a missing observation does not establish that a package is standalone.

The reader checks ancestor manifest metadata inside that scope, including ancestors excluded by ignore rules.
It does not read excluded contents. An unavailable ancestor blocks inheritance through it and appears in `gaps`.
These observations participate in the snapshot revision and final verification.

Membership starts with root packages and declared members under the supported pattern and exclusion rules.
It follows observed local dependency paths transitively, including inherited paths, to find automatic members inside the same workspace.
Unlisted packages do not acquire membership through directory containment alone.
Unused workspace dependency definitions do not add members. Cycles terminate after membership stops growing.
Member rows identify their ownership basis, membership basis and, for automatic members, the referring manifest.
The result describes observed manifests; `validation: package-manager-unchecked` preserves its limits.

For an observed member, `links` reads `workspace = true` dependencies from its owner's workspace dependency table.
Local paths resolve relative to that workspace root; dependency aliases retain the declared target package name.
Inherited rows include `workspace_manifest` and `membership_basis`.
Missing definitions, unsupported overrides, nonlocal definitions and unresolved membership produce explicit reasons.
Version compatibility and feature evaluation remain unchecked.
These rules follow the [Cargo inheritance reference](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#inheriting-a-dependency-from-a-workspace).

Default-member selection affects Cargo command defaults rather than workspace ownership. Member
patterns with parent traversal, recursive package-manager globs and npm workspace ownership are
outside this bounded static view. Use reviewed package-manager checks when those semantics matter.
The supported membership closure has regression tests, Cargo metadata comparisons and a finite
Lean reachability model; package-manager interpretation remains a tested integration boundary.

#### `fr project find NAME`

Find declaration handles by exact, case-sensitive name without loading a whole file map.
Add `--contains` for literal substring matching, `--in PATH_OR_HANDLE` for a subtree, or `--signature` for syntax headers.
Names must contain 1 through 512 UTF-8 bytes. Matching precedes label clipping; no regex or Unicode normalization applies.
Results retain handles, parent IDs, kinds, bounded names and paths, source lines, coverage and pagination.
Locals stay hidden unless `--locals` selects them. The report counts matching hidden locals.
The default page contains at most twelve rows. Use the returned cursor with the same query and revision to continue.
Use `--revision` when selecting a short scope ID. Source changes invalidate handles and cursors.
Empty results only describe indexed source; inspect coverage before claiming absence.
Lookup still indexes the selected project. Existing Lean page-length proofs apply; name matching and traversal have test evidence.

When implementations are needed, add `--source --bytes N` to include a `source` column without a separate `show` call.
The budget defaults to 2,048 and accepts 4 through 65,536 raw UTF-8 bytes shared across the returned page, in row order.
Every row keeps its handle and slice metadata even when its remaining budget is zero.
`source_budget` reports the page's limit and returned bytes. JSON escaping and other metadata are outside this source-text budget.
Each slice uses the same offsets, spans and `next_offset` as `project show --source`.
Continue an incomplete slice with `project show HANDLE --source --offset NEXT --bytes N`; zero is a valid continuation for an empty slice.
Row pagination requires the same source mode and byte budget. Without `--source`, default lookup reports and cursors keep their existing shape.
Use `show` when node positions, child counts or relationships are also needed.

#### `fr project select SELECTOR...`

Select 1 through 32 unique exact declaration names or full revision-bound handles under one
path or handle. Name selectors can match several declarations; each handle selects one exact
node. A stale or malformed handle refuses the whole query. One scan, revision,
coverage report, cursor and optional source budget serve the combined result. Rows identify
their requested selector. `selections` reports `matched`, `matching-locals-omitted`,
`no-indexed-match`, `outside-scope` or `not-a-declaration` for every request. Indexed absence
applies only to name selectors and remains bounded by the report's source coverage.
Pagination follows request order and then project order. Cursors bind the complete selector list,
scope, local and signature choices, source mode, source budget and project revision.
Each selector is limited to 512 UTF-8 bytes and their combined input to 4,096 bytes.

### `fr workflow`

Run the reviewed edit and its declared checks, keeping the result needed for recovery or delivery.

```sh
fr workflow --from .fr-workflow
fr workflow --from .fr-workflow --write --basis 'frwb1:<DIGEST>'
```

This command carries one reviewed, planned source-history transaction through compact application,
declared checks and optional Git patch delivery. Its versioned JSON manifest has this shape:

```json
{
  "schema": 1,
  "transaction": 7,
  "transaction-context-basis": "frtb2:<DIGEST>",
  "checks": {"basis": "<CHECK_DIGEST>", "names": ["unit"]},

  "check-original": true,
  "compact-success": true,
  "exercise-reversal": true,
  "patch": {"output": "artifacts/change.patch"},
  "check-output-bytes": 2048
}
```

Preview changes no files. It verifies the planned transaction, complete `frtb2:` basis, check names,
configuration, patch representation and output safety. It also verifies the planned source revision
and affected snapshots. A manifest cannot exceed 65,536 bytes. It requires one through 32 unique checks.
The check output budget defaults to 4,096 bytes and cannot exceed 65,536.

`check-original` runs the selected checks while the transaction is still planned and stops before
apply on failure. `compact-success` retains bounded outcomes and receipt identity without empty
successful stream fields; failures retain their diagnostics. Both flags default to false for
compatibility with existing workflow manifests.

`--write` applies the transaction and runs the selected checks with quiet successful streams. The
report omits reviewed declarations. Passing checks attach evidence to the applied transaction. With
`exercise-reversal`, the command then undoes the transaction, checks the restored source, redoes it
and checks the result again. Restored checks report results without attaching an applied-state receipt.
The generated lifecycle always finishes applied when every stage passes.
After reviewing a preview, pass its exact `workflow_basis` to the write. The tool verifies it before
mutation. The completion report then omits the unchanged manifest, transaction, check and patch
envelope. It retains the basis, transaction status, all stage outcomes and `reviewed_context_omitted`.

Patch output is optional. The command creates it only after every requested stage succeeds. The response
contains its path, size and SHA-256 instead of its contents. The path must be new, relative, at most
4,096 bytes and made only of normal components. It cannot enter `.git` or `.fr-history`, traverse a
symlink or overlap a transaction target. Its parent must already exist.

A failed stage stops the workflow. Later stages remain `pending`. The command creates no patch and
reports the current history status. History transition failures retain the recovery rules above.
Declared checks run as project commands and can have side effects; their source or configuration
drift fails the stage. Keep a generated manifest outside recognized source, or create it before the
change plan, because any recognized source added after planning correctly invalidates that plan.


### `fr history`

Inspect, apply, undo or export a saved change; first check the state it recorded.

```sh
fr rename OldName NewName --save-plan --json
fr history
fr history show 1
fr history patch 1 > /tmp/change.patch
fr history patch 1 --output ../artifacts/change.patch
fr history patch 1 2 --output change.patch
fr history patch 1 --reverse > /tmp/reverse.patch
fr history patch 1 --check
fr history patch 1 --check --against /path/to/receiving/workspace
fr history patch 1 --git-check
fr history patch 1 --git-check --index
fr -C /path/to/checkout history browser-patch /path/to/review.fr-handoff.json
fr -C /path/to/checkout history browser-patch /path/to/review.fr-handoff.json --patch > /tmp/checked.patch
fr history apply 1
fr history apply 1 --write
fr history undo 1 --write
fr history redo 1 --write
fr history recover 1 --write
fr history compact --keep 100
fr history compact --keep 100 --basis '<BASIS>' --write
```

History uses schema 1 and numeric identities local to the workspace.
`history` lists status, validation labels, paths, applied IDs and the redo stack.
`history apply` previews unless `--write` is present. Use `recover` only for a pending operation;
the first `compact` form previews the retention change.
`patch` prints a Git text patch, or metadata with a `patch` string under `--json`.
`patch --output FILE` creates a new artifact and returns JSON with its SHA-256 and byte count, without patch text.
Relative paths start at the workspace root. Existing paths refuse.
List each selected transaction ID in application order; `1 3` selects two edits, not a range.
For example, save a termination proof as edit 1 and a correctness proof as edit 2.
Export both with `history patch 1 2 --output change.patch`.
Changes to the same file must join exactly: each later recorded input must match
the preceding selected result. Missing steps, incompatible branches, repeated IDs,
compacted snapshots and a selection with no final change refuse.
The `transactions` array retains each selected edit's ID, status, source revision,
validation label and recorded basis. The outer `record_basis` describes the combined
starting snapshots. Export does not validate the combined program.
The same selection works with `--reverse`, `--check` and `--git-check`.
`patch --check` prints a JSON basis report and exits unsuccessfully when affected contents or link targets, entry kinds, existence or Git modes differ.
`--against` selects a receiving directory; `--reverse` checks the recorded result as the starting state.
`patch --git-check` reports Git application checks; `--index` also checks the affected index entries.
Git checks require a working tree and refuse affected content filters. They use repository configuration.
`history browser-patch` checks the starting bytes of every file loaded in a browser handoff.
It reports conflicts on stale loaded files even if Git would accept the patch hunks.
`--patch` prints verified Git text only on a match and cannot be combined with `--json`.
It never applies edits or runs project tests. Rerun it if the checkout changes, and use Git and the project's checks before delivery.
See [browser handoff](docs/browser-history.md#check-a-handoff-in-the-native-checkout) for the checked scope.
Other history commands print JSON in both output modes. `show` and transition previews include diffs plus existence, kind and mode changes.
After reviewing a plan or transition preview, add `--no-diff` to `apply`, `undo`, `redo` or `recover` with `--write`.
The completion report omits each change's `diff` and sets `diffs_omitted: true`, retaining transaction, action, applied status, paths, existence and modes.
This option requires `--write`; previews keep their diffs. Default reports and stored snapshots remain unchanged.
Omission does not bypass source, ordering, conflict or recovery checks, and does not reduce journal storage.
Patch export reads recorded snapshots and leaves history, working files and the Git index unchanged.
Use `git apply --check /tmp/change.patch` to check application in the receiving workspace.
See [recorded transaction patches](docs/git-patches.md) for reverse export, permissions and text scope.
Applying a saved plan checks its affected-file snapshots and its project source digest.
That digest covers recognized source files, including hidden and ignored files.
It excludes `.git`, `.fr-history`, `target`, `node_modules` and `.lake` directories.
It does not establish build, dependency or behavioral equivalence.
A changed source digest requires a fresh plan.
Undo and redo check only the affected files, preserving unrelated edits.
They do not read or write the Git index. An affected path may already be staged.
Its index entry remains intact, along with unrelated staged, unstaged and untracked state.

Undo requires the latest applied ID. Redo requires the next ID on the redo stack.
Saving a plan preserves the redo stack. Applying a new plan clears that stack and marks its old entries `abandoned`.
Completed records keep their snapshots until explicit compaction. `history compact --keep N`
retains the newest `N` replayable records on each undo and redo stack, then selects every older
applied, undone or abandoned payload. Planned and pending records are never eligible. The preview
returns the exact candidate counts, projected journal size and a `frhistorycompact1:` basis without
writing. A write requires that basis and refuses if the journal changed during review.

Compaction removes stored source bodies and paths from selected records and removes selected active
IDs from their stack. It retains ID, status, source and plan identities, validation, check metadata,
path count and a checked summary digest. Compacted records remain listable and inspectable. Agents
cannot apply, undo, redo or export them as patches, and cannot attach new check evidence. There is no
automatic or time-based pruning in schema 1.
The journal contains full source text, resides in a private directory and ignores its own contents in Git.
Deleting `.fr-history` discards all saved plans and recovery data; retain it while an operation needs recovery.
The workspace scanner excludes this directory even with `--no-ignore`.
A killed process can leave temporary staging files beside source files; recovery restores targets but leaves those orphaned temporary files.
History restores entry kinds, file contents or UTF-8 link targets, existence and regular-file permission modes. It does not restore timestamps, ownership, extended attributes, symlink permissions or empty directory topology.

### `fr file`

Preview an exact text replacement, file move, deletion or other supported file operation before writing.

```sh
fr file replace docs/setup.md --before 'old_name' --after 'new_name' --matches 1 --save-plan
fr file delete obsolete.txt empty.txt
fr file delete obsolete.txt --save-plan

fr file move old/name.rs new/name.rs --save-plan
fr file executable scripts/build.sh --set on --write
fr file executable scripts/build.sh --set off

fr file symlink public/current --target releases/v2 --save-plan
```

Preview or record deletion and owner-execute operations on up to 500 explicit entries.
Move one file to an absent path, or create and replace one symlink.
Both output modes print JSON metadata without source bodies. Paths sort before recording and reporting.
The default previews without writing. `--save-plan` saves a transaction; `--write` records and applies it.
Choose either flag. Apply a saved transaction with `fr history apply ID --write`.
New saved exact replacements check the entire original regular file, including its
permission mode. Changes to other files do not stale these plans. Other file
operations and existing saved plans still check the recorded workspace revision.
The same history commands provide undo, redo, recovery and Git patch export.

`replace PATH --before TEXT --after TEXT --matches N` requires the exact nonoverlapping match count.
For example, update one documentation mention after renaming a function. A count mismatch refuses the edit.
Both the original and resulting file must fit 64 KiB. The two text arguments together must also fit 64 KiB.
This is a literal text edit; it does not resolve names or update callers. Inspect the saved patch and run the relevant documentation checks.

`delete` removes whole files, including empty files, without checking references or project behavior.
`move SOURCE DESTINATION` records source deletion and destination creation in one transaction. The
destination must be absent. Contents, entry kind and complete regular-file mode move unchanged.
`executable --set on|off` changes only the owner-execute bit and preserves content and all other permission bits.
For example, setting `on` changes `0644` to `0744`; Git patches project that result to `100755`.
`symlink PATH --target TARGET` creates or replaces a regular file or link without following the target.
The target may be relative, absolute or dangling and must contain 1 through 1,023 UTF-8 bytes without NUL.
Already-correct modes produce no transaction and leave any existing journal unchanged.
The `file-snapshots` and `single-file-replacement` validation labels check the recorded snapshots, not compilation or dependency behavior.

Absolute paths, parent traversal, duplicate targets, parent symlinks, directories, missing deletion
or move sources, occupied move destinations, non-UTF-8 entries and NUL-containing contents cause refusal.
Executable changes require regular files. Reports use a null permission mode for symlinks.
Targets cannot traverse `.git` or `.fr-history`. Explicit paths can name ignored files.
Git is optional; operations preserve its index and use the native journal for checked writes.
See [file transactions](docs/file-transactions.md) for the report, permission scope and recovery limits.

### `fr git`

Inspect changed files, review staging or a commit, and manage separate Git working folders.

```sh
fr git status
fr git status --kind staged --limit 20
fr git status --kind staged --cursor TOKEN
```

Print JSON pages of repository-relative paths, raw Git status codes, rename sources and whole-repository counts.
`--kind` accepts `all` (default), `staged`, `unstaged`, `untracked` or `conflicted`.
`--limit` defaults to 50 and accepts 1 through 500. Continue using `page.next` with the same kind.
Nested `-C` directories still select the entire repository; linked worktrees select their own working tree.
Conflicts have a separate count. A file with both staged and unstaged changes belongs to both ordinary counts.

Cursors reject changed Git status observations, repository roots or query kinds.
They do not detect content edits that leave the observed status fields unchanged.
Submodules and ignored files are outside this report's scope, including its `clean` value.
Git is required; transaction history is not. The command preserves the index and working files.
Content filters on any tracked path cause refusal, even outside the requested page.
See [Git status scope and cursors](docs/git-status.md) for configuration, output fields and collection limits.

```sh
fr git diff src/main.rs --limit 20
fr git diff src/main.rs --cursor TOKEN
fr git diff src/main.rs --staged
fr git diff src/main.rs --since HEAD~1
```

Print hunk and line pages for one literal repository-relative file path.
The default compares the index with working files; `--staged` compares HEAD with the index; `--since` compares a commit with working files.
Each source excerpt retains at most 1,024 bytes, with original length and truncation metadata.
`--limit` accepts 1 through 500 rows. Cursors bind the full observed diff, selected path, comparison and repository.
Binary and mode-only changes can have metadata without line rows. Symlinks, submodules and conflicts cause refusal.
Content filters on the selected path cause refusal. Git collection work and total memory remain unbounded by the page size.
```sh
fr git diff src/main.rs --symbols --since HEAD~1
```

`--symbols` pages through declarations overlapping changed lines on each side, with containing declarations and explicit coverage gaps.
It omits source bodies and requires each parsed snapshot to match Git's observed blob identity.
Symbol cursors bind the declaration result and cannot continue ordinary line pages.
This view reports direct line overlap. Use the call view with workspace context for cross-file transitive impact.
```sh
fr git diff src/main.rs --calls --direction incoming
fr git diff src/main.rs --calls --staged
```

`--calls` pages through calls touching changed declarations within each selected file snapshot, with confidence and unresolved targets.
`--direction` accepts `incoming`, `outgoing` or `both` (default). It requires `--calls`, which cannot combine with `--symbols`.
Containing declarations also select nested sites and targets, including unchanged sibling methods inside a changed class.
Call analysis uses captured source and omits bodies. Without included context, each side analyzes one file.
Cursors bind the call result and direction.

```sh
fr git diff src/main.rs --calls --workspace-context --depth 3
```

Workspace context captures up to 256 tracked source files and 64 MiB internally, then emits only calls reachable within one through eight edges.
It supports default, staged and `--since` comparisons and conflicts with explicit `--include` paths.
Rows report their distance from the changed selection; cursors bind the captured snapshots and depth.

```sh
fr git diff src/main.rs --calls --staged --include src/api.rs
```

`--include FILE` requires `--calls`; repeat it up to 32 times to add explicit caller and target context.
It supports default, staged and `--since` comparisons. Only changed declarations in the focus file select rows.
Context uses the chosen index/commit before-side basis and captured index blobs or raw working bytes after, with per-file coverage and final drift checks.
Cursors bind context paths, source identities and projected modes. Working files absent from the captured index stay outside the after side.

```sh
fr git diff src/main.rs --calls --include src/api.rs
fr git diff src/main.rs --calls --since HEAD~1 --include src/api.rs
```

See [Git diff detail pages](docs/git-diff.md) for fields, comparison semantics and limits.

```sh
fr git changes --limit 20
fr git changes --staged
fr git changes --since HEAD~1
fr git changes --since HEAD~1 --cursor TOKEN
```

Page through repository-wide changed paths, raw modes and object IDs, binary flags and numeric line counts, without source bodies.
Comparison flags match `fr git diff`. Follow a path with `fr git diff PATH --symbols`, using the reported commit identity when applicable.
`--limit` accepts 1 through 500 paths. Cursors bind the complete metadata result and comparison, but cannot detect every content edit.
Untracked files and submodules are outside this scope. Unmerged paths and content filters in the index or selected commit cause refusal.
See [repository change pages](docs/git-changes.md) for fields, configuration and observation limits.

```sh
fr git stage src/main.rs src/api.rs
fr git stage src/main.rs src/api.rs --basis TOKEN
fr git stage src/main.rs src/api.rs --basis TOKEN --write
```

Preview raw staging entries for up to 32 explicit files, with add, update, remove and unchanged counts, without source bodies.
The default makes no writes. On Unix, `--basis TOKEN --write` installs reviewed entries through a locked, prepared index.
Unrelated staged entries survive. Split indexes and sparse checkouts remain unsupported for writes. Use staging history for index undo/redo.
Proposals preserve raw working bytes and project owner-executable modes; they do not reproduce Git's content conversion rules.
The basis binds selected index and working identities. Unrelated changes leave it valid; selected drift causes refusal.
See [staging semantics and application limits](docs/git-staging.md) for fields, supported files and observation limits.

```sh
fr git stage-history list --limit 20
fr git stage-history show 1

fr git stage-history undo 1
fr git stage-history undo 1 --basis TOKEN --write

fr git stage-history redo 1 --basis TOKEN --write
fr git stage-history recover

fr git stage-history compact --keep 100
fr git stage-history compact --keep 100 --basis TOKEN --write
fr git stage-history inspect --stale-after 3600
```

Changed staging writes record index snapshots separately from source history. Undo, redo, recovery and compaction default to previews and require their own basis for writes.
They preserve working files and unrelated staged entries. Pending operations block further staging writes until recovery.
Compaction keeps the requested number of replay payloads on each stack while retaining record summaries and monotonic IDs.
Inspection reports pending operations, index locks and leftover preparation directories without removing or reading them.
See [staging history](docs/git-stage-history.md) for stack order, storage, flag restrictions and durability limits.

```sh
fr git commit -m "Describe the change"
fr git commit -m "Describe the change" --basis TOKEN --write
```

Preview a commit of the entire index, with branch, parent, tree, message, identities and bounded changed paths.
`--write` requires the preview basis and preserves working files and index bytes. Hooks and signing are disabled; identities require repository-local configuration.
Only `applied: true` confirms publication. An uncertain Git result reports `applied: null` with the candidate commit ID and inspection guidance.
See [reviewed commits](docs/git-commit.md) for supported states, reference locking, message handling and publication limits.

```sh
fr git worktree list --limit 10
fr git worktree list --cursor TOKEN
```

Page through registered worktrees with paths, HEADs, branches, locks and pruning annotations.
Rows identify the primary and invoking worktree. Reasons have byte caps; cursors bind the complete registration observation.
Inspection preserves indexes and working files. It does not assess dirty state or reserve branches for creation.
See [worktree inspection](docs/git-worktrees.md) for metadata scope, expiry policy and continuation limits.

```sh
fr git worktree create ../task --branch agent/task
fr git worktree create ../task --branch agent/task --basis TOKEN --write
```

Preview a fresh workspace and new local branch from `--from REVISION`, which defaults to `HEAD`.
Writes copy raw committed blobs and preserve the source index and working files. Successful worktrees retain a Git registration lock.
Only `applied: true` confirms completion; partial or uncertain creation reports `applied: null` with inspection guidance.
See [reviewed worktree creation](docs/git-worktree-creation.md) for destination checks, raw checkout semantics and recovery limits.

`fr git worktree create PATH --existing-branch NAME` previews a raw checkout of an unused existing local branch.
Use `--basis TOKEN --write` to create it while retaining its tip, reflog and upstream configuration.
The option is mutually exclusive with `--branch` and `--from`. Missing, symbolic, ambiguous and occupied branches refuse.
Previews report `branch_action: retain` for existing branches and `create` for new ones.
See [existing-branch checkout](docs/git-worktree-existing-branches.md) for branch leases and lifecycle guarantees.

```sh
fr git worktree recover ../task
fr git worktree recover ../task --basis TOKEN --write
```

Finish a recorded incomplete raw checkout with a separate review basis. Previews list missing committed paths and the required index action.
Recovery preserves matching files and indexes and refuses changed or extra content. Completed receipts prevent recovery from reversing later deletions.
See [recorded worktree recovery](docs/git-worktree-recovery.md) for ownership checks, locks and partial-failure outcomes.

`fr git worktree remove PATH [--limit N]` previews removal of a clean linked worktree with a completed ownership receipt.
`--basis TOKEN --write` archives private metadata, then removes only reviewed files and empty directories.
The branch is retained at its current commit. Later commits on the owned branch are supported.
Extra content, changed files, unknown private metadata and active locks refuse.
Only `applied: true` confirms removal; partial or uncertain outcomes return `applied: null` with a `removal_record` path.
See [reviewed worktree removal](docs/git-worktree-removal.md) for supported layouts and recovery limits.

`fr git worktree resume-removal RECORD [--limit N]` inspects remaining paths and blockers in an archived removal.
`--basis TOKEN --write` deletes matching survivors, skips missing paths and marks completion after both target directories are absent.
The command accepts partial checkout and private metadata deletion. Changed or replacement paths and existing locks refuse.
Inspection returns `can_resume`, bounded rows and full counts, with blockers first.
Only `applied: true` confirms completion; inspect the same record again after an uncertain result.
See [removal resumption](docs/git-worktree-removal-resumption.md) for archive validation and remaining limits.

`fr git worktree undo-removal RECORD` previews reconstruction of a completed removed worktree.
`--basis TOKEN --write` revalidates the archive, retained branch, absent endpoints and complete registration set.
It then attaches the branch and copies raw blobs from the pinned commit.
The write returns a fresh `ownership_record`; it never replays archived inode identities or stale private Git files.

`fr git worktree redo-removal RECORD` previews removal of a checkout restored from that record.
Its checked write requires the fresh receipt and exact archived commit, uses the ordinary reviewed-removal path, and returns `next_removal_record`.
Use that new record for the next undo. See [reviewed worktree removal](docs/git-worktree-removal.md) for the full cycle and crash boundaries.

`fr git worktree compact-removal RECORD` previews compaction of one completed removal archive.
`--basis TOKEN --write` saves an audit summary before deleting the full recovery record.
Incomplete removals, reappeared paths and active locks block compaction. Compaction discards recovery data; `fr` cannot restore it.
Keep the original record path for inspection and retry, including after compaction removes that file.
`resume-removal` recognizes compaction summaries as audit reports with `can_resume: false`.
See [archive compaction](docs/git-worktree-archive-compaction.md) for retained data, review fields and interrupted writes.

`fr git worktree compact-removals RECORD...` previews bulk compaction for 1 through 32 explicit completed archives.
Its checked write revalidates the complete selection and preserves unselected archives.
The operation is sequential; an uncertain result names completed records and the record where it stopped.

### `fr cache`

Inspect the stored information the tool uses to avoid repeating earlier work.

```
fr cache [--clear]
```

Inspect or clear the fact cache. Entries depend on source content, query definitions and the extractor version.
Queries read current source before looking up cached facts. A fact hit skips parsing and extraction;
an exact workspace-resolution hit also skips reference resolution. `fr cache --json` reports the
selected location and whether it is a runtime fallback. If `fr` cannot write the platform cache
directory, it tries per-user directories under `XDG_RUNTIME_DIR`, `TMPDIR` and the system
temporary directory, in that order. `FUN_REFACTOR_CACHE` selects one explicit location and does not
fall back elsewhere. `--no-cache` bypasses every cache layer.

Long project calls write sparse progress objects such as
`{"indexing":{"phase":"resolution","done":16384,"total":436803}}` to stderr. Each line is
standalone JSON, counts only advance within a phase, and stdout remains the final project report.
Calls that finish before the first five-second interval emit no progress.
The retained controlled cache comparison checks complete reports and source invalidation alongside query time. The [evaluation guide](docs/evaluations.md) identifies the artifact family.

### `fr completions`

Install shell suggestions so you can find command names and options while typing.

```
fr completions <SHELL>
```

Print a completion script. `bash`, `zsh`, `fish`, `elvish` and `powershell`.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | The command answered, or the change applied |
| 1 | A refusal, with the reason on stderr |
| 2 | The arguments did not parse |

A refusal is a normal outcome and not a crash. `fr delete` on a symbol something
uses exits 1, and the reason names the use.

## See also

- [RECIPES.md](RECIPES.md), the recipe language `fr recipe` runs.
- [IR.md](IR.md), the intermediary language every translation crosses.
- [CROSS_LANGUAGE.md](CROSS_LANGUAGE.md), which references cross a language
  boundary and which do not.
- [EXAMPLES.md](EXAMPLES.md), every refactoring run against real code.

`project dataflow`, `project investigate` and `project identities` support
[bounded investigations](docs/agent-investigations.md).

Use `project dataflow HANDLE --imports --summaries` for workspace-local Python modules and regular packages.
Supported static imports include dotted names, explicit relative names, checked re-exports and single-root namespace directories.
The report retains defining files, parent dependencies and competing import candidates.
Unknown startup effects, merged namespace paths and dynamic imports keep the answer unfinished.
The [Python guide](docs/python-contract.md) gives the supported rules and their limits.

Add `--with-startup` to return checked preparation for a later question.
Supply the rules, context, step limit, call depth and output limit for your question.
The [complete lesson](docs/save-python-startup.md) saves that work, reopens it in another process and checks edits.
Every later request still verifies files and resolves imports before reusing preparation.
