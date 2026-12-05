#!/usr/bin/env python3
"""Plan, execute or resume complete current-evidence qualification on GitHub."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from qualification_plan import ROOT, plan, preflight, require
from qualification_runner import GitHub, Runner, new_state, save, validate_state


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT, text=True, timeout=60).strip()


def publication(output, request):
    require(os.environ.get('GITHUB_ACTIONS') == 'true', 'publication receipts require a GitHub runner')
    require(re.fullmatch(r'fr-qualification-[1-9][0-9]*-[a-z0-9-]+-[12]', request), 'invalid qualification request')
    source = os.environ['GITHUB_SHA']
    head = git('rev-parse', 'HEAD')
    require(not git('status', '--porcelain', '--untracked-files=no'), 'publisher left tracked files uncommitted')
    parent = source if head == source else git('rev-parse', 'HEAD^')
    require(parent == source, 'publication must contain at most one commit on its dispatch source')
    value = {'schema': 'fr-qualification-publication-1', 'request': request,
             'repository': os.environ['GITHUB_REPOSITORY'], 'branch': os.environ['GITHUB_REF_NAME'],
             'run_id': int(os.environ['GITHUB_RUN_ID']), 'source': source, 'head': head, 'parent': parent}
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(value, indent=2) + '\n')


def summary(state, output):
    plan = state['plan']
    lines = ['# Current evidence qualification', '',
             f'State: **{state["status"]}**. Source: `{plan["revision"]}`. Current head: `{state["expected_head"]}`.', '',
             f'{plan["stale_reports"]} stale reports selected; {plan["fresh_reports"]} current reports retained.', '',
             '| Stage | Outcome | Runs |', '| --- | --- | --- |']
    seconds = 0
    size = 0
    first_job_delays = []
    for stage in plan['stages']:
        row = state['stages'][stage['id']]
        runs = []
        for attempt in row['attempts']:
            run_id = attempt.get('run_id')
            if run_id:
                runs.append(f'[{run_id}](https://github.com/{plan["repository"]}/actions/runs/{run_id})')
            costs = attempt.get('costs', {})
            seconds += costs.get('job_seconds', 0)
            size += costs.get('artifact_bytes', 0)
            if 'first_job_delay_seconds' in costs:
                first_job_delays.append(costs['first_job_delay_seconds'])
        lines.append(f'| {stage["id"]} | {row["status"]} | {", ".join(runs)} |')
    lines += ['', f'Recorded child job time: {seconds:.1f} seconds. Compressed artifacts: {size} bytes.',
              f'Coordinator execution: {state["coordinator_seconds"]:.1f} seconds across retained attempts.',
              'Job duration includes setup and waiting; it is not processor work. Billing is unknown.',
              'These totals include failed child runs observed by this coordinator; running or unobserved work remains unmeasured.']
    if first_job_delays:
        lines += ['', f'Observed child dispatch-to-first-job intervals total {sum(first_job_delays):.1f} '
                  f'seconds across {len(first_job_delays)} runs. Intervals can overlap and include scheduling overhead.']
    if state.get('coordinator_runs'):
        lines += ['', 'Coordinator run IDs: ' + ', '.join(map(str, state['coordinator_runs'])) + '.']
    if state['status'] == 'waiting':
        lines += ['', 'The coordinator has released its runner. Continue from this checkpoint after a child completes.']
    if state.get('error'):
        lines += ['', 'Stopped: ' + state['error']]
    if state.get('ci'):
        lines += ['', 'Full CI request: ' + state['ci'].get('url', state['ci']['title']),
                  'Qualification does not establish the outcome of the full CI gate.']
    lines += ['', plan['scope'], '']
    output.write_text('\n'.join(lines))


def execute(args):
    require(os.environ.get('GITHUB_ACTIONS') == 'true', 'execute qualification on GitHub; local execution is disabled')
    require(os.environ.get('GITHUB_EVENT_NAME') == 'workflow_dispatch', 'qualification execution needs an explicit dispatch')
    require(os.environ.get('GITHUB_RUN_ATTEMPT') == '1',
            'do not rerun the coordinator; dispatch explicit resume with its retained checkpoint')
    repository = os.environ['GITHUB_REPOSITORY']
    branch = os.environ['GITHUB_REF_NAME']
    require(os.environ['GITHUB_REF'].startswith('refs/heads/') and branch != 'main', 'use a working branch')
    github = GitHub(repository, branch)
    require(branch != github.api('')['default_branch'], 'do not publish qualification directly to the default branch')
    if args.resume_run:
        previous = github.run(args.resume_run)
        require(previous['event'] == 'workflow_dispatch' and previous['status'] == 'completed'
                and previous['head_branch'] == branch
                and previous.get('head_repository', {}).get('full_name') == repository
                and previous['path'].split('@')[0] in ('.github/workflows/qualify-evidence.yml', '.github/workflows/refinement-evidence.yml'),
                'resume requires a completed qualification from this repository and branch')
        state = validate_state(github.artifact(args.resume_run, 'qualification-state'))
        require(state['plan']['repository'] == repository and state['plan']['branch'] == branch,
                'checkpoint repository or branch changed')
    else:
        revision = git('rev-parse', 'HEAD')
        require(github.head() == revision, 'branch moved before planning; dispatch the current revision')
        report = preflight.compute(ROOT)
        prefix = args.prefix or 'qualification-' + os.environ['GITHUB_RUN_ID']
        selected = plan(report, repository=repository, branch=branch, revision=revision, prefix=prefix)
        state = new_state(selected, int(os.environ['GITHUB_RUN_ID']), report)
    if 'GITHUB_RUN_ID' in os.environ:
        state.setdefault('coordinator_runs', []).append(int(os.environ['GITHUB_RUN_ID']))
    state['run_ci_requested'] = args.run_ci or state.get('run_ci_requested', False)
    save(args.output, state)
    runner = Runner(state, github, args.output, concurrency=args.concurrency)
    try:
        if args.resume_run:
            runner.resume()
        runner.execute(wait=args.operation != 'advance')
        if state['status'] == 'waiting':
            return
        git('fetch', '--no-tags', 'origin', state['expected_head'])
        git('checkout', '--detach', state['expected_head'])
        require(github.head() == state['expected_head'], 'branch changed before final freshness check')
        final = preflight.compute(ROOT)
        state['final_preflight'] = final
        require(final['passed'], 'published evidence is still stale; preserve this run and review the remaining dependencies')
        state['status'] = 'qualified'
        if state['run_ci_requested'] or state.get('ci'):
            runner.request_ci()
    except BaseException as error:
        state['status'] = 'stopped'
        state['error'] = str(error)
        raise
    finally:
        save(args.output, state)
        summary(state, args.output.with_name('summary.md'))
        if os.environ.get('GITHUB_STEP_SUMMARY'):
            with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as destination:
                destination.write(args.output.with_name('summary.md').read_text())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('operation', choices=['plan', 'advance', 'execute', 'publication'])
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--prefix', default='')
    parser.add_argument('--repository', default=os.environ.get('GITHUB_REPOSITORY', 'e6qu/fun-refactor'))
    parser.add_argument('--branch', default=os.environ.get('GITHUB_REF_NAME'))
    parser.add_argument('--resume-run', type=int)
    parser.add_argument('--concurrency', type=int, default=4)
    parser.add_argument('--run-ci', action='store_true')
    parser.add_argument('--request', default='')
    args = parser.parse_args()
    try:
        if args.operation == 'publication':
            publication(args.output, args.request)
        elif args.operation in ('advance', 'execute'):
            execute(args)
        else:
            report = preflight.compute(ROOT)
            result = plan(report, repository=args.repository, branch=args.branch or git('branch', '--show-current'),
                          revision=git('rev-parse', 'HEAD'), prefix=args.prefix or 'qualification-preview')
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(result, indent=2) + '\n')
            print(json.dumps(result, indent=2))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print('Qualification: ' + str(error), file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
