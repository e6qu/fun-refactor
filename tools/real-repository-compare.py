#!/usr/bin/env python3
"""Compare what a project's tests did with what fr says about the same project."""
import argparse
import ast
import json
import os
import sys
from collections import Counter
from pathlib import Path

PROPERTY = {'property', 'cached_property', 'setter', 'getter', 'deleter'}
CONSTRUCTOR = {'__init__', '__new__', '__post_init__'}


class Function:
    def __init__(self, file, node, qualified, nested, owner):
        self.file = file
        self.name = node.name
        self.qualified = qualified
        self.line = node.lineno
        self.first = min([node.lineno] + [mark.lineno for mark in node.decorator_list])
        self.end = node.end_lineno
        self.nested = nested
        self.owner = owner
        self.marks = [last_name(mark) for mark in node.decorator_list]

    def shown(self):
        return {'file': self.file, 'name': self.qualified, 'line': self.line}

    def form(self):
        if PROPERTY & set(self.marks):
            return 'property'
        if self.name in CONSTRUCTOR:
            return 'constructor'
        if self.name.startswith('__') and self.name.endswith('__'):
            return 'special method'
        if self.nested:
            return 'nested function'
        if self.marks:
            return 'decorated function'
        return 'method' if self.owner else 'function'


def last_name(node):
    if isinstance(node, ast.Call):
        return last_name(node.func)
    if isinstance(node, ast.Attribute):
        return node.attr
    if isinstance(node, ast.Name):
        return node.id
    return ''


class Source:
    def __init__(self, root, file):
        self.tree = ast.parse((root / file).read_text(encoding='utf-8'))
        self.functions = []
        self.walk(file, self.tree, [], False, False)
        self.by_first = {(one.first, one.name): one for one in self.functions}

    def walk(self, file, node, names, nested, owner):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef)):
                qualified = '.'.join(names + [child.name])
                self.functions.append(Function(file, child, qualified, nested, owner))
                self.walk(file, child, names + [child.name], True, False)
            elif isinstance(child, ast.ClassDef):
                self.walk(file, child, names + [child.name], nested, True)
            else:
                self.walk(file, child, names, nested, owner)

    def recorded(self, name, line):
        return self.by_first.get((line, name.rsplit('.', 1)[-1]))

    def around(self, line):
        inside = [one for one in self.functions if one.first <= line <= one.end]
        return max(inside, key=lambda one: one.first, default=None)

    def site(self, line, callee):
        called, receivers, named = False, set(), False
        for node in ast.walk(self.tree):
            if not hasattr(node, 'lineno') or not node.lineno <= line <= node.end_lineno:
                continue
            if isinstance(node, ast.Call) and last_name(node.func) == callee:
                called = True
                receivers.add(receiver(node.func))
            if isinstance(node, (ast.Name, ast.Attribute)) and last_name(node) == callee:
                named = named or node.lineno == line
        if called:
            return sorted(receivers)[0]
        return 'name passed as a value' if named else 'name absent at the call site'


def receiver(function):
    if isinstance(function, ast.Name):
        return 'call by plain name'
    held = function.value
    if isinstance(held, ast.Name) and held.id in ('self', 'cls'):
        return 'method on self'
    if isinstance(held, ast.Call) and last_name(held.func) == 'super':
        return 'method on super'
    return 'method on another receiver'


def load(path):
    return json.loads(Path(path).read_text(encoding='utf-8'))


