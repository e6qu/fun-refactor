"""Use the released fr to review qualification code, with an independent source oracle."""
import argparse
import ast
import json
import os
from pathlib import Path
import subprocess
import time

from qualification_plan import ROOT, load, require


def exercise(archive, output, focus="qualification"):
    package_tools = load('check-release-package')
    package = package_tools.unpack(archive, archive.with_name(archive.name + '.sha256'), output / 'package')
    binary = package / 'fr'
    record = {'schema': 'fr-development-dogfood-1', 'task': 'Review qualification dispatch and resume boundaries',
              'source': os.environ['GITHUB_SHA'], 'release': 'fun-refactor-v0.107.0',
              'archive_sha256': package_tools.digest(archive), 'binary_sha256': package_tools.digest(binary),
              'exercises': [], 'passed': False,
              'scope': 'Familiar code discovery and bounded source reading. No agent-benefit or held-out claim.'}
    output.mkdir(parents=True, exist_ok=True)
    try:
        declarations = {
            'qualification': [('qualification_plan.py', 'plan'), ('qualification_runner.py', 'resume'),
                              ('qualification_runner.py', 'request_ci'), ('qualify-evidence.py', 'execute')],
            'admission': [('agent_eval/product_plan.py', 'task_limits'), ('agent_eval/product_runtime.py', 'validate_receipts'),
                          ('agent_eval/product_admission.py', 'accepted'), ('agent_eval/selected_guarded.py', 'workload_environment')],
        }
        record['task'] = 'Review ' + focus + ' boundaries through released fr'
        for filename, name in declarations[focus]:
            path = ROOT / 'tools' / filename
            raw = path.read_bytes()
            declarations = [node for node in ast.walk(ast.parse(raw))
                            if isinstance(node, ast.FunctionDef) and node.name == name]
            require(len(declarations) == 1, 'independent parser found an ambiguous declaration')
            node = declarations[0]
            lines = raw.splitlines(keepends=True)
            start = sum(map(len, lines[:node.lineno - 1])) + node.col_offset
            end = sum(map(len, lines[:node.end_lineno - 1])) + node.end_col_offset
            arguments = ['--json', '-C', str(path), 'project', 'find', name,
                         '--signature', '--source', '--bytes', '2048', '--limit', '1']
            item = {'file': str(path.relative_to(ROOT)), 'name': name, 'commands': []}
            record['exercises'].append(item)

            def run(arguments):
                before = time.monotonic()
                result = subprocess.run([str(binary), *arguments], cwd=ROOT, capture_output=True,
                                        text=True, timeout=60)
                item['commands'].append({'arguments': arguments, 'exit_code': result.returncode,
                                         'elapsed_seconds': time.monotonic() - before,
                                         'stdout': result.stdout, 'stderr': result.stderr})
                require(result.returncode == 0, 'fr discovery failed; preserve the response for review')
                return json.loads(result.stdout)

            found = run(arguments)
            require(len(found['rows']) == 1, 'fr did not return exactly one declaration')
            row = dict(zip(found['columns'], found['rows'][0], strict=True))
            require(row['location']['definition']['span'] == {'start': start, 'end': end},
                    'fr declaration differs from the independent Python AST')
            source = row['source']
            require(source['text'].encode() == raw[start:start + source['returned_bytes']],
                    'fr returned source differs from the checkout')
            offset = source['next_offset']
            item['first_page_complete'] = offset is None
            if offset is not None:
                shown = run(['--json', '-C', str(path), 'project', 'show', row['handle'],
                             '--source', '--bytes', '2048', '--offset', str(offset)])
                source = shown['source']
                require(source['text'].encode() == raw[start + offset:start + offset + source['returned_bytes']],
                        'fr continuation differs from the checkout')
                item['remaining_offset'] = source['next_offset']
            item['independent_check'] = 'Python AST declaration span and exact checkout bytes agree'
        record['passed'] = True
    finally:
        (output / 'dogfood.json').write_text(json.dumps(record, indent=2) + '\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--focus', choices=('qualification', 'admission'), default='qualification')
    arguments = parser.parse_args()
    exercise(arguments.archive, arguments.output, arguments.focus)
