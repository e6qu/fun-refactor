#!/usr/bin/env python3
"""Run one real-repository round: record each pinned project's tests and compare fr with them."""
import argparse
import hashlib
import json
import subprocess
import sys
import tarfile
from pathlib import Path

TOOLS = Path(__file__).parent
PARTS = ('functions', 'calls', 'unused', 'unreachable')
QUESTIONS = {
    'graph': ['graph'],
    'unused': ['unused'],
    'unreachable': ['entrypoints', '--unreachable'],
}


def unpack(archive, digest, target):
    found = hashlib.sha256(archive.read_bytes()).hexdigest()
    if found != digest:
        raise SystemExit(f'{archive}: digest {found} differs from the pinned {digest}')
    with tarfile.open(archive) as held:
        for member in held.getmembers():
            parts = Path(member.name).parts[1:]
            if member.isdir() or not parts:
                continue
            if not member.isfile() or '..' in parts or Path(*parts).is_absolute():
                raise SystemExit(f'{archive}: refusing {member.name}')
            place = target.joinpath(*parts)
            place.parent.mkdir(parents=True, exist_ok=True)
            place.write_bytes(held.extractfile(member).read())


def run(command, **options):
    return subprocess.run([str(part) for part in command], text=True, **options)


def one(project, repository, fr, work, output):
    root = work / project['name']
    unpack(repository / project['archive'], project['sha256'], root)
    saved = output / project['name']
    saved.mkdir(parents=True, exist_ok=True)
    trace = [sys.executable, '-B', TOOLS / 'real-repository-trace.py', '--root', root,
             '--output', saved / 'trace.json']
    for source in project['source']:
        trace += ['--source', source]
    recorded = run(trace + project['tests'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                   timeout=900)
    (saved / 'tests.log').write_text(recorded.stdout)
    if not (saved / 'trace.json').exists():
        raise SystemExit(f"{project['name']}: the recorder wrote nothing\n{recorded.stdout}")
    compare = [sys.executable, '-B', TOOLS / 'real-repository-compare.py', '--root', root,
               '--trace', saved / 'trace.json', '--output', saved / 'comparison.json']
    for name, question in QUESTIONS.items():
        answer = run([fr, '--root', root, '--json'] + question, stdout=subprocess.PIPE,
                     check=True, timeout=900)
        (saved / f'{name}.json').write_text(answer.stdout)
        compare += [f'--{name}', saved / f'{name}.json']
    run(compare, check=True, stdout=subprocess.DEVNULL)
    return json.loads((saved / 'comparison.json').read_text())


def brief(project, result):
    kept = {'repository': project['repository'], 'revision': project['revision'],
            'tests_passed': result['tests_passed'], 'left_out': project['left_out']}
    for part in PARTS:
        kept[part] = {key: value for key, value in result[part].items()
                      if key not in ('misses', 'absent')}
    return kept


def table(summary):
    lines = ['| Project | Tests | Functions in the graph | Calls | Not unused | Not unreachable |',
             '| --- | --- | --- | --- | --- | --- |']
    for name, kept in summary.items():
        cells = []
        for part, good in (('functions', 'in_graph'), ('calls', 'agreed'), ('unused', 'agreed'),
                           ('unreachable', 'agreed')):
            total = kept[part]['ran' if part != 'calls' else 'recorded']
            share = kept[part]['rate']
            shown = 'none recorded' if share is None else f'{share:.1%}'
            cells.append(f'{kept[part][good]} of {total} ({shown})')
        lines.append(f"| `{kept['repository']}` | {'pass' if kept['tests_passed'] else 'fail'} | "
                     + ' | '.join(cells) + ' |')
    lines += ['', '| Project | Question | Class of miss | Count |', '| --- | --- | --- | --- |']
    for name, kept in summary.items():
        for part in PARTS[1:]:
            for reason, count in kept[part]['classes'].items():
                lines.append(f"| `{kept['repository']}` | {part} | {reason} | {count} |")
    return '\n'.join(lines) + '\n'


def below(summary, baseline):
    falls = []
    for name, kept in baseline.items():
        for part in PARTS:
            before, now = kept[part]['rate'], summary.get(name, {}).get(part, {}).get('rate')
            if before is not None and (now is None or now < before):
                falls.append(f'{name} {part}: {now} is below the baseline {before}')
    return falls


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fr', required=True, help='the fr program to ask')
    parser.add_argument('--projects', required=True, help='the list of pinned projects')
    parser.add_argument('--work', required=True, help='an empty directory for the checkouts')
    parser.add_argument('--output', required=True, help='where to save records and the report')
    parser.add_argument('--baseline', help='an earlier summary that no rate may fall below')
    options = parser.parse_args()
    repository = TOOLS.parent
    work, output = Path(options.work).resolve(), Path(options.output).resolve()
    fr = Path(options.fr).resolve()
    summary = {}
    for project in json.loads(Path(options.projects).read_text()):
        summary[project['name']] = brief(project, one(project, repository, fr, work, output))
    (output / 'summary.json').write_text(json.dumps(summary, indent=1) + '\n')
    (output / 'report.md').write_text(table(summary))
    print(table(summary))
    failed = [name for name, kept in summary.items() if not kept['tests_passed']]
    if failed:
        print(f"tests failed under the recorder: {', '.join(failed)}")
    falls = below(summary, json.loads(Path(options.baseline).read_text())) if options.baseline else []
    for fall in falls:
        print(fall)
    return 1 if failed or falls else 0


if __name__ == '__main__':
    sys.exit(main())
