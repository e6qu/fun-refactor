"""Check unchanged source bytes and the exact independently reviewed Lean facts."""
import ast
import hashlib
import json
import re
import subprocess
import tempfile
import warnings

OWNERS = (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef, ast.If, ast.For, ast.AsyncFor, ast.While, ast.With,
          ast.AsyncWith, ast.Try, ast.TryStar, ast.ExceptHandler, ast.Match, ast.match_case)


def indexed_python(snapshot):
    assert list(snapshot.rglob('.ignore')) == [snapshot / '.ignore']
    paths = sorted(str(path.relative_to(snapshot)) for path in snapshot.rglob('*')
                   if path.suffix in ('.py', '.pyi') and path.is_file() and not path.is_symlink()
                   and not any(part.startswith('.') for part in path.relative_to(snapshot).parts))
    with tempfile.TemporaryDirectory(prefix='fr-ignore-') as store:
        subprocess.run(['git', 'init', '-q', store], check=True)
        command = ['git', '--git-dir', store + '/.git', '--work-tree', str(snapshot),
                   '-c', 'core.excludesFile=' + str(snapshot / '.ignore'), 'check-ignore', '--no-index', '--stdin']
        skipped = subprocess.run(command, cwd=snapshot, input='\n'.join(paths), text=True,
                                 stdout=subprocess.PIPE).stdout.split('\n')
    return [snapshot / path for path in paths if path not in skipped]


def unpacked_python_names(snapshot):
    """Count names bound by `a, b = value`, read by Python's own parser."""
    total = 0
    for path in indexed_python(snapshot):
        source = path.read_bytes()
        lines = source.split(b'\n')
        with warnings.catch_warnings():
            warnings.simplefilter('ignore')
            tree = ast.parse(source)
        for owner in ast.walk(tree):
            if not isinstance(owner, OWNERS):
                continue
            for field in ('body', 'orelse', 'finalbody'):
                for statement in getattr(owner, field, None) or []:
                    if not isinstance(statement, ast.Assign) or len(statement.targets) != 1:
                        continue
                    target = statement.targets[0]
                    start = lines[target.lineno - 1][target.col_offset:target.col_offset + 1]
                    if isinstance(target, ast.Tuple) and start != b'(':
                        total += sum(isinstance(name, ast.Name) for name in target.elts)
    return total


def wildcard_sites(task_path):
    correction = json.loads(task_path.read_text())['reference_correction']
    source = (task_path.parent / correction['fixture']).read_bytes()
    assert hashlib.sha256(source).hexdigest() == correction['sha256']
    pattern = re.compile(rb'(?m)\brcases\b[^\n]*?\bwith[ \t]+(_)[ \t]*\|')
    return [{'file': correction['file'], 'span': {'start': match.start(1), 'end': match.end(1)}}
            for match in pattern.finditer(source)]


def check_snapshot(task_path, snapshot):
    correction = json.loads(task_path.read_text())['reference_correction']
    assert (snapshot / correction['file']).read_bytes() == (task_path.parent / correction['fixture']).read_bytes()
    inventory = json.loads(review_path(task_path).read_text())
    for name, digest in inventory['lean_sources'].items():
        assert hashlib.sha256((snapshot / name).read_bytes()).hexdigest() == digest, name
    counted, recorded = unpacked_python_names(snapshot), json.loads(task_path.read_text())['python_unpacked_names']
    assert counted == recorded, ('python_unpacked_names', counted, recorded)


def review_path(task_path):
    return task_path.parent / json.loads(task_path.read_text())['reader_review']


def check_review(task_path, before, after):
    path = review_path(task_path)
    inventory = json.loads(path.read_text())
    previous = inventory['previous_review']
    assert previous['path'] == 'lean-reader-review.json'
    assert hashlib.sha256((path.parent / previous['path']).read_bytes()).hexdigest() == previous['sha256']
    corpus = inventory['corpora'][json.loads(task_path.read_text())['baseline']]
    assert corpus['original_counts'] == {key: before[key] for key in ('symbols', 'references')}
    assert corpus['before']['symbols'] == before['symbols']
    assert corpus['before']['references'] == before['references'] - len(wildcard_sites(task_path))
    changes = inventory['changes']
    assert corpus['after']['symbols'] == corpus['before']['symbols'] + len(changes['added_symbols']) - len(changes['removed_symbols'])
    assert corpus['after']['references'] == corpus['before']['references'] + len(changes['added_references']) - len(changes['removed_references'])
    unpacked = json.loads(task_path.read_text())['python_unpacked_names']
    expected = {'symbols': corpus['after']['symbols'] + unpacked, 'references': corpus['after']['references'] - unpacked}
    for key in ('symbols', 'references'):
        assert after[key] == expected[key], (key, after[key], expected[key])
    assert re.fullmatch(r'[0-9a-f]{64}', inventory['lean_facts_sha256'])
    assert after['lean_reader_review'] == {
        'facts_sha256': inventory['lean_facts_sha256'],
        'inventory_sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
