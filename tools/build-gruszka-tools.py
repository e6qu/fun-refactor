#!/usr/bin/env python3
"""Build pinned Gruszka tools and a self-contained checker bundle on a hosted runner."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess

import gruszka_check as checker


def build(output, sources, lean, reference):
    checker.require(os.environ.get('GITHUB_ACTIONS') == 'true', 'build this bundle on GitHub runners')
    checker.require(not output.exists(), 'preserve an existing tool bundle')
    output.mkdir(parents=True)
    (output / 'bin').mkdir()
    p = checker.policy()
    env = dict(os.environ, RUSTUP_TOOLCHAIN=p['rust_version'], CARGO_BUILD_JOBS='2', CARGO_INCREMENTAL='0',
               PATH=str(lean / 'bin') + os.pathsep + os.environ['PATH'], LEAN_NUM_THREADS='1')
    subprocess.run(['rustup', 'toolchain', 'install', p['rust_version'], '--profile', 'minimal'], check=True)
    record = {'sources': p['sources'], 'binaries': {}, 'helpers': {}, 'lockfiles': {},
              'run': os.environ['GITHUB_RUN_ID'], 'source_commit': os.environ['GITHUB_SHA'],
              'rustc': subprocess.check_output(['rustc', '-Vv'], env=env, text=True)}
    selected = dict(p['sources'])
    if reference:
        selected['lean4export'] = p['reference_exporter']
    for name, source in selected.items():
        work = sources / name
        subprocess.run(['git', 'init', '-q', str(work)], check=True)
        subprocess.run(['git', '-C', str(work), 'fetch', '--depth=1',
                        'https://github.com/' + source['repository'] + '.git', source['commit']], check=True)
        subprocess.run(['git', '-C', str(work), 'checkout', '--detach', 'FETCH_HEAD'], check=True)
        actual = subprocess.check_output(['git', '-C', str(work), 'rev-parse', 'HEAD'], text=True).strip()
        checker.require(actual == source['commit'], 'tool source pin differs')
        if name == 'lean4export':
            subprocess.run([str(lean / 'bin/lake'), 'build'], cwd=work, env=env, check=True)
            shutil.copy2(work / '.lake/build/bin/lean4export', output / 'bin/lean4export')
            record['reference_exporter'] = {**source, 'sha256': checker.digest(output / 'bin/lean4export')}
        else:
            record['lockfiles'][name] = checker.digest(work / 'Cargo.lock')
            subprocess.run(['cargo', 'build', '--release', '--locked'], cwd=work, env=env, check=True)
            subprocess.run(['cargo', 'test', '--release', '--locked', '--', '--test-threads=1'], cwd=work, env=env, check=True)
            shutil.copy2(work / 'target/release' / name, output / 'bin' / name)
            record['binaries'][name] = checker.digest(output / 'bin' / name)
    for name in checker.HELPERS:
        destination = output / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(checker.HERE / name, destination)
        record['helpers'][name] = checker.digest(destination)
    (output / 'bin/provenance.json').write_text(json.dumps(record, indent=2) + '\n')
    return record


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--sources', type=Path, required=True)
    parser.add_argument('--lean-prefix', type=Path, required=True)
    parser.add_argument('--reference-exporter', action='store_true')
    args = parser.parse_args()
    build(args.output.resolve(), args.sources.resolve(), args.lean_prefix.resolve(), args.reference_exporter)
