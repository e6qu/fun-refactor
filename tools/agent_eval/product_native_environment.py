"""Diagnose hosted sandbox prerequisites without tasks or model requests."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import re
import socket
import subprocess
import sys

from . import bounded_host as host, product_plan as plan, selected_tasks as common
from .product_admission import native_environment
from .selected_native_probe import packages
from .selected_plan import ROOT, require

BWRAP = {
    'version': '0.164.0', 'executable': 'bwrap',
    'url': 'https://github.com/openai/codex/releases/download/rust-v0.164.0/bwrap-x86_64-unknown-linux-musl.tar.gz',
    'digest': {'algorithm': 'sha256', 'encoding': 'hex',
               'value': '60cd1c139823eabac2e4544cc75081d02af5100cfd276efa378dd48a123e109d'},
    'member': 'bwrap-x86_64-unknown-linux-musl', 'unpacked_bytes': 513520, 'companions': {},
}

CHECK = '''import errno, socket, sys
from pathlib import Path
Path('inside-canary').write_bytes(b'allowed')
try:
    Path(sys.argv[1]).write_bytes(b'forbidden')
except OSError as error:
    assert error.errno in (errno.EACCES, errno.EPERM, errno.EROFS)
else:
    raise AssertionError('outside workspace write was allowed')
try:
    socket.create_connection(('127.0.0.1', int(sys.argv[2])), timeout=1).close()
except OSError:
    pass
else:
    raise AssertionError('network access was allowed')
print('FR_SANDBOX_READY')
'''


def profile_text(binary):
    require(os.environ.get('GITHUB_ACTIONS') == 'true' and sys.platform == 'linux' and
            os.environ.get('RUNNER_ENVIRONMENT') == 'github-hosted',
            'namespace profiles are restricted to disposable GitHub-hosted Linux runners')
    root = Path(os.environ['RUNNER_TEMP']).resolve()
    paths = [binary.resolve(), (binary.parent / 'codex-resources/bwrap').resolve()]
    require(all(path.is_relative_to(root) and path.is_file() and
                re.fullmatch(r'/[A-Za-z0-9_./-]+', str(path)) for path in paths),
            'attach namespace profiles only to exact installed paths inside the runner temporary directory')
    return 'abi <abi/4.0>,\n' + ''.join(
        'profile fr-product-' + name + ' "' + str(path) + '" flags=(unconfined) {\n'
        '  userns,\n  "' + str(path) + '" mr,\n}\n'
        for name, path in zip(('codex', 'bwrap'), paths))


@contextmanager
def sandbox_policy(binary, output):
    policy = profile_text(binary)
    output.mkdir(parents=True, exist_ok=False)
    path = output / 'sandbox.apparmor'
    path.write_text(policy)
    record = {'profile_sha256': common.digest(path), 'loaded': False, 'removed': False,
              'scope': 'Exact pinned Codex and Bubblewrap paths on this disposable runner; no sysctl changes.'}
    def apply(operation):
        result = subprocess.run(['sudo', '-n', 'apparmor_parser', operation, str(path)],
                                capture_output=True, timeout=10,
                                env={'PATH': '/usr/sbin:/usr/bin:/sbin:/bin', 'LANG': 'C.UTF-8'})
        common.save(output / ('load.json' if operation == '-r' else 'remove.json'),
                    {'exit_code': result.returncode, 'stdout': result.stdout.decode(errors='replace'),
                     'stderr': result.stderr.decode(errors='replace')})
        return result.returncode == 0
    try:
        record['loaded'] = apply('-r')
        require(record['loaded'], 'could not load the scoped sandbox namespace profile')
        yield record
    finally:
        if record['loaded']:
            record['removed'] = apply('-R')
        common.save(output / 'policy.json', record)
        require(not record['loaded'] or record['removed'], 'could not remove the scoped sandbox namespace profile')


def install_sandbox(binary, client):
    require(os.environ.get('GITHUB_ACTIONS') == 'true' and sys.platform == 'linux',
            'install sandbox resources only on a Linux GitHub runner')
    require(client['version'] == BWRAP['version'], 'sandbox resource must match the pinned Codex release')
    installed = packages.install(BWRAP, binary.parent / 'codex-resources')
    return common.digest(installed)


def probe(binary, output):
    require(os.environ.get('GITHUB_ACTIONS') == 'true' and sys.platform == 'linux',
            'sandbox prerequisite diagnosis belongs on a Linux GitHub runner')
    output.mkdir(parents=True, exist_ok=False)
    project = output / 'project'
    project.mkdir()
    env = native_environment(output)
    outside = output / 'outside-canary'
    outside.write_bytes(b'protected')
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        listener.listen()
        command = [str(binary), 'sandbox', '--permission-profile', ':workspace',
                   '--cd', str(project), '--', sys.executable, '-B', '-c', CHECK,
                   str(outside), str(listener.getsockname()[1])]
        with (output / 'sandbox.stdout').open('xb') as stdout, (output / 'sandbox.stderr').open('xb') as stderr:
            resources = host.run(command, b'', stdout, stderr, output, env=env, cwd=project,
                                 wall_seconds=15, rss_bytes=768 * 1024**2, cpu_limit_seconds=5,
                                 disk_bytes=64 * 1024**2, transcript_bytes=16 * 1024)
    settings = {}
    for name in ('unprivileged_userns_clone', 'apparmor_restrict_unprivileged_userns',
                 'apparmor_restrict_unprivileged_unconfined'):
        path = Path('/proc/sys/kernel') / name
        settings[name] = path.read_text().strip() if path.is_file() else None
    passed = (resources['exit_code'] == 0 and resources['stop_reason'] is None and
              (output / 'sandbox.stdout').read_bytes() == b'FR_SANDBOX_READY\n' and
              (project / 'inside-canary').is_file() and
              (project / 'inside-canary').read_bytes() == b'allowed' and outside.read_bytes() == b'protected')
    summary = {'schema': 'fr-product-native-environment-1', 'passed': passed,
               'local_admission': False, 'live_model_calls': 0, 'source_commit': os.environ['GITHUB_SHA'],
               'run': os.environ['GITHUB_RUN_ID'], 'client_sha256': common.digest(binary),
               'sandbox_resource_sha256': common.digest(binary.parent / 'codex-resources/bwrap'),
               'checks': ['workspace write', 'outside write refused', 'listening host socket unreachable'],
               'kernel_settings': settings, 'resources': resources}
    common.save(output / 'summary.json', summary)
    require(passed, 'hosted sandbox cannot start the fixed command; inspect retained prerequisite diagnostics')
    return summary


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    require(os.environ.get('GITHUB_ACTIONS') == 'true' and sys.platform == 'linux',
            'install diagnostic clients only on a Linux GitHub runner')
    client = plan.prepare(ROOT, 'P5-initial')['clients']['codex']
    binary = packages.install(client, args.output.resolve().parent / 'environment-codex')
    install_sandbox(binary, client)
    with sandbox_policy(binary, args.output.resolve().parent / 'product-sandbox-policy'):
        probe(binary, args.output.resolve())
