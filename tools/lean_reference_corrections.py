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


TOKEN = re.compile(rb'//[^\n]*|/\*|b?r(#*)"|b?"(?:[^"\\]|\\.)*"|b?\'(?:[^\'\\\n]|\\[^\n])\'', re.S)
MACRO = re.compile(rb'[A-Za-z_][A-Za-z0-9_]*!\s*[(\[{]')
LET = re.compile(rb'(?<![A-Za-z0-9_])let\s*\(')
NAME = re.compile(rb'[A-Za-z_][A-Za-z0-9_]*\Z')
COMMENT = re.compile(rb'/\*|\*/')
LOOP = re.compile(rb'(?<![A-Za-z0-9_])for\s+(?:([A-Za-z_][A-Za-z0-9_]*)|(\())')
IN = re.compile(rb'\s+in(?![A-Za-z0-9_])')


def indexed(snapshot, suffixes):
    assert list(snapshot.rglob('.ignore')) == [snapshot / '.ignore']
    paths = sorted(str(path.relative_to(snapshot)) for path in snapshot.rglob('*')
                   if path.suffix in suffixes and path.is_file() and not path.is_symlink()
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
    for path in indexed(snapshot, ('.py', '.pyi')):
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


def blank(source, start, end):
    return source[:start] + re.sub(rb'[^\n]', b' ', source[start:end]) + source[end:]


def closing(source, at):
    depth = 1
    while at < len(source) and depth:
        depth += (source[at:at + 1] in b'([{') - (source[at:at + 1] in b')]}')
        at += 1
    return at


def rust_code(source):
    """Blank comments, literals and macro bodies, which hold no `let` statement."""
    at = 0
    while match := TOKEN.search(source, at):
        end = match.end()
        if match.group(0) == b'/*':
            depth = 1
            while depth and (mark := COMMENT.search(source, end)):
                depth, end = depth + (1 if mark.group(0) == b'/*' else -1), mark.end()
            end = end if depth == 0 else len(source)
        elif match.group(0).lstrip(b'b').startswith(b'r'):
            close = source.find(b'"' + match.group(1), end)
            end = len(source) if close < 0 else close + 1 + len(match.group(1))
        source, at = blank(source, match.start(), end), end
    at = 0
    while match := MACRO.search(source, at):
        at = closing(source, match.end())
        source = blank(source, match.end(), at - 1)
    return source


def tuple_parts(source, opened):
    end, parts, depth, start = closing(source, opened), [], 0, opened
    for at in range(opened, end - 1):
        depth += (source[at:at + 1] in b'([{') - (source[at:at + 1] in b')]}')
        if source[at:at + 1] == b',' and depth == 0:
            parts.append(source[start:at])
            start = at + 1
    return end, parts + [source[start:end - 1]]


def plain_names(parts):
    return sum(bool(NAME.match(part.strip())) and part.strip() != b'_' for part in parts)


def rust_tuple_names(source):
    """Count names bound by `let (a, b) = value;`, read without fr's parser."""
    source, total = rust_code(source), 0
    for match in LET.finditer(source):
        before = source[:match.start()].rstrip()
        if before and before[-1:] not in b'{};':
            continue
        _, parts = tuple_parts(source, match.end())
        if len(parts) > 1:
            total += plain_names(parts)
    return total


def rust_loop_names(source):
    """Count names bound by `for a in values` and `for (a, b) in values`, read without fr's parser."""
    source, total = rust_code(source), 0
    for match in LOOP.finditer(source):
        if match.group(1):
            total += bool(IN.match(source, match.end())) and match.group(1) != b'_'
            continue
        end, parts = tuple_parts(source, match.end())
        if IN.match(source, end):
            total += plain_names(parts)
    return total


def unpacked_rust_names(snapshot):
    return sum(rust_tuple_names(path.read_bytes()) for path in indexed(snapshot, ('.rs',)))


def looped_rust_names(snapshot):
    return sum(rust_loop_names(path.read_bytes()) for path in indexed(snapshot, ('.rs',)))


def moved_names(task_path):
    task = json.loads(task_path.read_text())
    return task['python_unpacked_names'] + task['rust_tuple_names'] + task['rust_loop_names']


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
    counted, recorded = unpacked_rust_names(snapshot), json.loads(task_path.read_text())['rust_tuple_names']
    assert counted == recorded, ('rust_tuple_names', counted, recorded)
    counted, recorded = looped_rust_names(snapshot), json.loads(task_path.read_text())['rust_loop_names']
    assert counted == recorded, ('rust_loop_names', counted, recorded)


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
    unpacked = moved_names(task_path)
    expected = {'symbols': corpus['after']['symbols'] + unpacked, 'references': corpus['after']['references'] - unpacked}
    for key in ('symbols', 'references'):
        assert after[key] == expected[key], (key, after[key], expected[key])
    assert re.fullmatch(r'[0-9a-f]{64}', inventory['lean_facts_sha256'])
    assert after['lean_reader_review'] == {
        'facts_sha256': inventory['lean_facts_sha256'],
        'inventory_sha256': hashlib.sha256(path.read_bytes()).hexdigest()}
