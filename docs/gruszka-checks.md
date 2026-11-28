# Require Gruszka before delivering a proof

The Gruszka package check rebuilds a generated Lean package, exports its complete
environment and checks it with the pinned Rust kernel. Configure it in
`.fr/checks.json` to require acceptance before `fr proof save --deliver` writes a patch.
Lean 4.28.0 still runs the elaborator, tactics and package build. This integration
does not replace the Lean frontend or change `fr proof check` receipts.

## Install a hosted bundle

Run the hosted qualification from the commit you intend to use:

```sh
gh workflow run product-memory.yml --ref YOUR_REF -f experiment=gruszka-integration
```

Both platform jobs build the pinned tools, run their upstream tests, compare the
Rust exporter with Lean's exporter for generated-package imports, and exercise real
proof authoring and delivery. Full-Std reference export exceeds the 1 GiB ceiling
and remains unqualified; a separate control checks the full Std export with Gruszka.
Only a successful platform job uploads its installable bundle. Use the run ID and
platform matching your host: `linux` for Linux x86-64, or `darwin_aarch64` for ARM macOS.

```sh
gh run download RUN_ID -n gruszka-tools-linux -D /tmp/fr-gruszka-download
mkdir -p .fr/gruszka
tar -xzf /tmp/fr-gruszka-download/gruszka-tools-linux.tar.gz -C .fr/gruszka
```

The archive preserves executable permissions. Its `bin/provenance.json` records
the source commits, binary hashes, helper hashes, Rust version and build run.
It also binds the approved axioms and their complete declaration dependencies to
the pinned Lean distribution. Bundles predating this foundation check are historical.
The [toolchain policy](../tools/gruszka-toolchain.json) pins Gruszka, susz-olean,
susz and the reference Lean exporter. Python 3.11 or later and the official Lean
4.28.0 distribution are required. Supply that distribution's directory explicitly.
Builds and full qualification belong on GitHub runners under this repository's
[workstation rules](development.md#working-on-a-shared-desktop).

## Add the package check

Add this entry to the existing `checks` array in `.fr/checks.json`, preserving other
checks. A new file needs `{"schema": 1, "checks": [...]}`. Replace the Lean directory
and theorem with your actual values. Repeat `--theorem NAME` to check more roots.

```json
{
  "name": "gruszka",
  "argv": [
    "python3", "-B", ".fr/gruszka/gruszka_check.py",
    "--package", "specs",
    "--lean-prefix", "/absolute/path/to/lean-4.28.0",
    "--theorem", "FrSpecs.keepModel_identity"
  ],
  "cwd": ".",
  "timeout_seconds": 60,
  "covers": ["Complete exported proof and approved axiom dependencies."],
  "identity_files": [
    ".fr/gruszka/bin/provenance.json",
    ".fr/gruszka/gruszka_check.py",
    ".fr/gruszka/gruszka-toolchain.json",
    ".fr/gruszka/agent_eval/bounded_host.py",
    ".fr/gruszka/agent_eval/study.py"
  ]
}
```

Use the fully qualified Lean theorem name here. The proof CLI separately takes
`FILE.lean::THEOREM` as described in [proof authoring](first-lean-proof.md).
A passing `save --deliver` returns `delivery.delivered: true` and writes the patch.
If Gruszka or any other package check fails, no patch is delivered. The proof may
already have been saved; inspect the returned delivery report before retrying.

For an independent package check with a complete JSON report:

```sh
python3 -B .fr/gruszka/gruszka_check.py --package specs \
  --lean-prefix /absolute/path/to/lean-4.28.0 \
  --theorem FrSpecs.keepModel_identity
```

Acceptance requires a fresh build of every module, including modules omitted from
the root import file. Existing `.lake` output is ignored. The kernel checks the
whole exported environment, without subset mode. Each requested root must be a
theorem and depend only on `Classical.choice`, `Quot.sound` and `propext`.
Those names must have the standard declaration digests, including every declaration
in their dependency closures; package-defined substitutes fail.
Missing roots, axiom-only roots and additional assumptions fail.

## Supported inputs and limits

This first integration accepts the exact package configuration produced by
`fr spec init`, pinned to Lean 4.28.0, without external Lake dependencies or an
executable Lake configuration. Module and theorem names must use ASCII Lean
identifiers, with namespace components represented by directories. Inputs are
limited to 128 files, 512 directory entries, 4 MiB total
and 16 selected theorem roots. Symlinks and precompiled package inputs are refused.

The worker and its descendants share a 60-second deadline, 25 sampled CPU seconds,
1 GiB sampled aggregate RSS, 64 MiB scratch growth and 128 KiB output allowance.
The small parent monitor and bounded input preparation sit outside those worker
measurements; the configured check deadline covers the complete command. These
are process measurements on a trusted host, not an operating-system sandbox.
Exceeding a limit fails the check; it never raises the ceiling or retries silently.

Successful reports bind the input bytes, tool hashes, exported environment,
selected theorem digests and axiom dependencies. Inputs and tools are checked
again before acceptance. The report's content hash detects changed report data;
it is not a signature or an execution attestation. The host, pinned Lean libraries,
exporter and checker remain trusted components. Exporter agreement on the hosted
fixture is a regression check, not a proof of either exporter's correctness.

The [memory comparison](../tests/agent-eval/product-validation/memory/2026-11-27-gruszka-1g/README.md)
established completion under the separately approved 1 GiB ceiling. It did not
establish a reduction in complete-workflow memory or reopen native agent admission.
The [delivery qualification record](../tests/gruszka/qualification/README.md)
preserves the original exporter-comparison failure and the subsequent correction.
