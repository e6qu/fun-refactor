# Gruszka delivery qualification

These records exercise the opt-in package checker, its pinned exporters and real
`fr proof save --deliver` integration. They are implementation qualification, not
new agent attempts or a repetition of the historical memory comparison.

## Current checker qualification

[Run 46175536812](https://github.com/e6qu/fun-refactor/actions/runs/46175536812)
passed all nine checker tests and all 31 cases on each of Linux and ARM macOS.
It tested PR head `7dd15eba46c27e49fa69e7fcaf205c122953ff55` through merge commit
`bf6cf95873cd0f9e99e18c18ddaa920486d5a6ad`. Every case kept the 1 GiB ceiling.
The exporters agreed on all 11,581 declarations, including the approved axioms'
complete declaration dependencies. The foundation-map digest was identical on
both platforms: `aa7240434869d41141295426a8af55f9d83bffdc806edfa403d647c6838c4c01`.

The suite builds a Lean package that reuses approved axiom names with different
types. Gruszka accepts its proof relative to those assumptions, and the package
policy rejects it for mismatched foundation declarations. Earlier bundles below
are historical because their name-only policy did not reject this substitute.

| Retained artifact | GitHub artifact | Original archive SHA-256 |
| --- | --- | --- |
| [Linux report](46175536812-linux.json) and [archive](46175536812-linux.zip) | [15275139938](https://github.com/e6qu/fun-refactor/actions/runs/46175536812/artifacts/15275139938) | `24c50054ac1590a882e0af3d38ff0ee201ab361f3cb0429cd3892263d767a566` |
| [ARM macOS report](46175536812-darwin_aarch64.json) and [archive](46175536812-darwin_aarch64.zip) | [15275264334](https://github.com/e6qu/fun-refactor/actions/runs/46175536812/artifacts/15275264334) | `f7a90074f94b44174b5a4bf0ee6059994f4d790bc0cbeea74dbf2141a838a35c` |

Install `gruszka-tools-linux` or `gruszka-tools-darwin_aarch64` from this run, or
qualify the current revision again after the artifacts expire. Complete identity
proof delivery sampled 380,739,584 bytes RSS on Linux and 254,935,040 on ARM macOS.
These fixtures do not establish memory reduction on the frozen clamp-proof workload.

## Canonical-module-path checkpoint

[Run 46168510256](https://github.com/e6qu/fun-refactor/actions/runs/46168510256)
passed all eight checker tests and all 28 cases on each platform after adding the
ambiguous-module-path regression. It tested PR head
`7275bbfc1b4102d5046ef4fdbbde128124c69bf8` through merge commit
`5c0e70062aebb9f27e4f6586a985a922e1845550`, including the SDK release on main.
Exporter agreement remained identical across all 11,581 declarations. Every case
kept the 1 GiB ceiling. The earlier successful checkpoint and both original failures
remain below; this is implementation regression testing, not a memory-reduction claim.

| Retained artifact | GitHub artifact | Original archive SHA-256 |
| --- | --- | --- |
| [Linux report](46168510256-linux.json) and [archive](46168510256-linux.zip) | [15272564347](https://github.com/e6qu/fun-refactor/actions/runs/46168510256/artifacts/15272564347) | `c931679aa3cf40d3fd18d84f7c7769bb185aa5289cdbc0ee7f636f7310000d68` |
| [ARM macOS report](46168510256-darwin_aarch64.json) and [archive](46168510256-darwin_aarch64.zip) | [15272583529](https://github.com/e6qu/fun-refactor/actions/runs/46168510256/artifacts/15272583529) | `73f5caff10503781259346c550c14e258fd0909400dbc2389f7d96710163c1e2` |

The bundles from this run predate the axiom-foundation identity check.

## Initial successful generated-package qualification

[Run 46167124148](https://github.com/e6qu/fun-refactor/actions/runs/46167124148)
passed all eight checker tests and all 28 qualification cases on each platform.
It tested PR head `0bc44f73dba8dcc5b5ff0da4096c9a601141a2ce` through merge commit
`22e4c46ee75bd305d449f4a066ec1a95e2ac3ae4`, recorded in both reports.
The two exporters agreed on all 11,581 declarations in the generated-package
fixture's complete import environment, with the same declaration-map digest
on Linux and ARM macOS. The full Std export passed Gruszka separately.

| Case | Linux sampled RSS / elapsed | ARM macOS sampled RSS / elapsed |
| --- | --- | --- |
| Complete identity-proof save and delivery | 348.5 MiB / 1.85 s | 253.4 MiB / 2.50 s |
| Standalone generated-package check, including its parent monitor | 157.0 MiB / 1.37 s | 126.0 MiB / 1.20 s |
| Independent exporter comparison | 487.5 MiB / 2.89 s | 684.6 MiB / 3.51 s |
| Full Std build and Rust export | 761.6 MiB / 6.45 s | 625.5 MiB / 10.02 s |

These are qualification fixtures, not the frozen clamp-proof workload. They do not
establish memory reduction against that workload or reopen native admission.
Sampling can miss very short processes; zero samples in small rejection cases
do not mean zero resource use. Every case kept the 1 GiB ceiling and other limits.

The suite accepted valid delivery and blocked missing-root delivery without a
patch. It rejected unfinished and incorrect drafts, unsupported axiom dependencies,
axiom-only roots, incorrect exported proofs, malformed files and an invalid orphan
module despite stale build output. Both successful jobs uploaded installable bundles.

| Retained artifact | GitHub artifact | Original archive SHA-256 |
| --- | --- | --- |
| [Linux report](46167124148-linux.json) and [archive](46167124148-linux.zip) | [15272193444](https://github.com/e6qu/fun-refactor/actions/runs/46167124148/artifacts/15272193444) | `a831d815898abc9c6f79522c45bbb5be58b3568e9307b21ea296e4c91c65cbe3` |
| [ARM macOS report](46167124148-darwin_aarch64.json) and [archive](46167124148-darwin_aarch64.zip) | [15272338143](https://github.com/e6qu/fun-refactor/actions/runs/46167124148/artifacts/15272338143) | `177b83b525f9a7032c75bda1c9dc889654fba5a1d9244f8c90dedcf08cf64789` |

The archives retain all case output and tool provenance. The initial bundles are
historical; install the current checker identified above. Rebuild it with the
documented hosted workflow after artifact expiry. No tool binaries are committed here.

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
That is aggregate RSS including the comparison controller, not standalone exporter RSS.
Delivery did not run; the obsolete queued macOS job was canceled.

The [report](46165755023-linux/summary.json), output and provenance come from
artifact [15272315851](https://github.com/e6qu/fun-refactor/actions/runs/46165755023/artifacts/15272315851),
archive SHA-256 `1716f8fa8f8bfcfd9ad7756ce0cf5314ba88e1b69e5b3231e9b0497b64fab566`.

Full-Std reference-export comparison remains unqualified at 1 GiB. Subsequent
qualification keeps the full-Std kernel control and compares the complete
environment imported by fr-generated packages (`Init.Data.Int.DivMod.Lemmas`).
The fixture retains identity, arithmetic and polymorphic proofs. This is a
narrower exporter-comparison claim; production still checks the full export.
