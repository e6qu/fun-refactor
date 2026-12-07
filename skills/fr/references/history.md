# Saved edits

Inspect `<TX>` (a saved edit's ID) and preview undo.

```sh
fr history show '<TX>'
fr history undo '<TX>'
fr history undo '<TX>' --write --no-diff
fr history redo '<TX>'
fr history redo '<TX>' --write --no-diff
```
`--no-diff` keeps metadata. An author's `transaction_context_basis` becomes history's
`context_basis`. Reuse it for apply/redo; review undo in full.
Undo the latest edit; redo the next. New edits abandon redo. Conflicts refuse.
Undo/redo preserve unrelated files and the Git index.

Record validation with [Checks](checks.md).
Combine explicit IDs in application order:
`fr history patch <FIRST_TX> <SECOND_TX> --output change.patch`.
Match file states between edits; review the combined patch.
Multi-file writes are not atomic. History omits timestamps, ownership, extended attributes and empty directories.
Pending writes: [Recovery](recovery.md). Patch checks and Git: [Git](git.md).

For an exported browser handoff, check the receiver first.

```sh
fr --json history browser-patch '/path/to/review.fr-handoff.json'
fr history browser-patch '/path/to/review.fr-handoff.json' --patch > checked.patch
git apply --check checked.patch
```

Run the patch command only if the receiver check passes. It does not write or run project checks.
On refusal, reload the reported files and review the browser edit again.
Files outside the loaded browser workspace are not part of this check.
