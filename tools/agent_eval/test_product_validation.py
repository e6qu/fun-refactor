"""Synthetic controls for reserved-task boundaries; no upstream programs or Lean run locally."""
import hashlib
import io
import json
from pathlib import Path
import stat
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from . import product_validation_tasks as tasks, product_validation_controls as controls
from . import product_runtime as runtime


class ReservedTaskTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def test_graph_keeps_nested_callers_decorators_and_utf8_columns(self):
        source = '''def bypass_when(check):
    return check
def compose(*funcs):
    def compose_two(f1, f2):
        return lambda value: f1(f2(value))
    label = 'é'; return functools.reduce(compose_two, funcs)
def retry_call(func):
    return func()
def retry(*args):
    def decorate(func):
        @wraps(func)
        def wrapper():
            return retry_call(func)
        return wrapper
    return decorate
def bypass_unless(check):
    return bypass_when(check)
'''
        self.write(tasks.GRAPH, source)
        answer = tasks.graph_answer(self.root)
        calls = {row['callee']: row for row in answer['calls']}
        self.assertEqual(set(calls), {'f1', 'f2', 'functools.reduce', 'func', 'wraps', 'retry_call', 'bypass_when'})
        self.assertEqual(calls['f1']['caller'], 'compose.compose_two')
        self.assertEqual(calls['wraps']['caller'], 'retry.decorate')
        self.assertEqual(calls['retry_call']['caller'], 'retry.decorate.wrapper')
        self.assertEqual(calls['retry_call']['source_target'], {'path': tasks.GRAPH, 'name': 'retry_call', 'line': 7})
        self.assertIsNone(calls['func']['source_target'])
        self.assertEqual(calls['functools.reduce']['column'], source.splitlines()[5].encode().index(b'functools.reduce'))
        self.assertEqual([row['name'] for row in answer['definitions']], sorted(tasks.SELECTED))

    def test_optional_test_name_does_not_allow_unrelated_renames(self):
        original = 'def join_continuation(lines):\n    return lines\n'
        consumer = 'def test_join_continuation_typing():\n    return join_continuation([])\n'
        self.write(tasks.TEXT, original)
        self.write('tests/test_core.py', consumer)
        self.write('unrelated.py', original)
        prepared = {'task': 'text-rename', 'original': tasks.common.sources(self.root), 'renamed': {}}
        for name, text in ((tasks.TEXT, original), ('tests/test_core.py', consumer)):
            renamed = tasks.re.sub(r'\bjoin_continuation\b', tasks.NEW, text)
            variants = {renamed, renamed.replace('test_join_continuation_typing', 'test_join_continued_lines_typing')}
            prepared['renamed'][name] = [hashlib.sha256(value.encode()).hexdigest() for value in variants]
        controls.reference(self.root, prepared)
        self.assertEqual(set(tasks.boundaries(self.root, prepared)), {tasks.TEXT, 'tests/test_core.py'})
        path = self.root / 'tests/test_core.py'
        path.write_text(path.read_text().replace('test_join_continuation_typing', 'test_join_continued_lines_typing'))
        tasks.boundaries(self.root, prepared)
        (self.root / 'unrelated.py').write_text(original.replace(tasks.OLD, tasks.NEW))
        with self.assertRaisesRegex(ValueError, 'preserve all bytes'):
            tasks.boundaries(self.root, prepared)

    def test_feature_variations_preserve_other_methods_and_stop_without_overreading(self):
        source = '''def _is_iterable(value):
    return hasattr(value, '__iter__')
def normalize_file(value, separators):
    return str(value)
class Backend:
    def match_file(self, value):
        return value.endswith('.py'), None
class PathSpec:
\tdef __init__(self):
\t\tself._backend = Backend()
\tdef other(self):
\t\treturn 'fixed'
\tdef match_files(
\t\tself, files, separators=None, *,
\t\tnegate: Optional[bool] = None,
\t):
\t\tif not _is_iterable(files):
\t\t\traise TypeError('files')
\t\tfor orig_file in files:
\t\t\tnorm_file = normalize_file(orig_file, separators)
\t\t\tinclude, _index = self._backend.match_file(norm_file)
\t\t\tif negate:
\t\t\t\tinclude = not include
\t\t\tif include:
\t\t\t\tyield orig_file
'''
        reference = controls.feature_reference(source)
        for changed in (reference, controls.alternate_counter(reference)):
            self.assertEqual(tasks.masked_method(changed), tasks.masked_method(source))
            namespace = {}
            exec('from __future__ import annotations\n' + changed, namespace)
            spec = namespace['PathSpec']()

            def paths():
                yield 'skip.txt'
                yield 'kept.py'
                raise AssertionError('over-read')

            self.assertEqual(list(spec.match_files(paths(), limit=1)), ['kept.py'])
            self.assertEqual(list(spec.match_files(None, limit=0)), [])
            with self.assertRaises(ValueError):
                list(spec.match_files(None, limit=-1))
        self.assertNotEqual(tasks.masked_method(reference.replace("return 'fixed'", "return 'changed'")),
                            tasks.masked_method(source))

    def test_dependency_wheels_keep_metadata_and_refuse_escape_links_and_overlap(self):
        fixture = self.write(str(tasks.DIRECTORY / 'fixtures/text-dependencies.json'), '{}')
        package = {'name': 'example', 'version': '1', 'filename': 'example-1-py3-none-any.whl',
                   'url': 'https://files.pythonhosted.org/example.whl', 'sha256': 'a' * 64}
        fixture.write_text(json.dumps({'schema': 'fr-product-dependency-snapshot-1', 'packages': [package]}))

        def archive(member, data=b'content', mode=0o100644):
            buffer = io.BytesIO()
            with zipfile.ZipFile(buffer, 'w') as stream:
                info = zipfile.ZipInfo(member)
                info.external_attr = mode << 16
                stream.writestr(info, data)
            return buffer.getvalue()

        for index, (member, mode, accepted) in enumerate([
                ('example-1.dist-info/LICENSE', 0o100644, True), ('../escape', 0o100644, False),
                ('/absolute', 0o100644, False), ('link', stat.S_IFLNK | 0o777, False)]):
            project = self.root / ('project-' + str(index))
            project.mkdir()
            data = archive(member, mode=mode)
            with patch.object(tasks, 'ROOT', self.root), \
                    patch.object(tasks, 'fetch', side_effect=lambda url, path, maximum, expected: path.write_bytes(data)):
                if accepted:
                    tasks.dependencies(project, self.root / ('wheels-' + str(index)))
                    self.assertEqual((project / '.product-dependencies' / member).read_bytes(), b'content')
                else:
                    with self.assertRaisesRegex(ValueError, 'unsafe dependency'):
                        tasks.dependencies(project, self.root / ('wheels-' + str(index)))
            self.assertFalse((project / 'escape').exists())
        fixture.write_text(json.dumps({'schema': 'fr-product-dependency-snapshot-1', 'packages': [package, package]}))
        project = self.root / 'overlap'
        project.mkdir()
        with patch.object(tasks, 'ROOT', self.root), \
                patch.object(tasks, 'fetch', side_effect=lambda url, path, maximum, expected: path.write_bytes(archive('example.py'))), \
                self.assertRaisesRegex(ValueError, 'overlap'):
            tasks.dependencies(project, self.root / 'overlap-wheels')

    def test_original_license_declaration_is_retained_without_inventing_a_license_file(self):
        buffer = io.BytesIO()
        content = b'[project]\nlicense = "MIT"\n'
        with tarfile.open(fileobj=buffer, mode='w:gz') as archive:
            entry = tarfile.TarInfo('upstream/pyproject.toml')
            entry.size = len(content)
            archive.addfile(entry, io.BytesIO(content))
        requirement = {'repository': 'owner/example', 'revision': 'a' * 40,
                       'source_license': {'path': 'pyproject.toml', 'expression': 'MIT'}}
        with patch.object(tasks, 'fetch', side_effect=lambda url, path, maximum: path.write_bytes(buffer.getvalue())):
            tasks.source(requirement, self.root / 'licensed')
            receipt = json.loads((self.root / 'licensed/source.json').read_text())
            self.assertEqual(receipt['licenses'], [])
            self.assertEqual(receipt['license_declaration'], requirement['source_license'])
            with self.assertRaisesRegex(ValueError, 'actual upstream license'):
                tasks.source({key: value for key, value in requirement.items() if key != 'source_license'}, self.root / 'missing')

    def test_reserved_public_checker_is_installed_without_private_answers(self):
        runtime.install(self.root, 'text-rename', {'python': {'path': '/python'}})
        source = (self.root / '.fr/product-check.py').read_text()
        self.assertIn('def text_check', source)
        self.assertNotIn('def text_observations', source)
        self.assertNotIn('def graph_answer', source)

    def test_unfinished_proof_is_a_nonempty_change_with_original_claim_and_program(self):
        source = (tasks.ROOT / tasks.DIRECTORY / 'fixtures/Stock.lean').read_text()
        self.write(tasks.PROOF, source)
        candidate = source.replace('  sorry\n', '  unfold remaining\n  omega\n')
        name, transform = controls.mutations('remaining-proof', self.root, {})['unfinished']
        unfinished = transform(candidate)
        self.assertEqual(name, tasks.PROOF)
        self.assertNotEqual(unfinished, source)
        self.assertNotEqual(unfinished, candidate)
        self.assertEqual(tasks.masked_proof(unfinished), tasks.masked_proof(source))
        self.assertIn('  skip\n', unfinished)


if __name__ == '__main__':
    unittest.main()
