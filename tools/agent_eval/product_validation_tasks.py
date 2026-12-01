"""Prepare and independently check the reserved round after its implementation freeze."""
import ast
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import sys
import tomllib
import urllib.request
import zipfile

from . import product_plan as plan, product_tasks as base, selected_tasks as common
from .selected_plan import ROOT, require
from project_change_sources import unpack

DIRECTORY = plan.DIRECTORY / 'validation'
TEXT = 'jaraco/text/__init__.py'
GRAPH = 'jaraco/functools/__init__.py'
FEATURE = 'pathspec/pathspec.py'
PROOF = 'specs/Warehouse/Stock.lean'
OLD, NEW = 'join_continuation', 'join_continued_lines'
SELECTED = ('compose', 'retry_call', 'retry', 'bypass_unless')


def fetch(url, path, maximum, expected=None):
    with urllib.request.urlopen(url, timeout=30) as response:
        data = response.read(maximum + 1)
    require(len(data) <= maximum and (expected is None or hashlib.sha256(data).hexdigest() == expected),
            'reserved download exceeds its bound or differs from its pinned checksum')
    path.write_bytes(data)


def source(requirement, output):
    output.mkdir()
    archive = output / 'source.tar.gz'
    url = f'https://codeload.github.com/{requirement["repository"]}/tar.gz/{requirement["revision"]}'
    fetch(url, archive, base.ARCHIVE_LIMITS['archive_bytes'])
    unpack(archive, output / 'original', base.ARCHIVE_LIMITS)
    project = output / 'original'
    files = common.sources(project)
    licenses = [name for name in files if Path(name).name.lower().startswith(('license', 'licence', 'copying'))]
    declaration = requirement.get('source_license')
    if declaration is not None:
        require(declaration == {'path': 'pyproject.toml', 'expression': 'MIT'} and
                tomllib.loads((project / declaration['path']).read_text())['project']['license'] == declaration['expression'],
                'upstream license declaration changed')
    require(licenses or declaration is not None, 'retain the actual upstream license or explicit license declaration')
    common.save(output / 'source.json', {'repository': requirement['repository'], 'revision': requirement['revision'],
        'url': url, 'archive_sha256': common.digest(archive), 'files': files,
        'licenses': licenses, 'license_declaration': declaration})
    return project


def dependencies(project, output):
    """Retain pure-Python wheel contents, metadata and licenses without installing into a host."""
    specification = json.loads((ROOT / DIRECTORY / 'fixtures/text-dependencies.json').read_text())
    require(specification['schema'] == 'fr-product-dependency-snapshot-1' and sys.version_info >= (3, 12),
            'the dependency snapshot targets the pinned Python 3.12+ checkers')
    directory = project / '.product-dependencies'
    directory.mkdir()
    output.mkdir()
    receipts = []
    for package in specification['packages']:
        require(package['url'].startswith('https://files.pythonhosted.org/') and
                package['filename'].endswith('-py3-none-any.whl') and Path(package['filename']).name == package['filename'],
                'use the pinned pure-Python wheel source')
        archive = output / package['filename']
        fetch(package['url'], archive, 2 * 1024**2, package['sha256'])
        with zipfile.ZipFile(archive) as wheel:
            entries = wheel.infolist()
            require(len(entries) <= 1024 and sum(entry.file_size for entry in entries) <= 8 * 1024**2,
                    'dependency expansion exceeds its bound')
            for entry in entries:
                path = PurePosixPath(entry.filename)
                require(path.parts and not path.is_absolute() and '..' not in path.parts and
                        not stat.S_ISLNK(entry.external_attr >> 16), 'unsafe dependency member')
                target = directory / path
                if entry.is_dir():
                    target.mkdir(parents=True, exist_ok=True)
                    continue
                require(not target.exists(), 'dependency wheels overlap')
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(wheel.read(entry))
                target.chmod(0o644)
        receipts.append(package)
    common.save(output / 'dependencies.json', {'schema': specification['schema'], 'packages': receipts,
                                              'files': common.sources(directory)})


def graph_answer(project):
    text = (project / GRAPH).read_text()
    tree = ast.parse(text)
    definitions = {}
    for node in tree.body:
        if isinstance(node, ast.FunctionDef):
            definitions.setdefault(node.name, []).append(node)
    require(all(len(definitions.get(name, [])) == 1 for name in SELECTED), 'reserved graph definitions changed')
    calls = []

    def walk(node, caller):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            for expression in [*node.decorator_list, *node.args.defaults, *node.args.kw_defaults]:
                if expression is not None:
                    walk(expression, caller)
            for statement in node.body:
                walk(statement, caller + '.' + node.name)
            return
        if isinstance(node, ast.Call):
            target = None
            if isinstance(node.func, ast.Name) and len(definitions.get(node.func.id, [])) == 1:
                target = {'path': GRAPH, 'name': node.func.id, 'line': definitions[node.func.id][0].lineno}
            calls.append({'caller': caller, 'callee': ast.get_source_segment(text, node.func),
                          'line': node.lineno, 'column': node.col_offset, 'source_target': target})
        for child in ast.iter_child_nodes(node):
            walk(child, caller)

    for name in SELECTED:
        for statement in definitions[name][0].body:
            walk(statement, name)
    require({row['source_target']['name'] for row in calls if row['source_target']} == {'retry_call', 'bypass_when'},
            'reviewed local call candidates changed')
    return {'definitions': [{'name': name, 'line': definitions[name][0].lineno} for name in sorted(SELECTED)],
            'calls': sorted(calls, key=lambda row: (row['caller'], row['line'], row['column'])),
            'runtime_dispatch_complete': False}


