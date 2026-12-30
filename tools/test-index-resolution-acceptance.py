"""Keep exact small answers and repeatable full answers after the Lean reader fix."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('resolution', Path(__file__).with_name('index-resolution-acceptance.py'))
resolution = importlib.util.module_from_spec(spec)
spec.loader.exec_module(resolution)


class ResolutionEvidence(unittest.TestCase):
    def packet(self, root):
        sites = [{'file': 'Proof.lean', 'span': {'start': 10, 'end': 11}}]
        workloads = ['members-128', 'members-256', 'assignments-128', 'repository']
        (root / 'task.json').write_text(json.dumps({'baseline': 'a' * 40, 'reader_review': 'review.json', 'python_unpacked_names': 2, 'rust_tuple_names': 1, 'rust_loop_names': 0, 'budgets': {
            'workloads': workloads, 'repetitions': 2, 'measurement_timeout_seconds': 60}}))
        samples = [{'workload': workload, 'symbols': 4, 'references': 10, 'answer_bytes': 12,
                    'answer_sha256': 'b' * 64, 'build_seconds': 0.1, 'process_seconds': 1,
                    'peak_rss_bytes': 1} for workload in workloads for _ in range(2)]
        baseline = {'schema': 'fr-index-resolution-result-1', 'repository_revision': 'a' * 40,
                    'samples': samples}
        (root / 'baseline.json').write_text(json.dumps(baseline))
        previous = b'{"purpose":"unchanged first review"}\n'
        (root / 'lean-reader-review.json').write_bytes(previous)
        inventory = {'lean_facts_sha256': 'e' * 64,
            'previous_review': {'path': 'lean-reader-review.json', 'sha256': hashlib.sha256(previous).hexdigest()},
            'changes': {'added_symbols': [{}], 'removed_symbols': [], 'added_references': [], 'removed_references': [{}]},
            'corpora': {'a' * 40: {'original_counts': {'symbols': 4, 'references': 10},
                'before': {'symbols': 4, 'references': 9}, 'after': {'symbols': 5, 'references': 8}}}}
        (root / 'review.json').write_text(json.dumps(inventory))
        value = copy.deepcopy(baseline)
        value.update(bindings={'source': 'exact'}, comparison=resolution.COMPARISON,
                     baseline_sha256=hashlib.sha256((root / 'baseline.json').read_bytes()).hexdigest())
        for row in value['samples']:
            row['lean_reader_review'] = None
            row['removed_wildcard_references'] = sites if row['workload'] == 'repository' else []
            if row['workload'] == 'repository':
                row.update(symbols=8, references=5, answer_sha256='c' * 64, lean_reader_review={
                    'facts_sha256': 'e' * 64, 'inventory_sha256': hashlib.sha256((root / 'review.json').read_bytes()).hexdigest()})
        return value, sites

    def check(self, value, sites, root):
        path = root / 'result.json'
        path.write_text(json.dumps(value))
        with mock.patch.object(resolution, 'TASK', root / 'task.json'), \
             mock.patch.object(resolution, 'BASELINE', root / 'baseline.json'), \
             mock.patch.object(resolution, 'bindings', return_value={'source': 'exact'}), \
             mock.patch.object(resolution, 'wildcard_sites', return_value=sites), \
             mock.patch('lean_reference_corrections.wildcard_sites', return_value=sites):
            resolution.verify(path)

    def test_rust_tuple_names_are_counted_only_where_a_statement_binds_them(self):
        from lean_reference_corrections import rust_tuple_names
        source = b"""fn main() {
    let (a, mut b, _) = pair();
    // let (c, d) = pair();
    let text = "let (e, f) = pair();";
    assert!({ let (g, h) = pair(); g == h });
    if let (Some(i), j) = both() {}
    let (k, (l, m)): (i32, (i32, i32)) = nested();
}
"""
        self.assertEqual(rust_tuple_names(source), 2)

    def test_rust_loop_names_are_counted_only_where_a_loop_binds_them(self):
        from lean_reference_corrections import rust_loop_names
        source = b"""impl Walk for Tree {
    fn walk(&self) {
        for a in items() {}
        for (b, c) in pairs() {}
        for (d, (e, f)) in nested() {}
        for _ in items() {}
        for &g in refs() {}
        for mut h in items() {}
        // for i in items() {}
        let text = "for j in items() {}";
        assert!({ for k in items() {} true });
        let held: Box<dyn for<'a> Fn(&'a str)> = make();
    }
}
"""
        self.assertEqual(rust_loop_names(source), 4)

    def test_exact_correction_keeps_the_original_baseline(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            value, sites = self.packet(root)
            original = (root / 'baseline.json').read_bytes()
            self.check(value, sites, root)
            self.assertEqual((root / 'baseline.json').read_bytes(), original)

    def test_unexplained_counts_changed_small_answers_and_unstable_repository_answers_fail(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            value, sites = self.packet(root)
            mutations = [lambda v: v['samples'][-1].update(references=7),
                         lambda v: v['samples'][-1].update(removed_wildcard_references=[]),
                         lambda v: v['samples'][0].update(answer_sha256='d' * 64),
                         lambda v: v['samples'][-1].update(answer_sha256='d' * 64),
                         lambda v: v['samples'][-1].update(symbols=4),
                         lambda v: v['samples'][-1]['lean_reader_review'].update(facts_sha256='d' * 64),
                         lambda v: v.update(bindings={})]
            for mutate in mutations:
                changed = copy.deepcopy(value)
                mutate(changed)
                with self.assertRaises(AssertionError):
                    self.check(changed, sites, root)


if __name__ == '__main__':
    unittest.main()