def compare(root, trace, graph, unused, unreachable):
    sources = {}

    def source(file):
        if file not in sources:
            sources[file] = Source(root, file)
        return sources[file]

    def relative(file):
        file = Path(file)
        return os.path.relpath(file, root) if file.is_absolute() else str(file)

    nodes = {node['id']: (relative(node['file']), node['line']) for node in graph['nodes']}
    known = set(nodes.values())
    origins = {}
    for edge in graph['edges']:
        pair = (nodes.get(edge['from']), nodes.get(edge['to']))
        origins.setdefault(pair, set()).add(edge['origin'])

    ran, other_code = {}, 0
    for entry in trace['ran']:
        found = source(entry['file']).recorded(entry['name'], entry['line'])
        if found is None:
            other_code += 1
        else:
            ran[(found.file, found.line)] = found

    pairs, outside = {}, 0
    for call in trace['calls']:
        callee = source(call['to']['file']).recorded(call['to']['name'], call['to']['line'])
        origin = source(call['from']['file'])
        caller = origin.recorded(call['from']['name'], call['from']['line'])
        if caller is None and call['from']['name'].endswith('>') and '<module>' not in call['from']['name']:
            caller = origin.around(call['at'])
        if callee is None or caller is None:
            outside += 1
            continue
        key = ((caller.file, caller.line), (callee.file, callee.line))
        pairs.setdefault(key, (caller, callee, call['at']))

    agreed, misses = Counter(), []
    for key, (caller, callee, line) in sorted(pairs.items()):
        if key in origins:
            agreed[' and '.join(sorted(origins[key]))] += 1
            continue
        if key[1] not in known or key[0] not in known:
            reason = 'function absent from the graph'
        elif callee.form() in ('property', 'constructor', 'special method'):
            reason = callee.form()
        else:
            reason = source(caller.file).site(line, callee.name)
            if reason == 'name absent at the call site' and callee.nested:
                reason = 'nested function reached without its name'
        misses.append({'from': caller.shown(), 'at': line, 'to': callee.shown(), 'class': reason})

    def listed(entries):
        by_line = {(relative(entry['file']), entry.get('line')) for entry in entries
                   if entry.get('kind', 'function') in ('function', 'method')}
        by_name = {(relative(entry['file']), entry['name']) for entry in entries}
        found = [one for key, one in sorted(ran.items())
                 if key in by_line or (one.file, one.qualified) in by_name]
        return [dict(one.shown(), **{'class': one.form()}) for one in found]

    absent = [one.shown() for key, one in sorted(ran.items()) if key not in known]
    recorded = set(pairs)
    project = {key for key in known if any(key[0] == one.file for one in ran.values())}
    unexercised = sum(1 for pair in origins
                      if pair not in recorded and pair[0] in project and pair[1] in project)
    wrongly_unused = listed(unused['unused'])
    wrongly_unreachable = listed(unreachable)

    def rate(good, total):
        return round(good / total, 4) if total else None

    return {
        'tests_passed': trace['tests_passed'],
        'functions': {
            'ran': len(ran), 'in_graph': len(ran) - len(absent),
            'rate': rate(len(ran) - len(absent), len(ran)), 'absent': absent,
            'other_code_that_ran': other_code,
        },
        'calls': {
            'recorded': len(pairs), 'agreed': sum(agreed.values()),
            'rate': rate(sum(agreed.values()), len(pairs)),
            'agreed_by_origin': dict(sorted(agreed.items())),
            'classes': dict(Counter(miss['class'] for miss in misses).most_common()),
            'misses': misses,
            'outside_functions': outside,
            'reported_and_not_exercised': unexercised,
        },
        'unused': {
            'ran': len(ran), 'agreed': len(ran) - len(wrongly_unused),
            'rate': rate(len(ran) - len(wrongly_unused), len(ran)),
            'classes': dict(Counter(one['class'] for one in wrongly_unused).most_common()),
            'misses': wrongly_unused,
        },
        'unreachable': {
            'ran': len(ran), 'agreed': len(ran) - len(wrongly_unreachable),
            'rate': rate(len(ran) - len(wrongly_unreachable), len(ran)),
            'classes': dict(Counter(one['class'] for one in wrongly_unreachable).most_common()),
            'misses': wrongly_unreachable,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', required=True, help='the project checkout')
    parser.add_argument('--trace', required=True, help='the recorder output')
    parser.add_argument('--graph', required=True, help='the output of fr --json graph')
    parser.add_argument('--unused', required=True, help='the output of fr --json unused')
    parser.add_argument('--unreachable', required=True,
                        help='the output of fr --json entrypoints --unreachable')
    parser.add_argument('--output', required=True, help='where to write the comparison')
    options = parser.parse_args()
    root = Path(options.root).resolve()
    result = compare(root, load(options.trace), load(options.graph), load(options.unused),
                     load(options.unreachable))
    Path(options.output).write_text(json.dumps(result, indent=1) + '\n')
    for part in ('functions', 'calls', 'unused', 'unreachable'):
        print(f"{part}: {result[part]['rate']}")
    return 0


if __name__ == '__main__':
    sys.exit(main())