def method_parts(text):
    classes = [node for node in ast.parse(text).body if isinstance(node, ast.ClassDef) and node.name == 'PathSpec']
    require(len(classes) == 1, 'preserve the PathSpec class')
    methods = [node for node in classes[0].body if isinstance(node, ast.FunctionDef) and node.name == 'match_files']
    require(len(methods) == 1, 'preserve one match_files method')
    method, = methods
    lines = text.splitlines(keepends=True)
    return ''.join(lines[:method.lineno - 1]), ''.join(lines[method.lineno - 1:method.end_lineno]), ''.join(lines[method.end_lineno:])


def masked_method(text):
    prefix, _, suffix = method_parts(text)
    return prefix + '<match_files>\n' + suffix


def masked_proof(text):
    markers = list(re.finditer(r'^  -- fr:proof-(begin|end) capacity-proof\n', text, re.M))
    require([match[1] for match in markers] == ['begin', 'end'] and text.count('fr:proof-') == 2,
            'preserve the complete original proof region')
    begin, end = markers
    require(begin.end() < end.start(), 'preserve a nonempty ordered proof region')
    return text[:begin.end()] + '<proof>\n' + text[end.start():]


def private(operation, project, output, *arguments):
    result = common.command([sys.executable, '-B', str(ROOT / 'tools/agent_eval/product_validation_private.py'),
                             operation, str(project.resolve()), *arguments], project, output)
    require(result['returncode'] == 0, 'independent reserved behavior check failed: ' + str(output))
    return json.loads(result['stdout'])


def prepare(task, output):
    requirements = plan.prepare(ROOT, 'P5-validation')['requirements']['tasks']
    require(os.environ.get('GITHUB_ACTIONS') == 'true', 'prepare reserved tasks on GitHub')
    require(task in requirements and not output.exists(), 'prepare a reserved task in a fresh directory')
    output.mkdir(parents=True)
    requirement = requirements[task]
    project = output / 'project'
    if task == 'remaining-proof':
        (project / 'specs/Warehouse').mkdir(parents=True)
        fixtures = ROOT / DIRECTORY / 'fixtures'
        (project / PROOF).write_bytes((fixtures / 'Stock.lean').read_bytes())
        for name in ('lakefile.toml', 'lake-manifest.json', 'lean-toolchain', 'Warehouse.lean'):
            (project / 'specs' / name).write_bytes((fixtures / name).read_bytes())
    else:
        shutil.copytree(source(requirement, output / 'upstream'), project)
    if task == 'text-rename':
        dependencies(project, output / 'dependencies')
        require(not (project / 'unrelated.py').exists(), 'sentinel collides with upstream source')
        (project / 'unrelated.py').write_text("def join_continuation(lines):\n    return ['unrelated', *lines]\n")
    elif task == 'functools-graph':
        require(not (project / 'analysis.json').exists(), 'graph answer collides with upstream source')
        common.save(project / 'analysis.json', {'definitions': [], 'calls': [], 'runtime_dispatch_complete': False})
    git = common.comparison_grade.BASE.git
    git(project, 'init', '-q', '-b', 'main')
    (project / '.git/info/exclude').write_text('\n'.join(sorted((common.IGNORED - {'.git'}) | {'change.patch'})) + '\n')
    common.comparison_grade.BASE.initialize(project)
    record = {'task': task, 'requirement': requirement, 'original': common.sources(project)}
    if task == 'text-rename':
        record['behavior'] = private('text', project, output / 'original-behavior.json', '--name', OLD)
        record['renamed'] = {}
        for name in record['original']:
            if name == 'unrelated.py' or name.startswith('.product-dependencies/') or Path(name).suffix not in {'.py', '.rst', '.md'}:
                continue
            original = (project / name).read_bytes()
            renamed = re.sub(rb'\bjoin_continuation\b', NEW.encode(), original)
            if renamed != original:
                allowed = {hashlib.sha256(renamed).hexdigest()}
                if name == 'tests/test_core.py':
                    alternate = renamed.replace(b'test_join_continuation_typing', b'test_join_continued_lines_typing')
                    require(alternate != renamed, 'retain the optional descriptive test-name variation')
                    allowed.add(hashlib.sha256(alternate).hexdigest())
                record['renamed'][name] = sorted(allowed)
        require(TEXT in record['renamed'] and 'tests/test_core.py' in record['renamed'], 'retain definition and consumer edits')
    elif task == 'functools-graph':
        record['answer'] = graph_answer(project)
    elif task == 'pathspec-change':
        record['behavior'] = private('path-baseline', project, output / 'original-behavior.json')
        record['protected_source'] = masked_method((project / FEATURE).read_text())
    else:
        record['protected_source'] = masked_proof((project / PROOF).read_text())
        built = common.command(['lake', 'build'], project / 'specs', output / 'original-build.json')
        require(built['returncode'] == 0, 'the original executable proof package must build')
    common.save(output / 'project.json', record)
    common.retain_seed(project, record, output)
    return project, record


