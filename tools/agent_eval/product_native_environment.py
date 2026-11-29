"""Diagnose hosted sandbox prerequisites without tasks or model requests."""
import argparse
import os
from pathlib import Path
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
    command = [str(binary), 'sandbox', '--permission-profile', ':workspace',
               '--cd', str(project), '--', '/bin/printf', 'FR_SANDBOX_READY\n']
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
              (output / 'sandbox.stdout').read_bytes() == b'FR_SANDBOX_READY\n')
    summary = {'schema': 'fr-product-native-environment-1', 'passed': passed,
               'local_admission': False, 'live_model_calls': 0, 'source_commit': os.environ['GITHUB_SHA'],
               'run': os.environ['GITHUB_RUN_ID'], 'client_sha256': common.digest(binary),
               'sandbox_resource_sha256': common.digest(binary.parent / 'codex-resources/bwrap'),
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
    probe(binary, args.output.resolve())
