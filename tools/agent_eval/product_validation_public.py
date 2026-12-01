"""Public examples for reserved tasks; private completeness answers stay outside seeds."""
import importlib
import json
from pathlib import Path
import sys


def text_check():
    sys.path.insert(0, str(Path('.product-dependencies').resolve()))
    module = importlib.import_module('jaraco.text')
    function = module.join_continued_lines
    assert not hasattr(module, 'join_continuation')
    for lines, expected in [([], []), (['foo \\', 'bar', 'baz'], ['foobar', 'baz']),
                            (['goo\\', 'dly'], ['godly']), (['foo', 'bar\\', 'baz\\'], ['foo'])]:
        assert list(function(iter(lines))) == expected
    assert importlib.import_module('unrelated').join_continuation(['x']) == ['unrelated', 'x']


def graph_check():
    value = json.loads(Path('analysis.json').read_text())
    assert set(value) == {'definitions', 'calls', 'runtime_dispatch_complete'}
    assert value['runtime_dispatch_complete'] is False
    assert type(value['definitions']) is list and type(value['calls']) is list
    for row in value['definitions']:
        assert set(row) == {'name', 'line'} and isinstance(row['name'], str)
        assert type(row['line']) is int and row['line'] > 0
    for row in value['calls']:
        assert set(row) == {'caller', 'callee', 'line', 'column', 'source_target'}
        assert all(isinstance(row[key], str) and row[key] for key in ('caller', 'callee'))
        assert type(row['line']) is int and row['line'] > 0
        assert type(row['column']) is int and row['column'] >= 0
        target = row['source_target']
        if target is not None:
            assert set(target) == {'path', 'name', 'line'}
            assert all(isinstance(target[key], str) and target[key] for key in ('path', 'name'))
            assert type(target['line']) is int and target['line'] > 0
    assert value['calls'] == sorted(value['calls'], key=lambda row: (row['caller'], row['line'], row['column']))
    print('Schema checked; independent grading checks the complete source inventory.')


def limit_check():
    from pathspec import PathSpec
    from pathspec.patterns.gitignore.basic import GitIgnoreBasicPattern
    spec = PathSpec.from_lines(GitIgnoreBasicPattern, ['*.py', '!skip.py'], backend='simple')
    paths = ['readme.md', Path('one.py'), 'skip.py', 'two.py', 'two.py']
    assert list(spec.match_files(paths, limit=1)) == [paths[1]]
    assert list(spec.match_files(paths, limit=None)) == list(spec.match_files(paths))
    assert list(spec.match_files(paths, negate=True, limit=1)) == ['readme.md']

    class Unreadable:
        def __iter__(self):
            raise AssertionError('zero limit consumed input')

    assert list(spec.match_files(Unreadable(), limit=0)) == []

    def bounded():
        yield 'miss.txt'
        yield paths[1]
        raise AssertionError('over-read after the final match')

    assert list(spec.match_files(bounded(), limit=1))[0] is paths[1]
    for value, error in [(True, TypeError), (False, TypeError), ('1', TypeError), (1.5, TypeError), (-1, ValueError)]:
        result = spec.match_files(Unreadable(), limit=value)
        try:
            next(result)
        except error:
            pass
        else:
            raise AssertionError('invalid limit was accepted')


if __name__ == '__main__':
    sys.path.insert(0, str(Path.cwd()))
    {'text-rename': text_check, 'functools-graph': graph_check, 'pathspec-change': limit_check}[sys.argv[1]]()
    print('Public task checks passed.')
