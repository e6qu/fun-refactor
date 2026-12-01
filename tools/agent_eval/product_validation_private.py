"""Observe reserved-task behavior through Python, independently of fr and public examples."""
import argparse
import importlib
import inspect
import itertools
import json
from pathlib import Path
import sys


def observe(function, *args, **kwargs):
    try:
        value = function(*args, **kwargs)
        return {'value': value, 'type': type(value).__name__}
    except Exception as error:
        return {'error': type(error).__name__}


def text_observations(project, name):
    sys.path.insert(0, str(project / '.product-dependencies'))
    module = importlib.import_module('jaraco.text')
    assert Path(module.__file__).resolve().is_relative_to(project.resolve())
    function = getattr(module, name)
    assert not hasattr(module, 'join_continuation' if name == 'join_continued_lines' else 'join_continued_lines')
    cases = [[], [''], ['plain', 'second'], ['a \\', 'b', 'c'], ['a\\', 'b'],
             ['a \\', 'b \\', 'c'], ['standalone', 'tail\\'], ['\\', 'x'],
             [' x  \\', ' y'], ['日\\', '本'], ['e\u0301\\', 'x'], [0], [b'a\\']]
    rows = []
    for values in cases:
        for constructor in (list, tuple, iter):
            rows.append(observe(lambda: list(function(constructor(values)))))
    rows += [observe(lambda: list(function(None))), observe(lambda: list(function('a\\b')))]
    consumed = []

    def source():
        for line in ['one', 'two \\', 'three', 'four']:
            consumed.append(line)
            yield line

    output = function(source())
    trace = [list(consumed)]
    for _ in range(3):
        trace.append({'item': next(output), 'consumed': list(consumed)})
    rows.append({'lazy_trace': trace})
    assert importlib.import_module('unrelated').join_continuation(['x']) == ['unrelated', 'x']
    return rows


def specifications():
    from pathspec import PathSpec, GitIgnoreSpec
    from pathspec.patterns.gitignore.basic import GitIgnoreBasicPattern
    patterns = [[], ['*.py'], ['*.py', '!skip.py'], ['docs/**', '!docs/private/**'],
                ['*', '!*.tmp', 'keep.tmp'], ['日本*', '*.md']]
    return [PathSpec.from_lines(GitIgnoreBasicPattern, lines, backend='simple') for lines in patterns] + [
        GitIgnoreSpec.from_lines(['*.py', '!skip.py'], backend='simple')]


def sample_paths():
    return ['none.txt', Path('main.py'), 'skip.py', 'main.py', 'main.py', 'docs/readme.md',
            Path('docs/private/hidden.py'), 'a.tmp', 'keep.tmp', '日本語', 'é.md', 'docs\\guide.md']


def path_baseline(project):
    module = importlib.import_module('pathspec')
    assert Path(module.__file__).resolve().is_relative_to(project.resolve())
    paths = sample_paths()
    return [[str(path) for path in spec.match_files(paths, separators=separators, negate=negate)]
            for spec in specifications() for separators in (None, ['/', '\\']) for negate in (None, False, True)]


def path_check(project, baseline):
    from pathspec import PathSpec
    assert path_baseline(project) == baseline, 'unlimited behavior changed'
    parameter = inspect.signature(PathSpec.match_files).parameters['limit']
    assert parameter.kind is inspect.Parameter.KEYWORD_ONLY and parameter.default is None
    paths = sample_paths()
    count = 0
    for spec, separators, negate in itertools.product(specifications(), (None, ['/', '\\']), (None, False, True)):
        # Derive membership from the unchanged scalar API, not the new bulk implementation.
        expected = [path for path in paths if spec.match_file(path, separators=separators) != bool(negate)]
        for limit in (None, 0, 1, 2, 3, 5, len(paths), 100):
            result = list(spec.match_files(iter(paths), separators=separators, negate=negate, limit=limit))
            wanted = expected if limit is None else expected[:limit]
            assert len(result) == len(wanted) and all(a is b for a, b in zip(result, wanted)), 'wrong matching order, identity or limit'
            count += 1
    spec = specifications()[1]

    class NoIterator:
        def __iter__(self):
            raise AssertionError('input was accessed before limit validation')

    assert list(spec.match_files(NoIterator(), limit=0)) == []
    assert list(spec.match_files(None, limit=0)) == []
    for value in (True, False, '2', 1.0, [], {}, object()):
        result = spec.match_files(NoIterator(), limit=value)
        assert inspect.isgenerator(result), 'validation must remain lazy'
        assert observe(lambda: list(result)) == {'error': 'TypeError'}
    for value in (-1, -100):
        result = spec.match_files(NoIterator(), limit=value)
        assert observe(lambda: list(result)) == {'error': 'ValueError'}
    for negate in (False, True):
        consumed = []
        wanted = Path('kept.py' if not negate else 'kept.txt')

        def source():
            for path in (('skip.txt' if not negate else 'skip.py'), wanted):
                consumed.append(path)
                yield path
            raise AssertionError('consumed beyond final requested match')

        result = spec.match_files(source(), negate=negate, limit=1)
        assert not consumed
        assert list(result) == [wanted] and len(consumed) == 2
    assert observe(lambda: list(spec.match_files(None, limit=None))) == {'error': 'TypeError'}
    return {'passed': True, 'membership_cases': count, 'lazy_limits': True}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation', choices=('text', 'path-baseline', 'path-check'))
    parser.add_argument('project', type=Path)
    parser.add_argument('--name')
    parser.add_argument('--baseline', type=Path)
    args = parser.parse_args()
    project = args.project.resolve()
    sys.path.insert(0, str(project))
    if args.operation == 'text':
        value = text_observations(project, args.name)
    elif args.operation == 'path-baseline':
        value = path_baseline(project)
    else:
        value = path_check(project, json.loads(args.baseline.read_text()))
    print(json.dumps(value, ensure_ascii=False, sort_keys=True, allow_nan=False))
