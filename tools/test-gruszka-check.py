#!/usr/bin/env python3
import copy
import io
import json
from pathlib import Path
import tempfile
import sys
import unittest
from unittest.mock import patch

import gruszka_check as checker


def package(root):
    root.mkdir()
    (root / 'lakefile.toml').write_text(checker.LAKEFILE)
    (root / 'lean-toolchain').write_text('leanprover/lean4:v4.28.0\n')
    (root / 'FrSpecs.lean').write_text('theorem identity (p : Prop) (h : p) : p := h\n')
    return root


def foundations():
    return {name: {name: {'kind': 'axiom', 'digest': 'c' * 64},
                   'Foundation': {'kind': 'inductive', 'digest': 'd' * 64}}
            for name in checker.policy()['allowed_axioms']}


class ListingProcess:
    def __init__(self, text, code=0):
        self.stdout = io.BytesIO(text.encode())
        self.code = code
        self.killed = False

    def poll(self):
        return self.code

    def wait(self):
        return self.code

    def kill(self):
        self.killed = True


class CheckerTests(unittest.TestCase):
    def test_verdict_capture_is_bounded_and_rejects_failed_processes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.assertEqual(checker.run([sys.executable, '-c', 'print("accepted")'],
                                        root, dict(checker.os.environ), capture=True), 'accepted\n')
            for code, message in [('print("x" * 100000)', 'exceeds 64 KiB'),
                                  ('import sys; sys.exit(2)', 'rejected')]:
                with self.subTest(code=code), self.assertRaisesRegex(ValueError, message):
                    checker.run([sys.executable, '-c', code], root, dict(checker.os.environ), capture=True)

    def test_snapshot_ignores_stale_builds_but_checks_orphan_modules(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = package(Path(temporary) / 'specs')
            (root / '.lake/build').mkdir(parents=True)
            (root / '.lake/build/stale.olean').write_bytes(b'old proof')
            (root / 'Orphan.lean').write_text('theorem bad : False := by trivial\n')
            (root / 'lake-manifest.json').write_text('{"packages":[]}')
            files, modules = checker.snapshot(root)
            self.assertEqual(modules, ['FrSpecs', 'Orphan'])
            self.assertNotIn('lake-manifest.json', files)
            self.assertFalse(any('.lake' in name for name in files))
            (root / 'FrSpecs.olean').write_bytes(b'bad')
            with self.assertRaisesRegex(ValueError, 'precompiled'):
                checker.snapshot(root)

    def test_snapshot_rejects_executable_configuration_dependencies_and_symlinks(self):
        for kind in ('lakefile', 'dependency', 'symlink', 'large', 'module-collision'):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as temporary:
                root = package(Path(temporary) / 'specs')
                if kind == 'lakefile':
                    (root / 'lakefile.lean').write_text('import Lake')
                elif kind == 'dependency':
                    (root / 'lake-manifest.json').write_text('{"packages":[{"name":"other"}]}')
                elif kind == 'symlink':
                    (root / 'alias.lean').symlink_to(root / 'FrSpecs.lean')
                elif kind == 'module-collision':
                    (root / 'Nested').mkdir()
                    (root / 'Nested/Orphan.lean').write_text('theorem valid : True := by trivial\n')
                    (root / 'Nested.Orphan.lean').write_text('theorem invalid : False := by trivial\n')
                else:
                    with (root / 'large.txt').open('wb') as stream:
                        stream.truncate(4 * 1024**2 + 1)
                with self.assertRaises(ValueError):
                    checker.snapshot(root)

    def test_unreadable_module_directory_cannot_disappear_from_snapshot(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = package(Path(temporary) / 'specs')
            hidden = root / 'Hidden'
            hidden.mkdir()
            (hidden / 'Orphan.lean').write_text('theorem invalid : False := by trivial\n')
            hidden.chmod(0)
            try:
                with self.assertRaises(PermissionError):
                    checker.snapshot(root)
            finally:
                hidden.chmod(0o700)

    def test_environment_excludes_search_path_and_loader_overrides(self):
        with patch.dict(checker.os.environ, {'PATH': '/bin', 'LEAN_PATH': '/wrong', 'LEAN_SYSROOT': '/wrong',
                        'ELAN_TOOLCHAIN': 'nightly', 'MIMALLOC_PURGE_DELAY': '0', 'LD_PRELOAD': '/bad',
                        'DYLD_FALLBACK_LIBRARY_PATH': '/bad', 'SK_TEST': 'yes', 'PYTHONPATH': '/bad'}, clear=True):
            env = checker.environment(Path('/lean'), Path('/project'))
        self.assertEqual(env['LEAN_NUM_THREADS'], '1')
        self.assertEqual(env['LEAN_PATH'], '/project/.lake/build/lib/lean')
        self.assertEqual(env['LEAN_SYSROOT'], '/lean')
        for name in ('LD_PRELOAD', 'DYLD_FALLBACK_LIBRARY_PATH', 'SK_TEST', 'PYTHONPATH', 'ELAN_TOOLCHAIN'):
            self.assertNotIn(name, env)

    def test_export_requires_exact_theorems_and_complete_listing(self):
        good = 'a' * 64 + ' thm Target\n' + 'b' * 64 + ' (kernel)\n1 declarations: 1 thm\n'
        with patch.object(checker.subprocess, 'Popen', return_value=ListingProcess(good)):
            self.assertEqual(checker.declaration_digests(['/susz'], Path('/work'), {}, ['Target']),
                             ('b' * 64, {'Target': 'a' * 64}, set()))
        for text, code in ((good.replace('thm Target', 'axiom Target'), 0),
                           (good.replace('Target', 'Other'), 0), (good, 1),
                           (good.splitlines()[0] + '\n' + good, 0),
                           (good.replace(' (kernel)', ''), 0), ('x' * 4097, 0)):
            with self.subTest(text=text[:80], code=code):
                with patch.object(checker.subprocess, 'Popen', return_value=ListingProcess(text, code)):
                    with self.assertRaises(ValueError):
                        checker.declaration_digests(['/susz'], Path('/work'), {}, ['Target'])

    def test_kernel_and_axiom_rejections_cannot_issue_a_receipt(self):
        for verdict, axioms in [('accepted (subset)\n', ''), ('', ''), ('accepted\n', 'sorryAx\n'),
                                ('accepted\n', 'Target.assumption\n')]:
            with patch.object(checker, 'run', side_effect=[verdict, axioms]), \
                    patch.object(checker, 'axiom_foundations', return_value=foundations()), \
                    patch.object(checker, 'declaration_digests', return_value=('b' * 64, {'Target': 'a' * 64}, set())):
                with self.assertRaises(ValueError):
                    checker.verify_export(Path('/export'), Path('/tools'), Path('/work'), {}, ['Target'])

    def test_approved_names_cannot_hide_changed_foundations(self):
        expected = foundations()['propext']
        good = ('a' * 64 + ' thm Target\n' + 'c' * 64 + ' axiom propext\n'
                + 'd' * 64 + ' inductive Foundation\n' + 'b' * 64 + ' (kernel)\n')
        with patch.object(checker.subprocess, 'Popen', return_value=ListingProcess(good)):
            self.assertEqual(checker.declaration_digests(['/susz'], Path('/work'), {}, ['Target'], expected)[2],
                             {'propext', 'Foundation'})
        for changed in (good.replace('c' * 64, 'e' * 64), good.replace('d' * 64, 'e' * 64),
                        good.replace('inductive Foundation', 'def Foundation')):
            with patch.object(checker.subprocess, 'Popen', return_value=ListingProcess(changed)):
                with self.assertRaisesRegex(ValueError, 'nonstandard axiom foundation'):
                    checker.declaration_digests(['/susz'], Path('/work'), {}, ['Target'], expected)
        with patch.object(checker, 'run', side_effect=['accepted\n', 'propext\n']), \
                patch.object(checker, 'axiom_foundations', return_value=foundations()), \
                patch.object(checker, 'declaration_digests', return_value=('b' * 64, {'Target': 'a' * 64}, {'propext'})):
            with self.assertRaisesRegex(ValueError, 'missing an approved axiom foundation'):
                checker.verify_export(Path('/export'), Path('/tools'), Path('/work'), {}, ['Target'])

    def test_tool_identity_detects_binary_manifest_and_helper_changes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'bin').mkdir()
            record = {'sources': checker.policy()['sources'], 'binaries': {}, 'helpers': {},
                      'axiom_foundations': foundations()}
            for name in record['sources']:
                (root / 'bin' / name).write_bytes(name.encode())
                record['binaries'][name] = checker.digest(root / 'bin' / name)
            for name in ('lean', 'lake'):
                (root / 'bin' / name).write_bytes(name.encode())
            record['helpers'] = {name: checker.digest(checker.HERE / name) for name in checker.HELPERS}
            manifest = root / 'bin/provenance.json'
            manifest.write_text(json.dumps(record))
            original = checker.tool_identity(root, root)
            self.assertEqual(original['sources'], record['sources'])
            (root / 'bin/gruszka').write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'binary changed'):
                checker.tool_identity(root, root)
            (root / 'bin/gruszka').write_bytes(b'gruszka')
            changed = copy.deepcopy(record)
            changed['helpers']['gruszka_check.py'] = '0' * 64
            manifest.write_text(json.dumps(changed))
            with self.assertRaisesRegex(ValueError, 'helper changed'):
                checker.tool_identity(root, root)
            changed = copy.deepcopy(record)
            changed['sources']['gruszka']['commit'] = '0' * 40
            manifest.write_text(json.dumps(changed))
            with self.assertRaisesRegex(ValueError, 'pinned sources'):
                checker.tool_identity(root, root)


if __name__ == '__main__':
    unittest.main()
