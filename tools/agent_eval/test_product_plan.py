"""Reject changed limits, source substitutions, missing slots and premature validation."""
import copy
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from . import product_plan as product, selected_plan as selected


class ProductPlanTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for relative in (selected.DIRECTORY, product.DIRECTORY):
            shutil.copytree(selected.ROOT / relative, self.root / relative)
        # Exercise the pre-release boundary even after the real study is released.
        (self.root / product.DIRECTORY / 'validation-release.json').unlink(missing_ok=True)
        shutil.rmtree(self.root / product.DIRECTORY / 'validation', ignore_errors=True)

    def edit(self, relative, change):
        path = self.root / relative
        value = json.loads(path.read_text())
        change(value)
        path.write_text(json.dumps(value))

    def test_keep_all_96_slots_before_validation_sources_are_opened(self):
        campaign = product.campaign(self.root)
        self.assertFalse(campaign['live_calls_enabled'])
        self.assertEqual(len(campaign['attempts']), 96)
        self.assertEqual(len({row['id'] for row in campaign['attempts']}), 96)
        self.assertFalse((self.root / product.DIRECTORY / 'validation/tasks.json').exists())
        pairs = defaultdict(list)
        for row in campaign['attempts']:
            pairs[row['round'], row['profile'], row['task'], row['repetition']].append(row)
            self.assertEqual(row['status'], 'unstarted')
            for name in ('outcome', 'usage', 'cost', 'fr_contribution'):
                self.assertIsNone(row[name])
        self.assertEqual(len(pairs), 48)
        for (phase, profile, task, repeat), rows in pairs.items():
            self.assertEqual({row['setup'] for row in rows}, {'files', 'fr'})
            self.assertEqual([row['position'] for row in rows], [1, 2])
            if repeat == 1:
                self.assertNotEqual(rows[0]['setup'], pairs[phase, profile, task, 2][0]['setup'])

    def test_initial_plan_binds_requests_and_the_fixed_proof(self):
        planned = selected.prepare(self.root, 'P5-initial')
        self.assertEqual(len(planned['attempts']), 48)
        self.assertFalse(planned['live_calls_enabled'])
        self.assertEqual(planned['billing']['authorization']['maximum_attempts'], 96)
        self.assertIsNone(planned['billing']['actual'])
        fixture = product.DIRECTORY / 'initial/fixtures/Clamp.lean'
        self.assertIn(str(fixture), planned['bindings'])
        with (self.root / fixture).open('a') as stream:
            stream.write('\n-- changed proof input\n')
        with self.assertRaisesRegex(ValueError, 'differs'):
            selected.verify(planned, self.root, 'P5-initial')

    def test_source_substitution_refuses(self):
        self.edit(product.DIRECTORY / 'initial/tasks.json', lambda value:
                  value['tasks']['utils-rename'].update(revision='0' * 40))
        with self.assertRaisesRegex(ValueError, 'reserved'):
            selected.prepare(self.root, 'P5-initial')

    def test_missing_or_reordered_task_refuses(self):
        self.edit(product.DIRECTORY / 'initial/tasks.json', lambda value: value['tasks'].pop('sqlparse-graph'))
        with self.assertRaisesRegex(ValueError, 'four tasks'):
            selected.prepare(self.root, 'P5-initial')

    def test_limits_retries_and_false_numeric_values_cannot_expand_the_study(self):
        path = self.root / product.DIRECTORY / 'protocol.json'
        original = json.loads(path.read_text())
        changes = [lambda value: value['limits'].update(wall_seconds=300),
                   lambda value: value['proof_limits'].update(rss_bytes=2 * 1024**3),
                   lambda value: value['proof_limits'].update(parallel_attempts=True),
                   lambda value: value['decision'].update(efficiency='always accept'),
                   lambda value: value['native_admission']['proof_control_limits'].update(wall_seconds=120),
                   lambda value: value['limits'].update(parallel_attempts=True),
                   lambda value: value.update(retry_failed_slots=True),
                   lambda value: value.update(maximum_live_attempts=192),
                   lambda value: value['workstation'].update(free_disk_bytes=32 * 1024**3)]
        for change in changes:
            altered = copy.deepcopy(original)
            change(altered)
            path.write_text(json.dumps(altered))
            with self.assertRaises(ValueError):
                product.campaign(self.root)

    def test_proof_revision_changes_only_memory_and_preserves_original_failure(self):
        original = json.loads((self.root / product.DIRECTORY / 'memory/native-768-protocol.json').read_text())
        current, _ = product.configuration(self.root)
        expected = copy.deepcopy(original)
        expected['resource_revision'] = product.RESOURCE_REVISION
        expected['proof_limits'] = {**original['limits'], 'rss_bytes': 1536 * 1024**2}
        expected['native_admission']['proof_control_limits'] = {
            **original['native_admission']['control_limits'], 'rss_bytes': 1536 * 1024**2}
        expected['workstation']['proof_rss_bytes'] = 1536 * 1024**2
        self.assertEqual(current, expected)
        stop = json.loads((self.root / product.DIRECTORY / 'memory/native-stop.json').read_text())
        self.assertEqual((stop['passed'], stop['failed'], stop['unstarted']), (6, 1, 17))
        self.assertEqual(stop['cases'][-1]['resources']['limits']['rss_bytes'], 768 * 1024**2)
        for phase, tasks in product.TASKS.items():
            for index, task in enumerate(tasks):
                for admission in (False, True):
                    limits = product.task_limits(task, admission=admission)
                    self.assertEqual(limits['rss_bytes'], (1536 if index == 3 else 768) * 1024**2)
                    self.assertEqual(limits['wall_seconds'], 60 if admission else 150)
        with self.assertRaisesRegex(ValueError, 'unknown product task'):
            product.task_limits('invented-proof')

    def test_validation_refuses_before_opening_its_task_definitions(self):
        path = self.root / product.DIRECTORY / 'validation/tasks.json'
        path.parent.mkdir()
        path.write_text('This must not be parsed before the release.')
        with self.assertRaisesRegex(ValueError, 'stays reserved'):
            selected.prepare(self.root, 'P5-validation')
        from . import product_tasks
        with patch.object(product_tasks, 'ROOT', self.root):
            for task in product.TASKS['validation']:
                with self.subTest(task=task), self.assertRaisesRegex(ValueError, 'stays reserved'):
                    product_tasks.prepare(task, self.root / 'prepared-task')
        self.assertFalse((self.root / 'prepared-task').exists())

    def test_release_preserves_the_committed_initial_decision(self):
        from . import product_report
        records = {name: (self.root / product.DIRECTORY / 'initial/results' / name).read_bytes()
                   for name in ('summary.json', 'grading.json', 'decision.json')}
        value = {'schema': 'fr-product-validation-release-1', 'implementation_commit': 'a' * 40,
                 'initial_results_commit': 'b' * 40, 'decision': 'revise',
                 'initial_summary_sha256': hashlib.sha256(records['summary.json']).hexdigest(),
                 'initial_grading_sha256': hashlib.sha256(records['grading.json']).hexdigest(),
                 'production_trees': {'src': 'c' * 40}}
        release = self.root / product.DIRECTORY / 'validation-release.json'
        release.write_text(json.dumps(value))

        def git(arguments, **kwargs):
            target = arguments[-1]
            if arguments[3] == 'show':
                self.assertTrue(target.startswith('b' * 40 + ':'))
                return records[Path(target).name]
            if target == 'a' * 40 + '^{commit}':
                return 'a' * 40 + '\n'
            self.assertEqual(target, 'a' * 40 + ':src')
            return 'c' * 40 + '\n'

        with patch.object(product, 'production_trees', return_value=value['production_trees']), \
                patch.object(product.subprocess, 'check_output', side_effect=git), \
                patch.object(product_report, 'validate_grading', return_value={'checker_bindings': {}}):
            self.assertEqual(product.validation_release(self.root), value)
            for decision in ('keep', 'discard'):
                release.write_text(json.dumps({**value, 'decision': decision}))
                with self.subTest(decision=decision), self.assertRaisesRegex(ValueError, 'preserve the initial decision'):
                    product.validation_release(self.root)
            release.write_text(json.dumps(value))
            wrong_evidence = json.loads(records['decision.json'])
            wrong_evidence['summary_sha256'] = '0' * 64
            records['decision.json'] = json.dumps(wrong_evidence).encode()
            with self.assertRaisesRegex(ValueError, 'preserve the initial decision'):
                product.validation_release(self.root)

    def test_batched_bindings_check_committed_bytes_and_refuse_missing_or_changed_objects(self):
        repository = self.root / 'binding-fixture'
        repository.mkdir()

        def git(*args, **kwargs):
            return subprocess.check_output(['git', '-C', str(repository), *args], **kwargs)

        git('init', '-q')
        (repository / 'nested').mkdir()
        contents = {'empty': b'', 'nested/checker.py': b'first\n\x00last\n', 'unicode.py': 'value = "é"\n'.encode()}
        for name, data in contents.items():
            (repository / name).write_bytes(data)
        git('add', '.')
        git('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid',
            'commit', '-qm', 'Create binding fixture')
        revision = git('rev-parse', 'HEAD', text=True).strip()
        bindings = {name: hashlib.sha256(data).hexdigest() for name, data in contents.items()}
        (repository / 'nested/checker.py').write_bytes(b'changed working tree')
        product.verify_committed_bindings(repository, revision, bindings)
        for invalid in ({**bindings, 'empty': '0' * 64}, {'missing': '0' * 64},
                        {'nested': '0' * 64}, {'empty\nother': '0' * 64}):
            with self.subTest(bindings=invalid), self.assertRaises(ValueError):
                product.verify_committed_bindings(repository, revision, invalid)

    def test_reserved_task_plan_requires_valid_answer_variations_before_calls(self):
        projects = product.read(self.root, product.DIRECTORY / 'reservation.json')['projects']
        tasks = {}
        for name, family in zip(product.TASKS['validation'], product.FAMILIES):
            task = {'family': family, 'request': 'Synthetic requirement', 'check': 'synthetic public check',
                    'accepted_controls': ['reference', 'alternate']}
            if family != 'proof':
                reserved, = [row for row in projects if row['round'] == 'validation' and row['task'] == family]
                task.update({key: reserved[key] for key in ('repository', 'revision')})
            tasks[name] = task
        path = self.root / product.DIRECTORY / 'validation/tasks.json'
        path.parent.mkdir()
        path.write_text(json.dumps({'schema': 'fr-product-tasks-1', 'round': 'validation', 'tasks': tasks}))
        (self.root / product.DIRECTORY / 'validation-release.json').write_text('{}')
        with patch.object(product, 'validation_release', return_value={}):
            planned = product.prepare(self.root, 'P5-validation')
            self.assertFalse(planned['live_calls_enabled'])
            self.assertEqual(len(planned['attempts']), 48)
            tasks['text-rename'].pop('accepted_controls')
            path.write_text(json.dumps({'schema': 'fr-product-tasks-1', 'round': 'validation', 'tasks': tasks}))
            with self.assertRaisesRegex(ValueError, 'alternative valid-answer'):
                product.prepare(self.root, 'P5-validation')

    def test_forged_completion_or_deleted_attempt_invalidates_frozen_plan(self):
        original = selected.prepare(self.root, 'P5-initial')
        for change in (lambda value: value['attempts'].pop(),
                       lambda value: value.update(live_calls_enabled=True),
                       lambda value: value['attempts'][0].update(status='completed', outcome='passed')):
            altered = copy.deepcopy(original)
            change(altered)
            with self.assertRaisesRegex(ValueError, 'differs'):
                selected.verify(altered, self.root, 'P5-initial')


if __name__ == '__main__':
    unittest.main()
