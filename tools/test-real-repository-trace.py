#!/usr/bin/env python3
"""Check that the recorder reports the calls a small project's tests make."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).with_name('real-repository-trace.py')

SOURCE = '''def helper(value):
    return value + 1


def entry(value):
    return helper(value) * 2


def idle():
    return 0
'''

TESTS = '''import colorsys
import unittest

from pkg.core import entry


class Entry(unittest.TestCase):
    def test_entry(self):
        self.assertEqual(entry(1), {expected})

    def test_a_standard_module_keeps_its_name(self):
        self.assertEqual(colorsys.rgb_to_hsv(0, 0, 0), (0.0, 0.0, 0))
'''


def record(expected):
    with tempfile.TemporaryDirectory() as held:
        root = Path(held)
        (root / 'pkg').mkdir()
        (root / 'tests').mkdir()
        (root / 'pkg/__init__.py').write_text('')
        (root / 'pkg/core.py').write_text(SOURCE)
        (root / 'pkg/colorsys.py').write_text('')
        (root / 'tests/test_core.py').write_text(TESTS.format(expected=expected))
        output = root / 'record.json'
        done = subprocess.run(
            [sys.executable, '-B', str(TOOL), '--root', str(root), '--source', 'pkg',
             '--output', str(output), 'unittest', 'discover', '-s', 'tests'],
            capture_output=True, text=True)
        return done.returncode, json.loads(output.read_text())


class Recorder(unittest.TestCase):
    def test_it_records_the_functions_that_ran_and_their_calls(self):
        status, found = record(4)
        self.assertEqual(status, 0)
        self.assertTrue(found['tests_passed'])
        ran = {one['name'] for one in found['ran']}
        self.assertLessEqual({'entry', 'helper'}, ran)
        self.assertNotIn('idle', ran)
        calls = {(call['from']['name'], call['to']['name'], call['at']) for call in found['calls']}
        self.assertIn(('entry', 'helper', 6), calls)
        self.assertTrue(all(one['file'].startswith('pkg/') for one in found['ran']))

    def test_a_failing_suite_is_reported_and_still_recorded(self):
        status, found = record(5)
        self.assertEqual(status, 1)
        self.assertFalse(found['tests_passed'])
        self.assertIn('helper', {one['name'] for one in found['ran']})


if __name__ == '__main__':
    unittest.main()
