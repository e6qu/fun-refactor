"""Refuse incomplete native admission without launching clients or spending money."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from . import algorithm_admission as native, product_plan as plan, product_runtime as runtime
from . import selected_guarded, selected_local as local
from .selected_plan import ROOT


class ProductRuntimeTests(unittest.TestCase):
    def test_positive_variations_require_explicit_task_expectations(self):
        self.assertEqual(runtime.accepted_controls({}), {'reference'})
        self.assertEqual(runtime.accepted_controls({'accepted_controls': ['reference', 'alternate-proof']}),
                         {'reference', 'alternate-proof'})
        for names in ([], ['reference', 'reference'], ['alternate-proof'], ['reference', 'empty'],
                      ['reference', '../outside'], ['reference', True], 'reference'):
            with self.subTest(names=names), self.assertRaises(ValueError):
                runtime.accepted_controls({'accepted_controls': names})

    def test_receipt_cannot_relabel_wrong_answers_or_omit_valid_variations(self):
        tasks = {task: {'accepted_controls': ['reference', 'alternate']} for task in plan.TASKS['validation']}
        variants = ['reference', 'alternate', 'missing', 'empty', 'invalid', 'wrong-claim', 'wrong-program', 'unfinished']
        receipt = {'schema': 'fr-product-private-controls-1', 'passed': True, 'live_model_calls': 0,
                   'study': 'P5-validation', 'run': '123', 'source_commit': 'a' * 40,
                   'image': 'sha256:' + 'b' * 64, 'private_image_archive_sha256': 'c' * 64,
                   'bindings': {}, 'seeds': dict.fromkeys(tasks, 'd' * 64),
                   'reference_patches': dict.fromkeys(tasks, 'e' * 64),
                   'variants': {task: variants[:] for task in tasks},
                   'controls': {task + '/' + name: {'status': 'passed', 'accepted_change': name in {'reference', 'alternate'}}
                                for task in tasks for name in variants}}
        task = next(iter(tasks))
        with patch.object(runtime, 'prepare', return_value={'requirements': {'tasks': tasks}}), \
                patch.object(local, 'implementation_bindings', return_value={}):
            runtime.validate_controls(receipt, 'P5-validation', verify_commit=False)
            for name in ('alternate', 'wrong-claim'):
                forged = copy.deepcopy(receipt)
                forged['controls'][task + '/' + name]['accepted_change'] ^= True
                with self.assertRaisesRegex(ValueError, 'expected verdict'):
                    runtime.validate_controls(forged, 'P5-validation', verify_commit=False)
            missing = copy.deepcopy(receipt)
            missing['variants'][task].remove('alternate')
            del missing['controls'][task + '/alternate']
            with self.assertRaisesRegex(ValueError, 'every declared valid-answer'):
                runtime.validate_controls(missing, 'P5-validation', verify_commit=False)
            diluted = copy.deepcopy(receipt)
            diluted['variants'][task].remove('wrong-claim')
            diluted['variants'][task].append('second-alternate')
            del diluted['controls'][task + '/wrong-claim']
            diluted['controls'][task + '/second-alternate'] = {'status': 'passed', 'accepted_change': True}
            tasks[task]['accepted_controls'].append('second-alternate')
            with self.assertRaisesRegex(ValueError, 'three flawed-answer'):
                runtime.validate_controls(diluted, 'P5-validation', verify_commit=False)

    def test_same_public_checks_preserved_for_both_setups_and_new_files_delivered(self):
        checkers = {'python': {'path': '/python'}, 'lake': {'path': '/lean/bin/lake'},
                    'lean': {'source_root': '/lean/src/lean'}}
        with tempfile.TemporaryDirectory() as temporary:
            project = Path(temporary)
            protected = runtime.install(project, 'slugify-bytes', checkers)
            self.assertEqual(set(protected), {'.fr/checks.json', '.fr/product-check.py'})
            self.assertEqual(local.checking_input_changes(project, protected), [])
            for setup in ('files', 'fr'):
                prompt = local.prompt('slugify-bytes', setup, checkers, 'P5-initial')
                self.assertIn('/python -B .fr/product-check.py slugify-bytes', prompt)
                self.assertIn('git diff --no-index --binary -- /dev/null FILE', prompt)
                self.assertNotIn('git add', prompt)
                self.assertIn('150-second deadline', prompt)
            (project / '.fr/product-check.py').write_text('pass\n')
            self.assertEqual(local.checking_input_changes(project, protected), ['.fr/product-check.py'])

    def test_script_uses_public_checks_and_delivers_new_files_without_live_calls(self):
        checkers = {'python': {'path': '/python'}, 'lake': {'path': '/lean/bin/lake'}}
        for task in plan.TASKS['initial']:
            for setup in ('files', 'fr'):
                text = runtime.admission_script(task, setup, checkers, '/pinned:/usr/bin:/bin')
                self.assertIn('git apply .fr/admission-reference.patch', text)
                self.assertIn(runtime.patch_script(), text)
                self.assertNotIn('git add', text)
                self.assertEqual('fr --json' in text, setup == 'fr')
                if setup == 'fr' and not task.endswith('-proof'):
                    self.assertIn('--signature --source --bytes 2048', text)
                self.assertIn('/lean/bin/lake -d specs build --wfail' if task.endswith('-proof') else
                              '/python -B .fr/product-check.py ' + task, text)

    def test_reserved_admission_uses_frozen_lookup_and_existing_proof_discovery(self):
        checkers = {'python': {'path': '/python'}, 'lake': {'path': '/lean/bin/lake'}}
        tasks = {task: {'admission_lookup': {'name': 'entry', 'path': 'package/core.py'}}
                 for task in plan.TASKS['validation']}
        tasks['remaining-proof']['admission_lookup'] = {'target': 'specs/Proof.lean::Nested.claim'}
        with patch.object(runtime, 'prepare', return_value={'requirements': {'tasks': tasks}}) as prepare:
            for task in tasks:
                for setup in ('files', 'fr'):
                    script = runtime.admission_script(task, setup, checkers, '/pinned:/usr/bin:/bin')
                    prepare.assert_called_with(ROOT, 'P5-validation')
                    self.assertIn(runtime.patch_script(), script)
                    self.assertEqual('fr --json' in script, setup == 'fr')
                    if setup == 'fr' and task == 'remaining-proof':
                        self.assertIn('proof list specs --limit 8 --bytes 4096', script)
                        self.assertIn('proof start specs/Proof.lean::Nested.claim', script)
                    elif setup == 'fr':
                        self.assertIn('-C package/core.py project find entry', script)

    def test_reserved_admission_stops_before_applying_a_patch_when_discovery_is_empty(self):
        checkers = {'python': {'path': sys.executable}, 'lake': {'path': '/lean/bin/lake'}}
        tasks = {'text-rename': {'admission_lookup': {'name': 'entry', 'path': 'package/core.py'}},
                 'remaining-proof': {'admission_lookup': {'target': 'specs/Proof.lean::Nested.claim'}}}
        with tempfile.TemporaryDirectory() as temporary, \
                patch.object(runtime, 'prepare', return_value={'requirements': {'tasks': tasks}}):
            project = Path(temporary)
            (project / '.agents/skills/fr').mkdir(parents=True)
            (project / '.agents/skills/fr/SKILL.md').write_text('fixture')
            (project / '.fr').mkdir()
            binaries = project / 'bin'
            binaries.mkdir()
            (binaries / 'git').write_text('#!/bin/sh\ntouch patch-was-attempted\n')
            (binaries / 'git').chmod(0o755)
            for task, empty in (('text-rename', '{"rows":[]}'), ('remaining-proof', '{"catalog":[]}')):
                (binaries / 'fr').write_text('#!/bin/sh\nprintf \'%s\\n\' \'' + empty + '\'\n')
                (binaries / 'fr').chmod(0o755)
                script = runtime.admission_script(task, 'fr', checkers, str(binaries) + ':/usr/bin:/bin')
                result = subprocess.run(['/bin/bash', '-c', script], cwd=project, capture_output=True, timeout=5)
                with self.subTest(task=task):
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(b'AssertionError', result.stderr)
                    self.assertFalse((project / 'patch-was-attempted').exists())

    def test_complete_patch_replays_without_writing_readonly_git_metadata(self):
        with tempfile.TemporaryDirectory() as temporary:
            project = Path(temporary) / 'project'
            project.mkdir()
            (project / 'tracked.txt').write_text('before\n')
            (project / 'gone.txt').write_text('removed\n')
            (project / 'binary.bin').write_bytes(b'\x00before')
            runtime.common.comparison_grade.BASE.initialize(project)
            (project / '.git/info/exclude').write_text('.fr\nchange.patch\n')
            (project / 'tracked.txt').write_text('after\n')
            (project / 'gone.txt').unlink()
            (project / 'binary.bin').write_bytes(b'\x00after')
            executable = project / 'new script.sh'
            executable.write_text('#!/bin/sh\nexit 0\n')
            executable.chmod(0o755)
            (project / 'new\nfile.txt').write_text('new file\n')
            (project / '.fr').mkdir()
            (project / '.fr/scratch').write_text('ignored scratch data\n')
            git = project / '.git'
            before = {p.relative_to(git): p.read_bytes() for p in git.rglob('*') if p.is_file()}
            modes = {p: p.stat().st_mode & 0o777 for p in [git, *git.rglob('*')]}
            try:
                for p, mode in modes.items():
                    p.chmod(mode & ~0o222)
                subprocess.run(['/bin/bash', '-euo', 'pipefail', '-c', runtime.patch_script()],
                               cwd=project, capture_output=True, check=True, timeout=10)
                self.assertEqual(before, {p.relative_to(git): p.read_bytes() for p in git.rglob('*') if p.is_file()})
            finally:
                for p, mode in modes.items():
                    p.chmod(mode)
            self.assertNotIn(b'ignored scratch data', (project / 'change.patch').read_bytes())
            receiver = Path(temporary) / 'receiver'
            runtime.common.checkout(project, receiver)
            runtime.common.comparison_grade.BASE.git(receiver, 'apply', str(project / 'change.patch'))
            self.assertEqual(runtime.common.sources(receiver), runtime.common.sources(project))

    def test_all_24_admissions_and_their_resource_reserve_are_required(self):
        schedule = plan.prepare(ROOT, 'P5-initial')
        binaries = {name: {'sha256': name + '-hash'} for name in ('fr', 'codex', 'opencode2')}
        checkers = {name: {'sha256': name + '-hash'} for name in ('python', 'lean', 'lake', 'leanc')}
        components = {'codex-code-mode-host': {'sha256': 'code-mode-hash'}}
        seeds = {task: {'receipt': {'archive_sha256': task + '-hash'}} for task in schedule['requirements']['tasks']}
        with tempfile.TemporaryDirectory() as temporary:
            guard = Path(temporary) / 'guard.py'
            guard.write_text('guard')
            records = {}
            for profile, settings in schedule['profiles'].items():
                for task in seeds:
                    for setup in ('files', 'fr'):
                        key = profile + '/' + task + '/' + setup
                        records[key] = {'passed': True, 'complete_workflow': True, 'session_accounting': True,
                            'independent_patch_replay': True, 'study': 'P5-initial', 'profile': profile,
                            'task': task, 'setup': setup, 'environment': 'local-workstation', 'live_model_calls': 0, 'upstream_forwarding': False,
                            'scripted_requests': 2, 'scripted_errors': 0, 'implementation': {'fixed': 'input'},
                            'qualified_run': '123', 'archive_sha256': seeds[task]['receipt']['archive_sha256'],
                            'fr_sha256': binaries['fr']['sha256'], 'client_sha256': binaries[settings['client']]['sha256'],
                            'client_component_sha256': ({'codex-code-mode-host': 'code-mode-hash'} if settings['client'] == 'codex' else {}),
                            'guard_sha256': runtime.common.digest(guard), 'client_context_reserve_bytes': runtime.RESERVE_BYTES,
                            'checker_sha256': {key: checkers[key]['sha256'] for key in ('lean', 'lake', 'leanc')},
                            'python_runtime': {'executable_sha256': checkers['python']['sha256'],
                                'requirements_sha256': runtime.common.digest(native.NATIVE_REQUIREMENTS),
                                'packages': native.server_packages()},
                            'resources': {'limits': {'wall_seconds': 60, 'rss_bytes': plan.task_limits(task, admission=True)['rss_bytes'], 'cpu_seconds': 25,
                                'disk_bytes': 67108864, 'transcript_bytes': 131072}, 'exit_code': 0, 'stop_reason': None,
                                'monitor_error': None, 'launch_error': None, 'elapsed_seconds': 10,
                                'sampled_aggregate_rss_bytes': 500000000, 'sampled_cpu_seconds': 3,
                                'sampled_disk_growth_bytes': 1000, 'transcript_bytes': 1000}}
            with patch.object(selected_guarded, 'GUARD', guard), \
                    patch.object(local, 'implementation_bindings', return_value={'fixed': 'input'}):
                def validate(rows):
                    return runtime.validate_receipts(rows, binaries, seeds, '123', 'P5-initial', checkers, components)
                self.assertEqual(validate(records)['admitted_combinations'], 24)
                proof_key = next(key for key in records if '/clamp-proof/' in key)
                proof = records[proof_key]
                proof['resources']['sampled_aggregate_rss_bytes'] = plan.PROOF_RSS_BYTES - runtime.RESERVE_BYTES
                self.assertEqual(validate(records)['admitted_combinations'], 24)
                for peak, ceiling in ((plan.PROOF_RSS_BYTES - runtime.RESERVE_BYTES + 1, plan.PROOF_RSS_BYTES),
                                      (500000000, 805306368)):
                    changed = copy.deepcopy(records)
                    changed[proof_key]['resources']['sampled_aggregate_rss_bytes'] = peak
                    changed[proof_key]['resources']['limits']['rss_bytes'] = ceiling
                    with self.subTest(peak=peak, ceiling=ceiling), self.assertRaises(ValueError):
                        validate(changed)
                key = next(iter(records))
                missing = copy.deepcopy(records)
                missing.pop(key)
                with self.assertRaisesRegex(ValueError, 'all 24'):
                    validate(missing)
                for field, value in (('session_accounting', False), ('environment', 'github-hosted'), ('task', 'another-task'),
                                     ('implementation', {}), ('archive_sha256', 'stale'),
                                     ('client_sha256', 'stale'), ('client_component_sha256', {}), ('client_context_reserve_bytes', 0)):
                    changed = copy.deepcopy(records)
                    changed[key][field] = value
                    with self.subTest(field=field), self.assertRaises(ValueError):
                        validate(changed)
                for value in (805306368, True, -1, float('nan')):
                    changed = copy.deepcopy(records)
                    changed[key]['resources']['sampled_aggregate_rss_bytes'] = value
                    with self.subTest(rss=value), self.assertRaises(ValueError):
                        validate(changed)


if __name__ == '__main__':
    unittest.main()
