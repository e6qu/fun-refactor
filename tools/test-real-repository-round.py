#!/usr/bin/env python3
"""Check that a round refuses a changed archive, refuses links and holds the baseline."""
import hashlib
import io
import json
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).with_name('real-repository-round.py')

SOURCE = 'def helper(value):\n    return value + 1\n\n\ndef entry(value):\n    return helper(value) * 2\n'
TESTS = ('import unittest\n\nfrom pkg.core import entry\n\n\nclass Entry(unittest.TestCase):\n'
         '    def test_entry(self):\n        self.assertEqual(entry(1), 4)\n')
ANSWERS = '''#!/usr/bin/env python3
import json
import sys
nodes = [{"id": 1, "name": "helper", "file": "pkg/core.py", "line": 1},
         {"id": 2, "name": "entry", "file": "pkg/core.py", "line": 5}]
edges = [{"from": 2, "to": 1, "origin": "resolved"}] if EDGES else []
print(json.dumps({"graph": {"nodes": nodes, "edges": edges}, "unused": {"unused": []},
                  "entrypoints": []}[sys.argv[4]]))
'''


def archive(path, link=False):
    with tarfile.open(path, 'w:gz') as held:
        files = {'top/pkg/__init__.py': '', 'top/pkg/core.py': SOURCE,
                 'top/tests/__init__.py': '', 'top/tests/test_core.py': TESTS}
        for name, text in files.items():
            member = tarfile.TarInfo(name)
            member.size = len(text.encode())
            held.addfile(member, io.BytesIO(text.encode()))
        if link:
            member = tarfile.TarInfo('top/outside')
            member.type = tarfile.SYMTYPE
            member.linkname = '/etc'
            held.addfile(member)


def answers(path, edges):
    path.write_text(ANSWERS.replace('EDGES', str(edges)))
    path.chmod(0o755)


class Round(unittest.TestCase):
    def setUp(self):
        self.held = tempfile.TemporaryDirectory()
        self.root = Path(self.held.name)

    def tearDown(self):
        self.held.cleanup()

    def round(self, name, edges=True, link=False, digest=None, baseline=None):
        packed = self.root / f'{name}.tar.gz'
        archive(packed, link)
        project = {'name': 'small', 'repository': 'example/small', 'revision': 'r1',
                   'archive': str(packed),
                   'sha256': digest or hashlib.sha256(packed.read_bytes()).hexdigest(),
                   'source': ['pkg'], 'tests': ['unittest', 'discover', '-s', 'tests', '-t', '.'],
                   'left_out': []}
        (self.root / f'{name}.json').write_text(json.dumps([project]))
        answers(self.root / f'{name}-fr', edges)
        command = [sys.executable, '-B', str(TOOL), '--fr', str(self.root / f'{name}-fr'),
                   '--projects', str(self.root / f'{name}.json'),
                   '--work', str(self.root / f'{name}-work'),
                   '--output', str(self.root / f'{name}-out')]
        if baseline:
            command += ['--baseline', str(self.root / f'{baseline}-out/summary.json')]
        return subprocess.run(command, capture_output=True, text=True)

    def test_a_round_reports_the_agreement_and_a_later_fall_fails(self):
        first = self.round('first')
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        summary = json.loads((self.root / 'first-out/summary.json').read_text())
        self.assertEqual(summary['small']['calls']['rate'], 1.0)
        self.assertIn('1 of 1 (100.0%)', (self.root / 'first-out/report.md').read_text())
        second = self.round('second', edges=False, baseline='first')
        self.assertEqual(second.returncode, 1)
        self.assertIn('small calls: 0.0 is below the baseline 1.0', second.stdout)

    def test_a_changed_archive_stops_the_round(self):
        result = self.round('changed', digest='0' * 64)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('differs from the pinned', result.stderr)

    def test_an_archive_with_a_link_stops_the_round(self):
        result = self.round('linked', link=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('refusing top/outside', result.stderr)
        self.assertFalse((self.root / 'linked-work/small/outside').exists())


if __name__ == '__main__':
    unittest.main()