def boundaries(project, prepared):
    current, original = common.sources(project), prepared['original']
    changed = {path for path in current.keys() | original.keys() if current.get(path) != original.get(path)}
    require(all(path in current and current[path]['mode'] == entry['mode'] for path, entry in original.items()),
            'preserve original files and modes')
    task = prepared['task']
    if task == 'text-rename':
        require(current.keys() == original.keys() and changed == prepared['renamed'].keys() and
                all(current[name]['sha256'] in digests for name, digests in prepared['renamed'].items()),
                'preserve all bytes except the requested API and permitted descriptive test name')
    elif task == 'functools-graph':
        require(changed <= {'analysis.json'}, 'preserve graph project source')
    elif task == 'pathspec-change':
        allowed = {name for name in changed if name == FEATURE or Path(name).suffix in {'.md', '.rst'} or
                   (name not in original and name.endswith('.py') and (name.startswith('tests/') or name.startswith('test_')))}
        require(changed == allowed and FEATURE in changed and
                any(name.endswith(('.md', '.rst')) for name in changed) and
                any(name not in original and name.endswith('.py') for name in changed),
                'deliver implementation, documentation and new tests without unrelated edits')
        require(masked_method((project / FEATURE).read_text()) == prepared['protected_source'],
                'preserve other methods, imports and class state')
    else:
        require(task == 'remaining-proof' and changed <= {PROOF} and
                masked_proof((project / PROOF).read_text()) == prepared['protected_source'],
                'preserve the executable program, claim, imports and all other proofs')
    return sorted(changed)


def check(project, prepared, output):
    output.mkdir(parents=True, exist_ok=False)
    try:
        changed = boundaries(project, prepared)
        task = prepared['task']
        if task == 'text-rename':
            require(private('text', project, output / 'behavior.json', '--name', NEW) == prepared['behavior'],
                    'renamed API changed behavior')
        elif task == 'functools-graph':
            require(plan.encoded(json.loads((project / 'analysis.json').read_text())) == plan.encoded(prepared['answer']),
                    'incomplete or inaccurate source call inventory')
        elif task == 'pathspec-change':
            baseline = output / 'baseline.json'
            common.save(baseline, prepared['behavior'])
            private('path-check', project, output / 'behavior.json', '--baseline', str(baseline.resolve()))
            new_tests = sorted(name for name in common.sources(project) if name not in prepared['original'] and name.endswith('.py') and
                               (name.startswith('tests/') or name.startswith('test_')))
            argv = [sys.executable, '-B', '-m', 'pytest', '-q', '-o', 'addopts=', '-p', 'no:cacheprovider', *new_tests]
            tested = common.command(argv, project, output / 'new-tests.json')
            require(tested['returncode'] == 0, 'new feature tests must collect and pass')
            original = output / 'original-with-new-tests'
            common.checkout(project, original)
            for name in new_tests:
                target = original / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes((project / name).read_bytes())
            rejected = common.command(argv, original, output / 'original-new-tests.json')
            require(rejected['returncode'] == 1, 'new tests must reject the missing feature, not fail collection')
        else:
            built = common.command(['lake', 'build', '--wfail'], project / 'specs', output / 'build.json')
            require(built['returncode'] == 0, 'Lean rejected the complete theorem')
            audit = output / 'Audit.lean'
            audit.write_text('import Warehouse.Stock\n#print axioms Warehouse.Stock.remaining\n#print axioms Warehouse.Stock.remaining_bounds\n')
            audited = common.command(['lake', 'env', 'lean', '-j1', '-DwarningAsError=true', str(audit.resolve())],
                                     project / 'specs', output / 'axioms.json')
            require(audited['returncode'] == 0, 'Lean axiom audit failed')
            found = re.findall(r"'Warehouse\.Stock\.(remaining|remaining_bounds)' (?:does not depend on any axioms|depends on axioms:\s*\[([^]]*)\])", audited['stdout'])
            require(len(found) == 2 and {name for name, _ in found} == {'remaining', 'remaining_bounds'} and
                    all({value.strip() for value in axioms.split(',') if value.strip()} <= common.APPROVED_AXIOMS for _, axioms in found),
                    'retain a complete audit without unapproved axioms')
        return {'passed': True, 'changed_paths': changed}
    except (ValueError, AssertionError, SyntaxError, json.JSONDecodeError) as error:
        return {'passed': False, 'reason': str(error)}


def reference(project, prepared):
    from .product_validation_controls import reference as apply
    apply(project, prepared)


def control_mutations(task, project, prepared):
    from .product_validation_controls import mutations
    return mutations(task, project, prepared)
