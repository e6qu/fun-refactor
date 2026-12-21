# Refactor and transform code with checked delivery

Start with the declaration and its consumers, preview the complete change, run the relevant checks,
then deliver a patch that another checkout can apply. A refactoring preserves behavior;
a translation or interface change must state the behavior and runtime contract it preserves.

The [roadmap](../PLAN.md#r4-complete-missing-workflows) keeps all advertised operation families in scope.
This inventory records their existing checks and the repairs delivered in PR #623.
It does not treat a refused example as evidence that a promised operation is complete.

`fr --json capabilities --qualification` includes qualification obligations alongside the live language predicates.
Filter with `--capability` and `--lang` to inspect one operation and language.
The linked checks cover selected forms; their presence does not assert a passing run on the current candidate.
Implementation, qualification, unfamiliar-task validation and integrated release status remain separate.
`fr --json audit capabilities` exposes the same record. Python and browser consumers share the native registry.
Remaining obligations link to their roadmap owner; the guides retain the detailed semantic boundaries.

## Operation families

The maintained language matrix comes from [the capability registry](../src/capabilities.rs).
Use `fr capabilities --json` for the operation/language pairs in the installed build.
The [capability drivers](../tests/capability_claims.rs) exercise those claims; the tests below check their behavior.

| Family | Contract and checks |
| --- | --- |
| Rename | Preserve unrelated bindings and import aliases; reject capture. [Programs before and after](../tests/refactoring_behavior.rs), [Scope](../tests/rename_scope.rs), [capture](../tests/rename_capture.rs), [aliases](../tests/rename_import_aliases.rs), [dispatch families](../tests/rename_hierarchy.rs), [reversal](../tests/rename_inverse.rs) |
| Delete | Refuse declarations with remaining consumers or initializers that run code. [Programs before and after](../tests/refactoring_behavior.rs), [Deletion](../tests/refactor_delete.rs), [method families](../tests/signature_hierarchy.rs) |
| Signature changes | Update declarations and callers together; preserve binding and evaluation. [Programs before and after](../tests/refactoring_behavior.rs), [Evaluation and binding](../tests/signature_safety.rs), [Java](../tests/signature_java.rs), [shell](../tests/signature_bash.rs), [Terraform and Sass](../tests/signature_config.rs) |
| Extract and inline | Preserve scope, expression precedence, evaluation order and counts. [Programs before and after](../tests/refactoring_behavior.rs), [Extraction effects](../tests/extract_effects.rs), [function extraction](../tests/extract_function.rs), [inline scope](../tests/inline_scope.rs), [calls](../tests/inline_call.rs), [precedence](../tests/inline_call_precedence.rs) |
| Restructure and rewrite | Preserve identity, evaluation and untouched members. [Programs before and after](../tests/refactoring_behavior.rs), [Identity](../tests/restructure_identity.rs), [languages](../tests/restructure_languages.rs), [members](../tests/restructure_members.rs), [meaning](../tests/rewrite_meaning.rs), [compiler checks](../tests/rewrites_compile.rs) |
| Imports and moves | Keep dependencies reachable and imports consistent. [Programs before and after](../tests/refactoring_behavior.rs), [Imports](../tests/refactor_imports.rs), [move dependencies](../tests/move_dependencies.rs), [language moves](../tests/move_languages.rs), [crate boundaries](../tests/move_out_of_the_crate.rs) |
| Flag removal | Apply the declared constant through supported branches. [Programs before and after](../tests/refactoring_behavior.rs), [Cascade implementation and tests](../src/refactor/cascade.rs), [capability drivers](../tests/capability_claims.rs) |
| Authoring and recipes | Preview coordinated edits; refuse overlap and partial failure. [Author batches](../tests/author_cli.rs), [recipes](../tests/recipe.rs), [checked structural delivery](../sdk/python/tests/test_structural_change.py) |
| Translation | Retain the admitted arithmetic, evaluation, type and runtime rules. [Source and translation both run](../tests/translation_behavior.rs), [Corpus](../tests/translate_corpus_sweep.rs), [projects](../tests/translate_projects.rs), [division](../tests/translate_integer_division.rs), [evaluation order](../tests/translate_precedence.rs), [exceptions](../tests/translate_exceptions.rs) |
| Configuration, markup and cross-language edits | Follow declared links without inventing dynamic relationships. [Cross-language cases](../tests/cross_language.rs), [language stitching](../tests/stitch_languages.rs), [configuration signatures](../tests/signature_config.rs) |
| Framework and application transformations | Preserve the admitted route and adapter contracts. [Migration commands](../tests/migration_cli.rs), [runtime checks](../tests/migration_runtime.rs), [Next.js routes](../tests/translate_nextjs_routes.rs) |
| Transaction and delivery | Refuse stale plans; support exact reversal, replay and recovery. [History](../tests/history_cli.rs), [patch replay](../tests/history_patch_cli.rs), [interrupted writes](../tests/host_recovery.rs), [structural delivery](../sdk/python/tests/test_structural_change.py) |

These checks support the declared forms of each operation. They do not establish arbitrary-program equivalence,
unrestricted dynamic dispatch or whole-project migration outside an existing contract.
External consumers remain an explicit migration obligation.

## Signature binding and evaluation

An unused parameter does not imply that its argument is safe to discard.
For example, deleting the second parameter from `calculate(price, record_purchase())` would remove the call to `record_purchase`.
The shared planner now refuses that edit before producing a transaction.
The same rule reaches the general command, recipes and checked authoring.
A recipe that first renames a function and then attempts an unsafe parameter removal must write neither change.

Moving a parameter shifts the intervening positions. Moving 0 to 2 changes `(a, b, c)` to `(b, c, a)`.
The moved range must preserve evaluation order. One member read can cross literals or a parameter
that has no other uses in its function. Two member reads or a read of a mutable binding cannot use this rule.
Moving across a call can change its relation to a retained read.
Shell positional reads are renumbered with their call sites, and quoted command or arithmetic substitutions cannot be discarded or reordered.

Python removal selects the supplied value by its actual binding, including mixed positional and keyword calls.
Omitted defaults stay omitted. A move that supplies only part of the moved range refuses.
The planner rejects Python and TypeScript defaults whose evaluation could change, and Python annotations with unchecked effects.
Python signature changes accept normalized (NFKC) Unicode names, such as `café`.
The planner refuses if any indexed Python file contains an identifier such as `K` that Python would normalize to `K`.
This check leaves string data and comments alone.
Removal and movement support positional-only (`/`), keyword-only (`*`), `*args` and `**kwargs` parameters.
You can remove an unused variadic parameter when every supplied value is a safe literal.
Moves stay within one parameter kind.
Mixed positional/keyword calls can gain explicit names to preserve evaluation order.
Bounded literal `*[...]`, `*(...)` and `**{...}` arguments retain their containers and comments.
Literal `**{...}` expansion requires plain, unescaped ASCII string keys.
Dynamic expansions, dynamic local inspection, unsafe defaults and unchecked decorators refuse.
Method changes require a known bound receiver; unbound class calls and reassigned receivers refuse.

The [structural-change guide](structural-changes.md) describes the narrower checked-authoring contract.
It supports Rust and Python free functions and requires independent compiler or runtime checks.
An explicit documentation-preservation policy leaves comments unchanged during a rename;
executable strings still need their references resolved before checked delivery.

## Evaluation order

Several operations move or remove code. Each edit must keep when that code runs, and how often.
For example, extracting `10 // n` from `n != 0 and 10 // n > 1` would divide by zero, so `fr` refuses.

| Operation | Refuses when |
| --- | --- |
| Inline variable | An input changes before the use, a call would cross other work, or a use sits in a loop, branch or closure that changes how often a call runs |
| Inline call | The body uses arguments in another order, behind a condition, or after other work |
| Extract variable | The expression stands behind a condition or in a loop condition, or follows other work in its statement |
| Delete | The initializer, decorator, default argument or class body runs code |
| Invert an `if` | The test binds a name, an `else if` follows, or the `else` has no block |
| Return early | Other code follows, the function owes a value, or a name in the body would collide outside it |
| Hoist a function | It uses something the function around it declares, or the module already uses its name |
| Remove a flag | The flag gets another value somewhere, or its call runs code in an argument |
| Move to a file | Declaring it runs code, it uses a name that changes, the new file gives a name another meaning, or a file would newly load one that does work |
| Restructure | Skips a match when the template would repeat a call, reorder it or run it only sometimes |

A negated `a < b` becomes `!(a < b)`, because `a >= b` gives another answer for NaN and for partly ordered values.
Rust comparisons with a whole number still flip.

Organizing imports keeps an unused Python or TypeScript import when loading its workspace module runs code.
It also keeps an import that another Python file reads through this one, or that stands in a `try`.
It leaves the order alone when a module runs code, or when two imports bind the same name.
It cannot see what an external package does when it loads, so check those removals yourself.

Removing a flag keeps a branch's braces when its names or cleanup must end with the branch.
It assumes the flag always had the chosen value, so it drops any work the flag's own initializer did.

A moved Rust item brings the `use` lines it needs, traits included.
A moved TypeScript declaration is imported with the file extension that the workspace already writes.
When the new file calls functions to set its own names, a move warns you and continues.
The move checks cover Python, TypeScript, Go, Rust and shell. Moves in Zig, Lean and configuration files keep their older checks.

Restructuring compares operators and keywords, so a pattern for `$A + $B` leaves `x - y` alone.
A capture that the template leaves out goes away, even when it holds a call.
The command lists each match it skips.

The [behavior tests](../tests/refactoring_behavior.rs) run Python, TypeScript, Go, Rust, Java and shell programs before and after each edit.
The same check covers TSX and Zig, but no test runs those programs yet.

The check reads one file. It does not see a change made through another name for the same object,
or by another module or thread. It assumes that plain arithmetic, comparisons and field reads run no user code.
An operator overload or property with effects can therefore still change order.
Inlining a Rust variable can move a panic from indexing or division later, but never removes it.
Some safe edits refuse because the check cannot establish that they are safe.

An unannotated Python function keeps the value that an extracted region returns.
An unannotated TypeScript function refuses until you state its return type.

## TypeScript moves behind a namespace export

When a public module uses `export * as tools from "./holder.js"`, move a named
function to a new sibling `.ts` file without changing the public import or calls
like `tools.calculate()`. The original module forwards the same binding to the new
file. Existing namespace, named re-export and direct imports stay as written.

This route accepts closed functions with simple parameters and literal expressions.
It refuses local uses of the moved name, unchecked module dependencies, ambiguous
destinations and mixed module spellings. The new module has no other initializer.
The [runtime and replay checks](../tests/output_compiles.rs) compare native Node
execution before and after the edit, apply the saved patch in a clean workspace
and refuse a saved move when the reviewed public export changes.

## Python integer floor division in Go

When both operands of Python's `//` have known integer types, the Go draft
divides integers directly and rounds toward negative infinity. It evaluates
the dividend before the divisor and evaluates each once.

Operands and the result must fit the target's signed `int`. Go panics on a
zero divisor or an unrepresentable result. This does not translate Python's
exception type or arbitrary-precision integers. Float and unknown operands
still use the existing draft path.

The [translation checks](../tests/translate_floor_div.rs) run CPython and Go
on large values and both signs, check error boundaries, and replay a saved
translation patch in a clean workspace.

## Completion record

PR #621 supplied the graph and analysis foundations. PR #623 delivered the refactoring repairs.
Its focused hosted workflow checks signature behavior, recipes, the refactoring unit tests and SDK delivery.
The full native gate remains responsible for all operation/language claims and the transformation suites.
The focused workflow, full hosted CI, evidence refresh and documentation audit passed before merge.
Existing M2 outcomes and original evaluation limits remain unchanged.
