# Gruszka delivery qualification

These records exercise the opt-in package checker, its pinned exporters and real
`fr proof save --deliver` integration. They are implementation qualification, not
new agent attempts or a repetition of the historical memory comparison.

## Original overlapping exporter comparison

[Run 46165026512](https://github.com/e6qu/fun-refactor/actions/runs/46165026512),
source `f8620d26e11e913947eda120bb0032fc81a032aa`, built the pinned tools and
passed their upstream tests. Its Linux comparison stopped at 1,076,252,672 bytes
sampled aggregate RSS, above the unchanged 1,073,741,824-byte ceiling. The log
shows the complete Rust export and digest finishing before the reference pipeline.
Delivery qualification did not run. The superseded queued macOS job was canceled.

The [original report](46165026512-linux/summary.json), output and tool provenance
are retained from artifact
[15271321782](https://github.com/e6qu/fun-refactor/actions/runs/46165026512/artifacts/15271321782).
The uploaded archive SHA-256 was
`b9afabdf27e8e9f928eb06d1c8bd5a7fc5ccabf62592a4b4940e8d54a23eff5a`.

The correction separates build/export and kernel checks from the reference
comparison, then runs Lean's exporter and the digest reader sequentially through
a compressed intermediate file. It retains the fixture, declaration comparison
and resource ceilings. Each recorded case has its own limits; the complete
standalone package check and complete proof delivery are each measured as one case.

## Sequential full-Std reference comparison

[Run 46165755023](https://github.com/e6qu/fun-refactor/actions/runs/46165755023),
source `dba2fa04e1007e943a3484274555110ec4a308fc`, passed the full `Std` build,
Rust export and Gruszka kernel check. The sequential reference comparison still
stopped at 1,075,150,848 bytes sampled RSS while running Lean's reference exporter.
Delivery did not run; the obsolete queued macOS job was canceled.

The [report](46165755023-linux/summary.json), output and provenance come from
artifact [15272315851](https://github.com/e6qu/fun-refactor/actions/runs/46165755023/artifacts/15272315851),
archive SHA-256 `1716f8fa8f8bfcfd9ad7756ce0cf5314ba88e1b69e5b3231e9b0497b64fab566`.

Full-Std reference-export comparison remains unqualified at 1 GiB. Subsequent
qualification keeps the full-Std kernel control and compares the complete
environment imported by fr-generated packages (`Init.Data.Int.DivMod.Lemmas`).
The fixture retains identity, arithmetic and polymorphic proofs. This is a
narrower exporter-comparison claim; production still checks the full export.
