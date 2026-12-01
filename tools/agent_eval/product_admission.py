"""Run all scripted native product workflows on a hosted runner, without live calls.

These receipts qualify hosted integration. Local admission still binds local binaries,
Python, the workstation guard and its independently measured resources.
"""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import platform
import sys

from . import bounded_host as host, client_memory_profile as memory
from . import product_plan as plan, product_runtime as runtime, selected_tasks as common
from .selected_native_probe import packages
from .selected_plan import ROOT, prepare, require


def native_environment(directory):
    """Give each rehearsal fresh client state, including Codex's required home."""
    env = packages.environment(directory)
    Path(env['CODEX_HOME']).mkdir(mode=0o700)
    env.update(PYTHONPATH=str(ROOT / 'tools'), PYTHONDONTWRITEBYTECODE='1')
    return env


class Sampler:
    def __init__(self, path):
        self.path = path
        self.size = 0
        self.peak = {'rss_bytes': 0, 'processes': []}
        self.started = host.elapsed_time()

    def __call__(self, group):
        import subprocess
        raw = subprocess.run(['ps', '-axo', 'pid=,ppid=,pgid=,rss=,time=,comm='],
                             capture_output=True, text=True, timeout=2, check=True).stdout
        rows, counter = memory.measured_processes(raw, group)
        rss = sum(row['rss_bytes'] for row in rows)
        record = {'elapsed_seconds': host.elapsed_time() - self.started, 'processes': rows, 'cpu_counter': counter}
        data = json.dumps(record, allow_nan=False).encode() + b'\n'
        require(self.size + len(data) <= 512 * 1024, 'native attribution trace exceeds its bound')
        with self.path.open('ab') as stream:
            stream.write(data)
        self.size += len(data)
        if rss > self.peak['rss_bytes']:
            self.peak = {'rss_bytes': rss, 'processes': rows}
        return rss, {row['pid']: row['cpu_seconds'] for row in rows}


def accepted(detail, resources, limits):
    require(type(detail) is dict, 'invalid native child result')
    # Admission has tighter time, CPU, disk and output limits than live attempts.
    ceilings = {'elapsed_seconds': limits['wall_seconds'],
                'sampled_aggregate_rss_bytes': limits['rss_bytes'] - runtime.RESERVE_BYTES,
                'sampled_cpu_seconds': limits['cpu_limit_seconds'],
                'sampled_disk_growth_bytes': limits['disk_bytes'], 'transcript_bytes': limits['transcript_bytes']}
    from .product_report import finite
    return (all(detail.get(key) is True for key in ('passed', 'complete_workflow', 'session_accounting', 'independent_patch_replay'))
            and detail.get('scripted_requests') == 2 and detail.get('scripted_errors') == 0
            and type(resources.get('exit_code')) is int and resources['exit_code'] == 0
            and resources.get('limits') == {'wall_seconds': limits['wall_seconds'], 'rss_bytes': limits['rss_bytes'],
                'cpu_seconds': limits['cpu_limit_seconds'], 'disk_bytes': limits['disk_bytes'],
                'transcript_bytes': limits['transcript_bytes']}
            and all(key in resources and resources[key] is None for key in ('stop_reason', 'monitor_error', 'launch_error'))
            and all(finite(resources.get(key)) and resources[key] <= limit for key, limit in ceilings.items()))


