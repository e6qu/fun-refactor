"""Exercise the verified release archives together without rebuilding them."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from product_bundle import digest, manifest_name, qualify, unpack
from reader_proof_example import check as proof_lesson

TARGET = 'x86_64-unknown-linux-musl'
SOURCE = 'from config import base\n\ndef leaf():\n    return base + 2\n'
CONFIG = 'base = 5\n'
SDK = """import json, sys
from pathlib import Path
from importlib.metadata import version
import fr_ir
from fr_ir.runtime import FrClient, FrRuntimeError

root, binary, bundle, expected, state = sys.argv[1:]
assert Path(fr_ir.__file__).resolve().is_relative_to(Path(sys.prefix).resolve())
client = FrClient(root, executable=binary, timeout=30)
assert version('fun-refactor-ir') == client.compatibility().version == expected
try:
    result = client.call('history', 'browser-patch', bundle)
except FrRuntimeError as error:
    assert state == 'stale' and error.exit_code == 1 and error.report is not None
    print(json.dumps(error.report))
else:
    assert state == 'match'
    print(json.dumps(result.to_data()))
"""


def run(arguments, root, *, succeeds=True):
    result = subprocess.run(list(map(str, arguments)), cwd=root, capture_output=True, timeout=30)
    if result.returncode != (0 if succeeds else 1):
        detail = (result.stdout + result.stderr).decode(errors='replace')[:4000]
        raise AssertionError(f'installed command {arguments[0]} returned {result.returncode}: {detail}')
    return result.stdout


def handoff(binary, browser, python, version, root):
    receiver = root / 'receiver'
    receiver.mkdir()
    source = receiver / 'a.py'
    config = receiver / 'config.py'
    source.write_text(SOURCE)
    config.write_text(CONFIG)
    run(['git', 'init', '-q'], receiver)
    run(['node', Path(__file__).with_name('installed-browser-handoff.mjs'),
         browser, receiver, root, version], root)
    bundle = root / 'browser.fr-handoff.json'
    patch = root / 'browser.patch'
    command = [binary, '-C', receiver, 'history', 'browser-patch', bundle]

    def native(*, succeeds):
        return json.loads(run([binary, '--json', *command[1:]], root, succeeds=succeeds))

    def sdk(state):
        return json.loads(run([python, '-I', '-c', SDK, receiver, binary, bundle, version, state], root))

    matched = native(succeeds=True)
    assert matched['schema'] == 'fr-browser-handoff-check-1'
    assert matched['matches_browser_basis'] is True and matched['checked_files'] == 2
    assert matched['conflict_count'] == 0 and matched['conflicts'] == []
    assert matched['patch_sha256'] == digest(patch) and sdk('match') == matched
    assert run([*command, '--patch'], root) == patch.read_bytes()
    assert source.read_text() == SOURCE and config.read_text() == CONFIG
    run(['git', 'apply', '--check', patch], receiver)
    run(['git', 'apply', patch], receiver)
    assert source.read_text() == SOURCE.replace('def leaf', 'def result')
    run([sys.executable, '-B', '-c', 'from a import result; assert result() == 7'], receiver)
    run(['git', 'apply', '--reverse', patch], receiver)

    # The unedited dependency invalidates the review even though Git still accepts its hunks.
    drift = 'base = 9\n'
    config.write_text(drift)
    run(['git', 'apply', '--check', patch], receiver)
    stale = native(succeeds=False)
    assert stale['matches_browser_basis'] is False and stale['conflict_count'] == 1
    assert stale['conflicts'] == [{'path': 'config.py', 'reason': 'changed'}]
    assert sdk('stale') == stale
    assert run([*command, '--patch'], root, succeeds=False) == b''
    assert source.read_text() == SOURCE and config.read_text() == drift
    return {'patch_sha256': matched['patch_sha256'], 'checked_files': matched['checked_files'],
            'stale_conflict': stale['conflicts'][0]}


def check(dist, version, source, checker, root):
    manifest = qualify(dist, version, source, checker)
    native = f'fr-v{version}-{TARGET}.tar.gz'
    wasm = f'fun-refactor-v{version}-wasm.tar.gz'
    wheel = f'fun_refactor_ir-{version}-py3-none-any.whl'
    binary = unpack(dist / native, dist / (native + '.sha256'), root) / 'fr'
    browser = unpack(dist / wasm, dist / (wasm + '.sha256'), root)
    assert run([binary, '--version'], root).decode().strip() == 'fr ' + version
    env = root / 'venv'
    run([sys.executable, '-I', '-m', 'venv', env], root)
    python = env / 'bin/python'
    run([python, '-I', '-m', 'pip', 'install', '--no-index', '--no-deps', dist / wheel], root)
    os.environ['FUN_REFACTOR_CACHE'] = str(root / 'cache')
    delivery = handoff(binary, browser, python, version, root)

    proof = root / 'proof'
    proof.mkdir()
    commands = proof_lesson(binary, proof)
    lean = run(['lean', '--version'], proof).decode().strip()
    run(['lake', '-d', 'specs', 'clean'], proof)
    subprocess.run(['lake', '-d', 'specs', 'build', '--wfail'], cwd=proof, timeout=120, check=True)
    return {
        'schema': 'fr-installed-release-1', 'passed': True,
        'version': version, 'provenance': manifest['provenance'],
        'manifest_sha256': digest(dist / manifest_name(version)),
        'downloads': {name: manifest['files'][name] for name in (native, wasm, wheel)},
        'browser_delivery': delivery,
        'proof': {'lesson_commands': commands, 'lean': lean, 'independent_lake_build': True,
                  'claim': 'model theorem, not source correspondence'},
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dist', type=Path, required=True)
    parser.add_argument('--version', required=True)
    parser.add_argument('--source-commit', required=True)
    parser.add_argument('--checker-commit', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='fr-installed-release-') as tmp:
        receipt = check(args.dist.resolve(), args.version, args.source_commit, args.checker_commit, Path(tmp))
    with args.output.open('x') as output:
        json.dump(receipt, output, indent=2, sort_keys=True)
        output.write('\n')
