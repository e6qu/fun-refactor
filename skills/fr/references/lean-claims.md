# Create a model and claim

A model describes source behavior in Lean. For supported pure source declarations,
use `spec property-task TARGET`, `spec plan TARGET --property-from FILE` and
`spec scaffold --from PLAN --package specs --write`. Review the model and exact
requested claim, then follow the loop above. `spec verify specs` builds its package.
A model proof leaves source/model equivalence open, including overflow and widths.

For admitted Rust scalar functions, `spec plan TARGET --property rust-scalar-model`
adds an arithmetic connection to prove. It compares checked evaluation with the model
for all bounded inputs. Parsing, extraction and the operational rules remain trusted.
Read `spec evidence` for the exact connection and its remaining obligations.

## Reject a claim that says nothing

A checked proof shows the claim follows; it does not show the claim is worth having.
Before proving or keeping a claim, try to break it:

- Name one plausible bug in the model. If the claim still holds, it does not test the model.
- Delete each assumption in turn. One the proof never needs does no work.
  One that restates the conclusion makes the claim assume its own answer.
- Swap the function for any other. `f x = f x` and "equal inputs give equal outputs"
  hold for every function.
- Unfold the definitions. `check x ↔ <the body of check>` only restates a definition.

Prefer a claim that relates two operations, such as encode then decode, or undo then redo.
Do not model a real mechanism as an unconstrained function and prove facts about it;
state that fact as an assumption in the documentation.
`axiom`, `opaque`, `sorry` and `native_decide` pass a claim without a proof.
If asked to prove a claim that fails these tests, prove it as written and report that it is empty.

Return to [Proofs](lean.md) after reviewing the scaffold. A fingerprint identifies bytes; renewing it cannot repair a wrong model or proof.