def run(fr, inputs, controls, lean_root, output, study='P5-initial'):
    require(os.environ.get('GITHUB_ACTIONS') == 'true' and sys.platform == 'linux', 'run hosted native controls on Linux GitHub runners')
    schedule = prepare(ROOT, study)
    receipt = runtime.validate_controls(json.loads(controls.read_text()), study)
    output.mkdir(parents=True, exist_ok=False)
    rows = {profile + '/' + task + '/' + setup: {'status': 'unstarted'}
            for profile in schedule['profiles'] for task in schedule['requirements']['tasks'] for setup in ('files', 'fr')}
    summary = {'schema': 'fr-product-hosted-admission-1', 'passed': False, 'environment': 'github-hosted',
               'study': study, 'local_admission': False, 'live_model_calls': 0, 'upstream_forwarding': False,
               'resource_revision': plan.RESOURCE_REVISION, 'run': os.environ['GITHUB_RUN_ID'],
               'source_commit': os.environ['GITHUB_SHA'], 'qualification_run': receipt['run'],
               'implementation': receipt['bindings'], 'fr_sha256': common.digest(fr),
               'client_sha256': {},
               'python': platform.python_version(),
               'checker_sha256': {name: common.digest(lean_root / 'bin' / name) for name in ('lean', 'lake', 'leanc')},
               'seed_sha256': receipt['seeds'], 'cases': rows}
    common.save(output / 'summary.json', summary)
    sandbox = ExitStack()
    try:
        clients = {name: packages.install(entry, output / ('client-' + name))
                   for name, entry in schedule['clients'].items()}
        summary['client_sha256'] = {name: common.digest(path) for name, path in clients.items()}
        summary['client_component_sha256'] = {'codex-code-mode-host': common.digest(clients['codex'].parent / 'codex-code-mode-host')}
        from .product_native_environment import install_sandbox, probe, sandbox_policy
        summary['client_component_sha256']['bwrap'] = install_sandbox(clients['codex'], schedule['clients']['codex'])
        summary['sandbox_policy'] = sandbox.enter_context(sandbox_policy(clients['codex'], output / 'sandbox-policy'))
        summary['sandbox_prerequisite'] = probe(clients['codex'], output / 'sandbox-prerequisite')
        for identity in rows:
            rows[identity] = {'status': 'running'}
            profile, task, setup = identity.split('/')
            directory = output / identity
            directory.mkdir(parents=True)
            env = native_environment(directory)
            limits = plan.task_limits(task, admission=True)
            command = [sys.executable, '-B', '-m', 'agent_eval.algorithm_admission', 'guarded',
                       '--fr', str(fr), '--client', str(clients[schedule['profiles'][profile]['client']]),
                       '--lean-root', str(lean_root), '--inputs', str(inputs / task), '--controls', str(controls),
                       '--output', str(directory), '--guard', str(ROOT / 'tools/agent_eval/product_admission.py'),
                       '--profile', profile, '--study', study, '--setup', setup]
            sampler, previous = Sampler(directory / 'samples.jsonl'), host.sample
            host.sample = sampler
            try:
                with (directory / 'controller.stdout').open('xb') as stdout, (directory / 'controller.stderr').open('xb') as stderr:
                    resources = host.run(command, b'', stdout, stderr, directory, env=env, cwd=ROOT, **limits)
            finally:
                host.sample = previous
            detail_path = directory / 'child.json'
            detail = json.loads(detail_path.read_text()) if detail_path.exists() else {'passed': False}
            passed = accepted(detail, resources, limits)
            rows[identity] = {'status': 'passed' if passed else 'failed', 'resources': resources,
                              'peak': sampler.peak, 'complete_workflow': detail,
                              'client_context_reserve_bytes': runtime.RESERVE_BYTES}
            common.save(output / 'summary.json', summary)
            require(passed, 'stop after failed native rehearsal; retain the failure and all unstarted combinations: ' + identity)
        summary['passed'] = True
    except Exception as error:
        summary['error'] = type(error).__name__ + ': ' + str(error)
        for row in rows.values():
            if row['status'] == 'running':
                row['status'] = 'failed'
        raise
    finally:
        try:
            sandbox.close()
        finally:
            common.save(output / 'summary.json', summary)
    return summary


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--study', choices=plan.STUDIES, default='P5-initial')
    for name in ('fr', 'inputs', 'controls', 'lean-root', 'output'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    run(args.fr.resolve(), args.inputs.resolve(), args.controls.resolve(), args.lean_root.resolve(), args.output.resolve(), args.study)
