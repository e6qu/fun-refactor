# Verify a browser handoff

For a browser handoff, run `fr --json history browser-patch` with the bundle path in the receiving checkout.
If it passes, rerun with `--patch` instead of `--json` and save the Git text for an independent application check.
The receiver check does not apply the patch or run project checks. If it refuses, reload the reported files and review the edit again.
Files outside the loaded browser workspace are not checked.
