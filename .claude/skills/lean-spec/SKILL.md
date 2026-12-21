---
name: lean-spec
description: Write or repair an anchored Lean model for this repository and check source drift with fr. Use for model properties, signature maps or failed Lean checks; not for ordinary code changes.
---

# Lean models with fr

Read [Lean specifications](../../../docs/lean-specs.md) for the implemented commands and evidence boundaries.
For proof steps, use the shared [fr skill](../../../skills/fr/SKILL.md) and
[interactive Lean guide](../../../skills/fr/references/lean.md).
Inspect the source declaration before changing its mathematical model.
In commands below, replace `<PACKAGE>` with the owning Lean package directory, such as `specs` or `kernels`.
Run `fr --json spec check '<PACKAGE>' --strict --max-debt 0` to inspect source drift and unfinished proofs.

## State a useful property

Choose a property whose failure would silently change an answer: an inverse, preserved bytes,
operator precedence, a scope invariant or agreement between two implementations.
State its domain and assumptions. Report a false claim rather than weakening it to obtain a proof.

## Reject a claim that proves nothing

A theorem can pass every check and still say nothing about the model. An audit of the kernels
found nine such theorems. Before you keep a claim, try to break it:

- **Name a wrong model it rejects.** Write down one plausible bug, such as a dropped byte or a
  swapped branch, and confirm the theorem fails for it. If no bug fails it, delete the theorem.
- **Delete each hypothesis in turn.** If the proof still passes, that hypothesis does no work.
  If a hypothesis restates the conclusion, the theorem assumes what it claims.
- **Swap the function for any other function.** `f x = f x`, "equal inputs give equal outputs"
  and "evaluation is deterministic" hold for every Lean function. They describe Lean.
- **Unfold the definitions.** `guard x ↔ <the body of guard>` and `P ↔ P` only restate a
  definition. So does "these constructors differ", which holds for every inductive type.
- **Distrust a one-word proof.** A claim closed by `rfl`, `simp` or `trivial` alone needs a
  second look. Some useful claims are that easy; most that easy are restatements.

Do not model a real mechanism as an unconstrained function and then prove facts about it.
A hash written as `String → String` supports no collision claim. State that property in the
documentation as an assumption about SHA-256, and prove nothing in its place.

`tools/check-kernels.sh` rejects `axiom`, `opaque`, `sorry`, `native_decide`, `implemented_by`,
`unsafe` and `@[extern` in kernel files. Each one lets a claim pass without a proof.
A needed assumption belongs in a theorem's hypotheses, where a reader sees it.

`bv_decide` trusts compiled code as well. `kernels/AxiomAudit.lean` names each claim proved
with it and fails on any other axiom. Prefer `decide`, `simp` or `omega`; a new name in that
list needs a reviewer's agreement.

Prefer a claim that relates two operations: undo then redo returns the first state, encode then
decode returns the input, or a plan applied in either order gives the same bytes.
When you remove an empty theorem, say so in the change and correct any document that cited it.

## Keep tests and counts independent too

The same shortcut appears outside Lean. An independent check must get its expected answer from
somewhere other than the tool it checks:

- Take the subjects from a program that ran or from the source text, never from fr's own output.
- Record an excuse for a known limit in the case file. Do not accept fr's own "I stopped here".
- A subject fr has no answer for is a failure. Do not skip it.
- When a pinned count moves, recount it with a second method, such as the language's own parser,
  and require an exact match. Do not paste the new number.

Use [Edit](../../../kernels/FrKernels/Edit.lean) and [Position](../../../kernels/FrKernels/Position.lean) as working anchor examples.
Strict signature maps currently require Rust source declarations.
Package initialization and scaffolding exist. The [complete first-proof lesson](../../../docs/first-lean-proof.md)
shows `spec init`, `property-task`, `plan` and `scaffold`, with every input included.
Review the generated definition and claim. Write a manual model when the source form needs one;
do not claim that scaffolding proves the source and model equivalent.

## Repair drift

Run `fr --json spec check '<PACKAGE>' --strict --max-debt 0` and inspect each changed source declaration.
Repair the model or signature map when the source contract changes.
Use `fr --json spec sync '<PACKAGE>'` to preview source-hash renewal and `--write` to apply a reviewed renewal.
Sync updates hashes; it does not synchronize signatures or prove correspondence.

## Check the result

Run `fr --json spec verify '<PACKAGE>'` for strict anchor and signature checks plus package builds.
For the example kernels, `cargo test --test lean_kernels` compares shared executable cases.
Follow the project's resource rules: full builds and complete gates belong on GitHub runners.
A finished proof must contain no new `sorry` or unapproved axiom.
If an obligation remains, report it and the failed check explicitly.

Describe whether the result proves a model property, tests implementation correspondence,
or proves implementation correspondence. A source anchor or translation alone proves neither correspondence claim.
