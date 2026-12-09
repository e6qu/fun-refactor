"""Audit the two archived shared-list measurements against their pinned inputs."""

from zipfile import ZipFile

from evidence_basis import cargo_lock_basis, digest, file_digest

_REVISION = "561b4fc166c408c1e12abf908d85d33b7bd50b28"
_REPORTS = {"task-change-context", "workflow-context"}
_RESULTS = "tests/agent-eval/results"
_ARCHIVE = "tests/agent-eval/frozen-context-measurements/2026-11-19-shared-lists.zip"


def audit_measurement_files(root, path, profile, report):
    historical = root / _RESULTS / f"2026-11-19-shared-lists-{profile}/result.json"
    if profile not in _REPORTS or path.resolve() != historical:
        for name, expected in report["measurement_files"].items():
            assert file_digest(root / name) == expected, name
        return

    assert report["source_commit"] == _REVISION
    with ZipFile(root / _ARCHIVE) as frozen:
        for name, expected in report["measurement_files"].items():
            contents = frozen.read(name)
            actual = digest(cargo_lock_basis(contents) if name == "Cargo.lock" else contents)
            assert actual == expected, name
