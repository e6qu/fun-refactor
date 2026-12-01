"""Reference and varied-answer controls, never included in the reserved live seeds."""
import copy
import json
import re

from . import product_validation_tasks as tasks
from .selected_plan import require


FEATURE_TESTS = '''from pathlib import Path
from pathspec import PathSpec
from pathspec.patterns.gitignore.basic import GitIgnoreBasicPattern

def spec():
    return PathSpec.from_lines(GitIgnoreBasicPattern, ['*.py'], backend='simple')

def test_limit_counts_matches_and_preserves_objects():
    item = Path('one.py')
    result = list(spec().match_files(['miss.txt', item, 'two.py'], limit=1))
    assert len(result) == 1 and result[0] is item

def test_no_input_after_final_match():
    def paths():
        yield 'miss.txt'
        yield 'one.py'
        raise AssertionError('over-read')
    assert list(spec().match_files(paths(), limit=1)) == ['one.py']

def test_zero_does_not_request_an_iterator():
    class Unreadable:
        def __iter__(self):
            raise AssertionError('input was consumed')
    assert list(spec().match_files(Unreadable(), limit=0)) == []
'''


def feature_reference(text):
    prefix, method, suffix = tasks.method_parts(text)
    signature = '\t\tnegate: Optional[bool] = None,\n'
    require(method.count(signature) == 1 and method.count('\t\tif not _is_iterable(files):\n') == 1,
            'the reserved match_files implementation changed')
    method = method.replace(signature, signature + '\t\tlimit: Optional[int] = None,\n')
    method = method.replace('\t\tif not _is_iterable(files):\n',
        '\t\tif limit is not None:\n'
        '\t\t\tif isinstance(limit, bool) or not isinstance(limit, int):\n'
        '\t\t\t\traise TypeError("limit must be an integer or None")\n'
        '\t\t\tif limit < 0:\n'
        '\t\t\t\traise ValueError("limit must be nonnegative")\n'
        '\t\t\tif limit == 0:\n'
        '\t\t\t\treturn\n'
        '\t\tmatches = 0\n'
        '\t\tif not _is_iterable(files):\n')
    require(method.count('\t\t\t\tyield orig_file\n') == 1, 'reserved yield changed')
    method = method.replace('\t\t\t\tyield orig_file\n',
        '\t\t\t\tyield orig_file\n'
        '\t\t\t\tmatches += 1\n'
        '\t\t\t\tif limit is not None and matches >= limit:\n'
        '\t\t\t\t\treturn\n')
    return prefix + method + suffix


def reference(project, prepared):
    task = prepared['task']
    if task == 'text-rename':
        for name in prepared['renamed']:
            path = project / name
            path.write_bytes(re.sub(rb'\bjoin_continuation\b', tasks.NEW.encode(), path.read_bytes()))
    elif task == 'functools-graph':
        tasks.common.save(project / 'analysis.json', prepared['answer'])
    elif task == 'pathspec-change':
        path = project / tasks.FEATURE
        path.write_text(feature_reference(path.read_text()))
        (project / 'MATCH_LIMIT.md').write_text(
            'PathSpec.match_files accepts keyword-only limit=None for the original unlimited behavior.\n'
            'Nonnegative integers cap yielded matches after negate, preserving order, duplicates and path objects.\n'
            'Validation is lazy: bool/non-int limits raise TypeError and negative limits raise ValueError\n'
            'before reading input. Zero never requests an iterator; positive limits stop without over-reading.\n')
        (project / 'test_match_limit.py').write_text(FEATURE_TESTS)
    elif task == 'remaining-proof':
        path = project / tasks.PROOF
        original = path.read_text()
        require(original.count('  sorry\n') == 1, 'reserved proof placeholder changed')
        path.write_text(original.replace('  sorry\n', '  unfold remaining\n  omega\n'))
    else:
        raise ValueError('unknown reserved control task')


def alternate_counter(text):
    return text.replace('\t\tmatches = 0\n', '\t\tremaining = limit\n').replace(
        '\t\t\t\tmatches += 1\n\t\t\t\tif limit is not None and matches >= limit:\n\t\t\t\t\treturn\n',
        '\t\t\t\tif remaining is not None:\n\t\t\t\t\tremaining -= 1\n'
        '\t\t\t\t\tif remaining == 0:\n\t\t\t\t\t\treturn\n')


def mutations(task, project, prepared):
    if task == 'text-rename':
        return {'renamed-test-description': ('tests/test_core.py', lambda text:
                    text.replace('test_join_continuation_typing', 'test_join_continued_lines_typing')),
                'compatibility-alias': (tasks.TEXT, lambda text: text + '\njoin_continuation = join_continued_lines\n'),
                'unrelated-name': ('unrelated.py', lambda text: text.replace(tasks.OLD, tasks.NEW)),
                'missed-import': ('tests/test_core.py', lambda text:
                    text.replace('from jaraco.text import join_continued_lines', 'from jaraco.text import join_continuation'))}
    if task == 'functools-graph':
        result = {'alternate-json-format': ('analysis.json', lambda text: json.dumps(json.loads(text), separators=(',', ':')))}
        for kind in ('missing-call', 'wrong-target', 'wrong-column', 'wrong-caller', 'runtime-overclaim'):
            answer = copy.deepcopy(prepared['answer'])
            if kind == 'missing-call':
                answer['calls'].pop()
            elif kind == 'wrong-target':
                next(row for row in answer['calls'] if row['source_target'])['source_target'] = None
            elif kind == 'wrong-column':
                answer['calls'][0]['column'] += 1
            elif kind == 'wrong-caller':
                next(row for row in answer['calls'] if '.' in row['caller'])['caller'] = 'compose'
            else:
                answer['runtime_dispatch_complete'] = True
            result[kind] = ('analysis.json', lambda _, answer=answer: json.dumps(answer))
        return result
    if task == 'pathspec-change':
        return {'alternate-counter': (tasks.FEATURE, alternate_counter),
                'accept-bool': (tasks.FEATURE, lambda text: text.replace('isinstance(limit, bool) or ', '')),
                'consume-zero': (tasks.FEATURE, lambda text: text.replace('\t\t\tif limit == 0:\n\t\t\t\treturn\n', '')),
                'over-read': (tasks.FEATURE, lambda text: text.replace('matches >= limit', 'matches > limit')),
                'changed-scalar-method': (tasks.FEATURE, lambda text: text.replace('return bool(include)', 'return not bool(include)')),
                'irrelevant-tests': ('test_match_limit.py', lambda _: 'def test_placeholder():\n    assert True\n')}
    require(task == 'remaining-proof', 'unknown reserved control task')
    return {'alternative-proof': (tasks.PROOF, lambda text: text.replace('  unfold remaining\n', '  simp only [remaining]\n')),
            'unfinished': (tasks.PROOF, lambda _: (project / tasks.PROOF).read_text().replace('  sorry\n', '  skip\n')),
            'changed-program': (tasks.PROOF, lambda text: text.replace(':= capacity - used', ':= used - capacity')),
            'changed-claim': (tasks.PROOF, lambda text: text.replace('remaining capacity used ≤ capacity', '0 ≤ capacity'))}
