#!/usr/bin/env python3
"""Check that the comparison counts agreement and names each miss by its form."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).with_name('real-repository-compare.py')

SOURCE = '''class Box:
    def __init__(self, value):
        self.value = value

    @property
    def size(self):
        return measure(self.value)

    def grow(self):
        return self.widen()

    def widen(self):
        return apply(double, self.value)


def measure(value):
    return len(value)


def apply(step, value):
    return step(value)


def double(value):
    return value * 2
'''

LINES = {'Box.__init__': 2, 'Box.size': 6, 'Box.grow': 9, 'Box.widen': 12,
         'measure': 16, 'apply': 20, 'double': 24}
FIRST = dict(LINES, **{'Box.size': 5})


def place(name):
    return {'file': 'pkg/core.py', 'name': name, 'line': FIRST[name]}


def call(origin, line, target):
    return {'from': place(origin), 'at': line, 'to': place(target)}


TRACE = {
    'tests_passed': True,
    'ran': [place(name) for name in LINES] + [{'file': 'pkg/core.py', 'name': '<lambda>', 'line': 30}],
    'calls': [
        call('Box.size', 7, 'measure'),
        call('Box.grow', 10, 'Box.widen'),
        call('Box.widen', 13, 'apply'),
        call('apply', 21, 'double'),
        call('Box.grow', 10, 'Box.size'),
        {'from': {'file': 'pkg/core.py', 'name': 'Box.widen.<locals>.<lambda>', 'line': 13},
         'at': 13, 'to': place('double')},
        {'from': {'file': 'pkg/core.py', 'name': '<module>', 'line': 1}, 'at': 20, 'to': place('measure')},
        {'from': {'file': 'pkg/core.py', 'name': 'Box', 'line': 1}, 'at': 9, 'to': place('measure')},
    ],
}


def node(name):
    return {'id': list(LINES).index(name), 'name': name, 'file': 'pkg/core.py', 'line': LINES[name]}


def edge(origin, target, kind):
    return {'from': node(origin)['id'], 'to': node(target)['id'], 'origin': kind}


def compared(edges, unused=(), unreachable=(), absent=(), unused_parameters=()):
    with tempfile.TemporaryDirectory() as held:
        root = Path(held)
        (root / 'pkg').mkdir()
        (root / 'pkg/core.py').write_text(SOURCE)
        graph = {'nodes': [node(name) for name in LINES if name not in absent], 'edges': edges}
        listed = [{'name': name, 'file': str(root.resolve() / 'pkg/core.py'), 'line': LINES[name],
                   'kind': 'function'} for name in unused]
        listed += [{'name': 'value', 'file': str(root.resolve() / 'pkg/core.py'),
                    'line': LINES[name], 'kind': 'parameter'} for name in unused_parameters]
        orphans = [{'name': name, 'file': str(root.resolve() / 'pkg/core.py')}
                   for name in unreachable]
        inputs = {'trace': TRACE, 'graph': graph, 'unused': {'unused': listed},
                  'unreachable': orphans}
        command = [sys.executable, '-B', str(TOOL), '--root', str(root),
                   '--output', str(root / 'out.json')]
        for name, value in inputs.items():
            (root / f'{name}.json').write_text(json.dumps(value))
            command += [f'--{name}', str(root / f'{name}.json')]
        subprocess.run(command, check=True, capture_output=True, text=True)
        return json.loads((root / 'out.json').read_text())


class Comparison(unittest.TestCase):
    def test_a_complete_graph_agrees_on_every_recorded_call(self):
        edges = [edge('Box.size', 'measure', 'resolved'), edge('Box.grow', 'Box.widen', 'resolved'),
                 edge('Box.widen', 'apply', 'resolved'), edge('apply', 'double', 'function-reference'),
                 edge('Box.grow', 'Box.size', 'implied'), edge('measure', 'double', 'resolved')]
        result = compared(edges)
        self.assertEqual(result['calls']['recorded'], 6)
        self.assertEqual(result['calls']['outside_functions'], 2)
        self.assertEqual(result['calls']['rate'], round(5 / 6, 4))
        self.assertEqual(result['calls']['agreed_by_origin'],
                         {'function-reference': 1, 'implied': 1, 'resolved': 3})
        self.assertEqual(result['calls']['reported_and_not_exercised'], 1)
        self.assertEqual(result['functions']['other_code_that_ran'], 1)
        self.assertEqual(result['unused']['rate'], 1.0)

    def test_each_missing_call_gets_the_form_that_explains_it(self):
        result = compared([edge('Box.size', 'measure', 'resolved')], absent=('Box.widen',))
        found = {(miss['from']['name'], miss['to']['name']): miss['class']
                 for miss in result['calls']['misses']}
        self.assertEqual(found, {
            ('Box.grow', 'Box.widen'): 'function absent from the graph',
            ('Box.widen', 'apply'): 'function absent from the graph',
            ('apply', 'double'): 'name absent at the call site',
            ('Box.grow', 'Box.size'): 'property',
            ('Box.widen', 'double'): 'function absent from the graph',
        })
        self.assertEqual(result['calls']['rate'], round(1 / 6, 4))
        self.assertEqual(result['functions']['absent'],
                         [{'file': 'pkg/core.py', 'name': 'Box.widen', 'line': 12}])

    def test_a_call_site_form_separates_receivers_from_passed_names(self):
        trace_only = compared([])
        found = {(miss['from']['name'], miss['to']['name']): miss['class']
                 for miss in trace_only['calls']['misses']}
        self.assertEqual(found[('Box.grow', 'Box.widen')], 'method on self')
        self.assertEqual(found[('Box.widen', 'apply')], 'call by plain name')
        self.assertEqual(found[('Box.size', 'measure')], 'call by plain name')

    def test_a_function_that_ran_and_is_listed_as_unused_is_a_miss(self):
        result = compared([], unused=('double',), unreachable=('Box.size', 'measure'))
        self.assertEqual([miss['name'] for miss in result['unused']['misses']], ['double'])
        self.assertEqual(result['unused']['agreed'], 6)
        self.assertEqual(result['unreachable']['classes'], {'property': 1, 'function': 1})

    def test_an_unused_parameter_on_the_line_of_a_function_is_not_that_function(self):
        result = compared([], unused_parameters=('double', 'measure'))
        self.assertEqual(result['unused']['misses'], [])


if __name__ == '__main__':
    unittest.main()
