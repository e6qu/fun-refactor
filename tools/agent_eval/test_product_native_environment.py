"""Sandbox diagnostics must preserve failure without changing host policy."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from . import product_native_environment as diagnostic


class NativeEnvironmentTests(unittest.TestCase):
    def test_probe_preserves_failure_and_uses_the_workspace_sandbox_without_credentials(self):
        for exit_code, stdout in ((1, b''), (0, b''), (0, b'FR_SANDBOX_READY\n')):
            with self.subTest(exit_code=exit_code, stdout=stdout), tempfile.TemporaryDirectory() as temporary:
                output = Path(temporary) / 'probe'
                binary = Path(temporary) / 'codex'
                binary.write_bytes(b'pinned client')
                (binary.parent / 'codex-resources').mkdir()
                (binary.parent / 'codex-resources/bwrap').write_bytes(b'pinned sandbox resource')
                def run(command, stdin, out, err, directory, *, env, **limits):
                    self.assertEqual(command[1:4], ['sandbox', '--permission-profile', ':workspace'])
                    self.assertEqual(command[-4:-2], ['-c', diagnostic.CHECK])
                    self.assertEqual(command[-2], str(output / 'outside-canary'))
                    self.assertEqual(stdin, b'')
                    self.assertNotIn('OPENAI_API_KEY', env)
                    self.assertNotIn('GITHUB_TOKEN', env)
                    self.assertEqual(env['CODEX_HOME'], str(output / 'home/.codex'))
                    out.write(stdout)
                    err.write(b'fixed sandbox diagnostic')
                    if stdout:
                        (output / 'project/inside-canary').write_bytes(b'allowed')
                    return {'exit_code': exit_code, 'stop_reason': None}
                with patch.dict(diagnostic.os.environ, GITHUB_ACTIONS='true', GITHUB_RUN_ID='123',
                                GITHUB_SHA='a' * 40, OPENAI_API_KEY='never copy', GITHUB_TOKEN='never copy'), \
                        patch.object(diagnostic.sys, 'platform', 'linux'), \
                        patch.object(diagnostic.host, 'run', side_effect=run):
                    if exit_code or not stdout:
                        with self.assertRaisesRegex(ValueError, 'cannot start'):
                            diagnostic.probe(binary, output)
                    else:
                        self.assertTrue(diagnostic.probe(binary, output)['passed'])
                summary = json.loads((output / 'summary.json').read_text())
                self.assertEqual(summary['passed'], exit_code == 0 and bool(stdout))
                self.assertFalse(summary['local_admission'])
                self.assertEqual(summary['live_model_calls'], 0)
                self.assertEqual((output / 'sandbox.stderr').read_bytes(), b'fixed sandbox diagnostic')

    def test_workstation_cannot_launch_hosted_diagnostics(self):
        with patch.object(diagnostic.sys, 'platform', 'darwin'), patch.object(diagnostic.host, 'run') as run:
            with self.assertRaisesRegex(ValueError, 'Linux GitHub runner'):
                diagnostic.probe(Path('/client'), Path('/output'))
        run.assert_not_called()

    def test_sandbox_resource_is_pinned_and_installed_next_to_its_matching_client(self):
        with tempfile.TemporaryDirectory() as temporary:
            binary = Path(temporary) / 'codex'
            def install(entry, destination):
                self.assertEqual(entry['digest']['value'],
                                 '60cd1c139823eabac2e4544cc75081d02af5100cfd276efa378dd48a123e109d')
                self.assertEqual(destination, binary.parent / 'codex-resources')
                destination.mkdir()
                path = destination / entry['executable']
                path.write_bytes(b'archive identity already checked by the shared installer')
                return path
            with patch.dict(diagnostic.os.environ, GITHUB_ACTIONS='true'), \
                    patch.object(diagnostic.sys, 'platform', 'linux'), \
                    patch.object(diagnostic.packages, 'install', side_effect=install) as installer:
                with self.assertRaisesRegex(ValueError, 'match the pinned Codex release'):
                    diagnostic.install_sandbox(binary, {'version': 'other'})
                installer.assert_not_called()
                digest = diagnostic.install_sandbox(binary, {'version': '0.164.0'})
                self.assertEqual(digest, diagnostic.common.digest(binary.parent / 'codex-resources/bwrap'))

    def test_namespace_profile_is_scoped_and_removed_after_a_failed_probe(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            binary = root / 'codex'
            binary.write_bytes(b'client')
            (root / 'codex-resources').mkdir()
            (root / 'codex-resources/bwrap').write_bytes(b'sandbox')
            calls = []
            def run(argv, **kwargs):
                calls.append(argv)
                self.assertEqual(set(kwargs['env']), {'PATH', 'LANG'})
                return diagnostic.subprocess.CompletedProcess(argv, 0, b'', b'')
            with patch.dict(diagnostic.os.environ, GITHUB_ACTIONS='true', RUNNER_ENVIRONMENT='github-hosted',
                            RUNNER_TEMP=str(root)), patch.object(diagnostic.sys, 'platform', 'linux'), \
                    patch.object(diagnostic.subprocess, 'run', side_effect=run):
                with self.assertRaisesRegex(ValueError, 'original failure'):
                    with diagnostic.sandbox_policy(binary, root / 'policy'):
                        text = (root / 'policy/sandbox.apparmor').read_text()
                        self.assertIn('"' + str(binary) + '" flags=(unconfined)', text)
                        self.assertIn('"' + str(root / 'codex-resources/bwrap') + '"', text)
                        self.assertEqual(text.count('userns,'), 2)
                        self.assertNotIn('*', text)
                        raise ValueError('original failure')
                self.assertEqual([argv[3] for argv in calls], ['-r', '-R'])
                record = json.loads((root / 'policy/policy.json').read_text())
                self.assertTrue(record['loaded'] and record['removed'])
                with patch.dict(diagnostic.os.environ, RUNNER_ENVIRONMENT='self-hosted'):
                    with self.assertRaisesRegex(ValueError, 'disposable'):
                        diagnostic.profile_text(binary)
                with patch.dict(diagnostic.os.environ, RUNNER_TEMP=str(root / 'elsewhere')):
                    with self.assertRaisesRegex(ValueError, 'exact installed paths'):
                        diagnostic.profile_text(binary)


if __name__ == '__main__':
    unittest.main()
