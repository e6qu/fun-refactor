# Archived shared-list measurement inputs

The ZIP preserves the eleven measurement inputs named by the two retained
`2026-11-19-shared-lists-*-context` results. The inputs were copied byte for byte
from main before the first transaction-history change that would invalidate the
historical source digests. Every entry was checked against the existing result
digests, including the usual workspace-version normalization for Cargo.lock.

These files are data for the audit, not code to run. The two retained results
still use their original counts and require every recorded digest. Other
reports are audited against the working source, as before.
