#!/usr/bin/env python3
"""Isolated, bounded consumer measurements against a pinned repository snapshot."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import signal
import subprocess
import tempfile
import time

from evidence_basis import native_bindings
from lean_reference_corrections import check_review, check_snapshot, wildcard_sites

ROOT = Path(__file__).resolve().parents[1]
TASK = ROOT / "tests/agent-eval/index-consumers/task.json"
BINDINGS = ["tests/index_consumers.rs", "tests/reference_storage.rs",
            "tests/common/lean_reference_corrections.rs", "tools/lean_reference_corrections.py",
            "tests/agent-eval/index-consumers/lean-reader-introductions.json",
            "tests/agent-eval/index-consumers/lean-reader-review.json",
            "tests/agent-eval/index-consumers/repository-queries.json",
            "tests/agent-eval/index-consumers/task.json", "tests/agent-eval/index-consumers/ignored-wildcards.lean", "tools/index-consumers-acceptance.py",
            "tools/evidence_basis.py", "src/index.rs", "src/index/references.rs",
            "src/model.rs", "src/extract.rs", "src/parse.rs", "src/scan.rs", "Cargo.lock"]


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def verify(path):
    report = json.loads(path.read_text())
    baseline = json.loads((TASK.parent / "baseline.json").read_text())
    assert report["schema"] == "fr-index-consumers-result-1"
    assert report["repository_revision"] == json.loads(TASK.read_text())["baseline"]
    assert report["bindings"] == native_bindings(ROOT, BINDINGS)
    assert report["baseline_sha256"] == digest(TASK.parent / "baseline.json")
    assert len(report["samples"]) == len(baseline["samples"]) == 3
    sites = wildcard_sites(TASK)
    for before, after in zip(baseline["samples"], report["samples"]):
        portable_fields = ["workload", "queries"]
        if after["workload"] != "repository":
            portable_fields.extend(["symbols", "references", "answer_bytes"])
            assert after['removed_wildcard_references'] == []
            assert after['lean_reader_review'] is None and after['query_selection_sha256'] is None
        else:
            assert after['removed_wildcard_references'] == sites
            check_review(TASK, before, after)
            selection = TASK.parent / 'repository-queries.json'
            queries = json.loads(selection.read_text())
            assert queries['repository_revision'] == report['repository_revision']
            assert after['queries'] == len(queries['queries']) == 512
            assert after['query_selection_sha256'] == digest(selection)
        for field in portable_fields:
            assert before[field] == after[field], (field, before[field], after[field])
        assert type(after["answer_bytes"]) is int and after["answer_bytes"] > 0
        assert after["oracle_agrees"] is True
        assert len(after["query_seconds"]) == 3
        assert all(isinstance(value, (float, int)) and 0 <= value < 240 for value in after["query_seconds"])
        assert after["peak_rss_bytes"] > 0 and after["process_seconds"] > 0
    print("consumer evidence bindings and finite workload agreement verified")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="compiled index_consumers test executable")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    if args.verify:
        verify(args.verify)
        return
    if not args.binary or not args.output:
        parser.error("measurement requires --binary and --output")
    subprocess.run([str(args.binary.resolve()), 'ignored_rcases_alternatives_do_not_read_a_variable_named_underscore', '--exact'],
                   cwd=ROOT, check=True, timeout=30)
    task = json.loads(TASK.read_text())
    bindings = native_bindings(ROOT, BINDINGS)
    binary_digest = digest(args.binary)
    samples = []
    with tempfile.TemporaryDirectory(prefix="fr-consumers-") as temporary:
        work = Path(temporary)
        snapshot = work / "repository"
        snapshot.mkdir()
        archive = work / "repository.tar"
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", task["baseline"]], cwd=ROOT, stdout=stream, check=True)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(snapshot)], check=True)
        check_snapshot(TASK, snapshot)
        for workload in ["128", "512", "repository"]:
            output = work / "sample.json"
            env = dict(os.environ, FR_CONSUMER_ROOT=str(snapshot), FR_CONSUMER_WORKLOAD=workload,
                       FR_CONSUMER_OUTPUT=str(output), RAYON_NUM_THREADS="1", RUST_TEST_THREADS="1",
                       XDG_CACHE_HOME=str(work / "cache"))
            command = [str(args.binary.resolve()), "measure_consumer_queries", "--exact", "--ignored"]
            command = ["/usr/bin/time", "-l" if platform.system() == "Darwin" else "-v", *command]
            start = time.monotonic()
            process = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                       text=True, start_new_session=True)
            try:
                stdout, stderr = process.communicate(timeout=task["budgets"]["measurement_timeout_seconds"])
            except BaseException:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.communicate()
                raise
            if process.returncode:
                raise RuntimeError(stdout + stderr)
            elapsed = time.monotonic() - start
            sample = json.loads(output.read_text())
            if platform.system() == "Darwin":
                match = re.search(r"(\d+)\s+maximum resident set size", stderr)
                rss = int(match[1]) if match else None
            else:
                match = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", stderr)
                rss = int(match[1]) * 1024 if match else None
            assert rss is not None, stderr
            sample.update(process_seconds=elapsed, peak_rss_bytes=rss)
            samples.append(sample)
            print(f"{workload}: {sample['queries']} queries, {sample['query_seconds']}", flush=True)
    report = {"schema": "fr-index-consumers-result-1", "repository_revision": task["baseline"],
              "host": platform.platform(), "binary_sha256": binary_digest,
              "profile": "unoptimized test, debug information and incremental compilation disabled",
              "bindings": bindings, "samples": samples,
              "baseline_sha256": digest(TASK.parent / "baseline.json"),
              "claim": "Membership and occurrence order agree with a linear oracle. Repository queries use 512 saved source definitions; the original timing baseline did not retain its selected sites. Exact reviewed Lean facts account for changed repository counts, including six ignored wildcard reads removed before the review. The standard Python parser counts the names that unpacking binds, which moved from references to declarations. A separate reader counts the names Rust tuple bindings declare, which moved the same way. Synthetic answers remain equal. Language changes affect repository answers and timing; this is not an identical-answer speed comparison. Process RSS includes indexing and oracle storage."}
    assert bindings == native_bindings(ROOT, BINDINGS), "sources changed during measurement"
    assert binary_digest == digest(args.binary), "binary changed during measurement"
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    verify(args.output)


if __name__ == "__main__":
    main()
