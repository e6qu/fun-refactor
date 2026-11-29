"""Diagnose hosted sandbox prerequisites without tasks or model requests."""
import argparse
import os
from pathlib import Path
import sys

from . import bounded_host as host, product_plan as plan, selected_tasks as common
from .product_admission import native_environment
from .selected_native_probe import packages
from .selected_plan import ROOT, require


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
    binary = packages.install(plan.prepare(ROOT, 'P5-initial')['clients']['codex'],
                              args.output.resolve().parent / 'environment-codex')
    probe(binary, args.output.resolve())
