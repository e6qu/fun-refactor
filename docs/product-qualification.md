# Qualify the files users install

[PLAN.md](../PLAN.md#completion-roadmap) owns product completion. This check covers packaging and installed workflows.
It does not establish agent benefit or close missing feature obligations.
The [product protocol](../tests/agent-eval/product-validation/README.md) owns live-study admission and reserved validation tasks.

The installed-consumer checks landed in [#629](https://github.com/e6qu/fun-refactor/pull/629).
Its [full CI](https://github.com/e6qu/fun-refactor/actions/runs/44487429807) and
[four native platforms, WASM and SDK qualification](https://github.com/e6qu/fun-refactor/actions/runs/44487429786) passed.

## One build, checked before upload

[Product qualification](../.github/workflows/product-qualification.yml) runs on packaging and SDK pull requests
and can be dispatched manually. It calls the same [packaging workflow](../.github/workflows/package-product.yml)
as a release, using an exact source commit and its package version.
Checker scripts come from the reviewed workflow revision, so manual completion of an older release
does not depend on that release already containing the new scripts. Product builds and the browser
test harness still come from the selected source commit; a failed consumer check prevents upload.

The workflow builds four native archives, the browser archive, and the Python wheel and source archive.
Each job checks the finished package before retaining it as a GitHub Actions artifact. Receipts identify
the archive or distribution by SHA-256 and record the product and checker commits.
Candidate downloads expire after 14 days. The separate `qualification-evidence` artifact retains
the manifest and consumer receipts for 90 days, subject to repository retention settings.

After every package job passes, a bundle job requires the seven downloads, six checksum files and six receipts.
It verifies the file set, hashes, versions, source and checker commits, and required consumer checks, then writes
`fun-refactor-vVERSION.qualification.json`. Missing or unexpected files, failed checks and mixed revisions refuse.
The `qualified-product` artifact contains those 19 files and their manifest. It is uploaded only after the installed replay below passes.

The release job downloads only `qualified-product`, verifies the manifest against its expected version and commits,
then attaches the checked files to the selected release. It never rebuilds a wheel after checking it.
Existing release selection still requires a published source tag; manual completion accepts only the latest
release with no assets. Ordinary pushes do not start release builds.

| Download | Consumer check |
| --- | --- |
| Linux x86-64 and ARM64, macOS x86-64 and ARM64 | Extract the archive, check required documentation and skill files, execute the packaged binary, and require the selected version |
| Native CLI and installed Python wheel | Check a source-linked call graph, a preview that leaves files unchanged, rename and Python behavior, refreshed graph digests, undo/redo, patch application and reversal in a fresh Git repository, and stale-preview refusal |
| Python source archive | Rebuild it outside the checkout, install its wheel in a second clean virtual environment, and repeat the SDK consumer checks |
| Browser archive | Load the extracted JavaScript/WASM pair into a fresh test harness and run API, reviewed-edit, patch-delivery and session-recovery suites |

SDK consumers run with isolated Python imports and no checkout on their import path. Both installed distributions
must match the native version. A native execution failure fails qualification, including the Intel macOS build;
checking its file architecture alone cannot pass. The browser harness supplies the UI source used by its tests,
while all engine code comes from the archive under test.

`tools/test-release-packages.py` checks rejection of changed checksums, wrong filenames, unsafe archive paths,
duplicate members, links, missing files, failed native execution and ambiguous SDK distributions.
`tools/test-product-bundle.py` checks incomplete bundles, mixed revisions, substituted receipts,
altered manifests and failed or missing native, browser and SDK consumer checks.
These controls and release-selection controls run before candidate builds. Full CI remains a separate gate.

## Replay with the actual downloads

The bundle job extracts the Linux x86-64 CLI and browser archive and installs the wheel in a fresh virtual environment.
The archived browser engine reviews a Python rename and exports both a handoff and an ordinary patch.
The archived CLI and installed SDK check that exact handoff. Git applies and reverses the verified patch, and Python runs the result.
After a loaded dependency changes, Git still accepts the patch hunks, but both native clients identify the stale file.
The CLI emits no patch on refusal. The browser does not run the native checks.

The archived CLI also runs the [public Lean lesson](first-lean-proof.md) with the pinned external Lean/Lake toolchain.
The lesson rejects a false draft without writing a proof and saves a checked theorem about its model.
An independent Lake build with warnings treated as failures checks the finished package.
The lesson does not prove a connection from that model to the original Rust source.

`installed-release.json` is retained in `installed-release-evidence`. It binds the downloaded archives and wheel,
the qualification manifest hash, the source and checker commits, and the replay results.
It is not a new release asset or an independent signature. The integrated replay runs on Linux x86-64.
The existing per-package checks still cover Linux ARM, macOS, the browser suites, and the rebuilt Python source archive.
Release planning runs affected-evidence qualification on the proposed release branch before dispatching full CI.
It refreshes the familiar-project replay for the new version and any other report with changed inputs.
The installed replay remains a separate gate on the packages selected for upload.

## First verified release

[v0.113.1](https://github.com/e6qu/fun-refactor/releases/tag/fun-refactor-v0.113.1) was the first tagged release to run the installed replay before uploading its downloads.
[Candidate qualification](https://github.com/e6qu/fun-refactor/actions/runs/48002166766) refreshed the storage measurement and familiar-project replay for the new version.
[Full candidate CI](https://github.com/e6qu/fun-refactor/actions/runs/48009695701) passed on the qualified tree.
The [publish run](https://github.com/e6qu/fun-refactor/actions/runs/48013555621) replayed the handoff and all 19 Lean lesson commands, then passed an independent Lake build.
The published tag points to the same tree. All 20 public asset digests matched the manifest and its recorded digest.

## Verify a downloaded bundle

Put the release's downloads, checksums, receipts and qualification manifest in one directory, then run:

```sh
python3 -B tools/check-product-bundle.py --dist downloads --version VERSION \
  --source-commit SOURCE_COMMIT --checker-commit CHECKER_COMMIT
```

Use the source and checker commits selected by the reviewed workflow run. Both must be full Git object IDs.
The command checks recorded consumer outcomes and every file digest; it does not rerun the consumers.
The manifest records integrity and provenance within that workflow's trust boundary. It is not a signature
or an independent authentication of an arbitrary bundle. Stable three-part release versions are supported.

## What remains outside this check

These consumers exercise integration and packaging on the stated fixtures. The full language and operation matrix still belongs to
[analysis](analysis-coverage.md), [refactoring](refactoring-coverage.md), [proof](proof-coverage.md),
and [interface](interface-coverage.md) coverage and their hosted tests. A packaged rename does not prove every
transformation or arbitrary-program equivalence. Linux runs on each target architecture; Intel macOS execution
on an Apple silicon runner uses the runner's translation support, not independent Intel hardware.

Complete-product release qualification also requires the roadmap's outstanding feature obligations, examples,
release replay, full CI and live comparisons. Package receipts alone cannot declare that milestone complete.
