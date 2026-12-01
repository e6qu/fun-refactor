"""Hosted rehearsal acceptance cannot discard resource limits or local admission."""
import copy
import json
from pathlib import Path
import tempfile
from unittest.mock import patch
import unittest
from . import product_admission as admission, product_containers as containers, product_plan as plan


class ProductAdmissionTests(unittest.TestCase):
    def test_reserved_round_refuses_before_creating_outputs_or_building_a_grader(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            with patch.dict(admission.os.environ, GITHUB_ACTIONS='true'), \
                    patch.object(admission.sys, 'platform', 'linux'), \
                    patch.object(admission, 'prepare', side_effect=ValueError('validation stays reserved')), \
                    patch.object(containers.plan, 'prepare', side_effect=ValueError('validation stays reserved')), \
                    patch.object(containers.grading, 'build') as build:
                with self.assertRaisesRegex(ValueError, 'stays reserved'):
                    admission.run(root / 'fr', root / 'inputs', root / 'controls.json',
                                  root / 'lean', root / 'admission', 'P5-validation')
                with self.assertRaisesRegex(ValueError, 'stays reserved'):
                    containers.controls(root / 'inputs', root / 'rust', root / 'controls', 'P5-validation')
                build.assert_not_called()
            self.assertEqual(list(root.iterdir()), [])

    def test_validation_setup_failure_retains_the_reserved_schedule(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            controls = root / 'controls.json'
            controls.write_text('{}')
            schedule = {'profiles': {name: {} for name in ('luna', 'glm', 'kimi')},
                        'clients': {'codex': {}},
                        'requirements': {'tasks': dict.fromkeys(plan.TASKS['validation'])}}
            with patch.dict(admission.os.environ, GITHUB_ACTIONS='true', GITHUB_RUN_ID='456', GITHUB_SHA='a' * 40), \
                    patch.object(admission.sys, 'platform', 'linux'), \
                    patch.object(admission, 'prepare', return_value=schedule) as prepare, \
                    patch.object(admission.runtime, 'validate_controls', return_value={'run': '123', 'bindings': {}, 'seeds': {}}) as validate, \
                    patch.object(admission.common, 'digest', return_value='b' * 64), \
                    patch.object(admission.packages, 'install', side_effect=RuntimeError('download failed')):
                with self.assertRaisesRegex(RuntimeError, 'download failed'):
                    admission.run(root / 'fr', root / 'inputs', controls, root / 'lean', root / 'output', 'P5-validation')
                prepare.assert_called_once_with(admission.ROOT, 'P5-validation')
                validate.assert_called_once_with({}, 'P5-validation')
            summary = json.loads((root / 'output/summary.json').read_text())
            self.assertEqual(summary['study'], 'P5-validation')
            self.assertEqual(len(summary['cases']), 24)
            self.assertEqual({key.split('/')[1] for key in summary['cases']}, set(plan.TASKS['validation']))
            self.assertTrue(all(row['status'] == 'unstarted' for row in summary['cases'].values()))
            self.assertEqual(summary['live_model_calls'], 0)

    def test_native_clients_receive_existing_isolated_empty_homes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for setup in ('files', 'fr'):
                directory = root / setup
                directory.mkdir()
                with patch.dict(admission.os.environ, CODEX_HOME='/must-not-use', OPENAI_API_KEY='must-not-copy'):
                    env = admission.native_environment(directory)
                home = Path(env['CODEX_HOME'])
                self.assertEqual(home, directory / 'home/.codex')
                self.assertTrue(home.is_dir())
                self.assertEqual(list(home.iterdir()), [])
                self.assertNotIn('OPENAI_API_KEY', env)

    def test_failed_client_setup_preserves_all_unstarted_cases(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            controls = root / 'controls.json'
            controls.write_text('{}')
            receipt = {'run': '123', 'bindings': {}, 'seeds': {}}
            with patch.dict(admission.os.environ, GITHUB_ACTIONS='true', GITHUB_RUN_ID='456', GITHUB_SHA='a' * 40), \
                    patch.object(admission.sys, 'platform', 'linux'), \
                    patch.object(admission.runtime, 'validate_controls', return_value=receipt), \
                    patch.object(admission.common, 'digest', return_value='b' * 64), \
                    patch.object(admission.packages, 'install', side_effect=RuntimeError('download failed')):
                with self.assertRaisesRegex(RuntimeError, 'download failed'):
                    admission.run(root / 'fr', root / 'inputs', controls, root / 'lean', root / 'output')
            summary = json.loads((root / 'output/summary.json').read_text())
            self.assertFalse(summary['passed'])
            self.assertFalse(summary['local_admission'])
            self.assertEqual(summary['live_model_calls'], 0)
            self.assertEqual(len(summary['cases']), 24)
            self.assertTrue(all(row['status'] == 'unstarted' for row in summary['cases'].values()))

    def test_complete_rehearsal_keeps_reserve_and_rejects_missing_measurements(self):
        detail = dict(passed=True, complete_workflow=True, session_accounting=True,
                      independent_patch_replay=True, scripted_requests=2, scripted_errors=0)
        limits = plan.task_limits('clamp-proof', admission=True)
        resources = dict(exit_code=0, stop_reason=None, monitor_error=None, launch_error=None,
                         elapsed_seconds=30, sampled_aggregate_rss_bytes=1408 * 1024**2,
                         sampled_cpu_seconds=10, sampled_disk_growth_bytes=1000, transcript_bytes=1000,
                         limits=dict(wall_seconds=60, rss_bytes=1536 * 1024**2, cpu_seconds=25,
                                     disk_bytes=64 * 1024**2, transcript_bytes=128 * 1024))
        self.assertTrue(admission.accepted(detail, resources, limits))
        for key in resources:
            changed = copy.deepcopy(resources)
            del changed[key]
            with self.subTest(missing=key):
                self.assertFalse(admission.accepted(detail, changed, limits))
        for key, value in [('sampled_aggregate_rss_bytes', 1408 * 1024**2 + 1),
                           ('elapsed_seconds', 61), ('exit_code', False), ('sampled_cpu_seconds', float('nan'))]:
            self.assertFalse(admission.accepted(detail, {**resources, key: value}, limits))
        self.assertFalse(admission.accepted(detail, resources, plan.task_limits('utils-rename', admission=True)))
        self.assertFalse(admission.accepted({**detail, 'independent_patch_replay': False}, resources, limits))


if __name__ == '__main__':
    unittest.main()
