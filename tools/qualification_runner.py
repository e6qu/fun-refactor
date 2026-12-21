"""Run a frozen evidence plan through authenticated GitHub workflows."""
from __future__ import annotations

from datetime import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import time
from urllib.parse import quote
import zipfile

from qualification_plan import digest, inputs_for, require, validate_plan

STATE_LIMIT = 8 * 1024 * 1024
# A busy GitHub lists a dispatched run minutes late; ten minutes of polling covers that.
DISCOVERY_CHECKS = 40
STARTING = {'queued', 'requested', 'waiting', 'pending'}


class GitHub:
    def __init__(self, repository, branch):
        self.repository, self.branch = repository, branch
        self.base = 'repos/' + repository

    def api(self, path, payload=None):
        command = ['gh', 'api', self.base + ('/' + path if path else '')]
        kwargs = {'capture_output': True, 'timeout': 60}
        if payload is not None:
            command += ['--method', 'POST', '--input', '-']
            kwargs['input'] = json.dumps(payload).encode()
        result = subprocess.run(command, **kwargs)
        require(result.returncode == 0, 'GitHub request failed: ' + path + '\n' + result.stderr.decode()[-2048:])
        return json.loads(result.stdout) if result.stdout.strip() else None

    def head(self):
        return self.api('git/ref/heads/' + quote(self.branch, safe='/'))['object']['sha']

    def run(self, run_id):
        return self.api('actions/runs/' + str(run_id))

    def dispatches(self, workflow):
        found = []
        for page in range(1, 6):
            rows = self.api('actions/workflows/' + workflow + '/runs?event=workflow_dispatch&branch='
                            + quote(self.branch, safe='') + f'&per_page=100&page={page}')['workflow_runs']
            found.extend(rows)
            if len(rows) < 100:
                break
        return found

    def find(self, workflow, title):
        found = [row for row in self.dispatches(workflow) if row.get('display_title') == title]
        require(len(found) <= 1, 'ambiguous dispatch identity: ' + title)
        return found[0] if found else None

    def starting(self, workflow):
        """GitHub gives a run its title when the run starts, so a waiting run has no identity yet."""
        return any(row.get('status') in STARTING for row in self.dispatches(workflow))

    def dispatch(self, workflow, inputs):
        self.api('actions/workflows/' + workflow + '/dispatches', {'ref': self.branch, 'inputs': inputs})

    def artifact(self, run_id, name):
        entries = self.api(f'actions/runs/{run_id}/artifacts?per_page=100')['artifacts']
        found = [entry for entry in entries if entry['name'] == name and not entry['expired']]
        require(len(found) == 1, 'need one retained artifact: ' + name)
        entry = found[0]
        require(entry['size_in_bytes'] <= STATE_LIMIT, 'checkpoint artifact exceeds limit')
        result = subprocess.run(['gh', 'api', self.base + f'/actions/artifacts/{entry["id"]}/zip'],
                                capture_output=True, timeout=60)
        require(result.returncode == 0 and len(result.stdout) <= STATE_LIMIT, 'cannot download bounded checkpoint')
        require('sha256:' + hashlib.sha256(result.stdout).hexdigest() == entry['digest'], 'checkpoint digest changed')
        with zipfile.ZipFile(io.BytesIO(result.stdout)) as archive:
            entries = archive.infolist()
            require(len(entries) == 1 and entries[0].file_size <= STATE_LIMIT, 'invalid checkpoint inventory')
            require(entries[0].filename in ('state.json', 'publication.json'), 'unexpected checkpoint filename')
            return json.loads(archive.read(entries[0]))

    def publication(self, run_id):
        return self.artifact(run_id, 'qualification-publication')

    def costs(self, run_id, *, created_at=None):
        jobs = []
        for page in range(1, 6):
            current = self.api(f'actions/runs/{run_id}/jobs?filter=latest&per_page=100&page={page}')['jobs']
            jobs.extend(current)
            if len(current) < 100:
                break
        def seconds(job):
            if not job.get('started_at') or not job.get('completed_at') or job['conclusion'] == 'skipped':
                return 0
            return max(0, (datetime.fromisoformat(job['completed_at'].replace('Z', '+00:00'))
                           - datetime.fromisoformat(job['started_at'].replace('Z', '+00:00'))).total_seconds())
        artifacts = self.api(f'actions/runs/{run_id}/artifacts?per_page=100')['artifacts']
        result = {'job_seconds': sum(seconds(job) for job in jobs),
                  'artifact_bytes': sum(entry['size_in_bytes'] for entry in artifacts),
                  'billing': 'unknown', 'scope': 'Job elapsed time and compressed artifact bytes; not CPU time or billed cost.'}
        starts = [job['started_at'] for job in jobs if job.get('started_at') and job['conclusion'] != 'skipped']
        if created_at and starts:
            result['first_job_delay_seconds'] = max(0, (datetime.fromisoformat(min(starts))
                                                        - datetime.fromisoformat(created_at)).total_seconds())
        return result


def verify_run(run, *, repository, branch, workflow, revision, title):
    require(run.get('event') == 'workflow_dispatch' and run.get('head_branch') == branch,
            'workflow event or branch changed')
    require(run.get('head_repository', {}).get('full_name') == repository, 'workflow repository changed')
    require(run.get('head_sha') == revision, 'workflow started on a different source commit')
    require(run.get('path', '').split('@')[0] == '.github/workflows/' + workflow, 'workflow path changed')
    require(run.get('display_title') == title, 'workflow dispatch identity changed')
    require(run.get('run_attempt') == 1, 'rerun child workflows are not reusable; retain the original outcome')


def new_state(plan, root_run, preflight):
    validate_plan(plan)
    require(type(root_run) is int and root_run > 0, 'need the orchestration run ID')
    return {'schema': 'fr-qualification-state-1', 'plan': plan, 'preflight': preflight,
            'root_run': root_run, 'expected_head': plan['revision'], 'status': 'running',
            'stages': {stage['id']: {'status': 'pending', 'attempts': []} for stage in plan['stages']},
            'coordinator_seconds': 0, 'ci': None}


def save(path, state):
    data = json.dumps(state, indent=2, sort_keys=True) + '\n'
    require(len(data.encode()) <= STATE_LIMIT, 'checkpoint exceeds limit')
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix('.tmp')
    temporary.write_text(data)
    temporary.replace(path)


def validate_state(state):
    from qualification_plan import plan as make_plan
    require(state.get('schema') == 'fr-qualification-state-1', 'unknown qualification checkpoint')
    plan = validate_plan(state['plan'])
    require(make_plan(state['preflight'], **{key: plan[key] for key in
            ('repository', 'branch', 'revision', 'prefix')}) == plan, 'checkpoint plan differs from its inputs')
    require(set(state['stages']) == {stage['id'] for stage in plan['stages']}, 'checkpoint stages changed')
    require(type(state['root_run']) is int and state['root_run'] > 0, 'invalid checkpoint run')
    require(re.fullmatch('[0-9a-f]{40}', state['expected_head']), 'invalid checkpoint head')
    for row in state['stages'].values():
        require(row['status'] in ('pending', 'dispatching', 'running', 'passed', 'failed'), 'invalid stage state')
        require(isinstance(row['attempts'], list) and len(row['attempts']) <= 2, 'invalid attempt history')
        for attempt in row['attempts']:
            require(re.fullmatch('[0-9a-f]{40}', attempt['revision']), 'invalid attempt revision')
            require(type(attempt.get('run_id', 0)) is int, 'invalid workflow run ID')
        if row['status'] == 'passed':
            require(row['attempts'] and row['attempts'][-1].get('conclusion') == 'success', 'passed stage lacks a successful run')
    return state


class Runner:
    def __init__(self, state, github, checkpoint, *, concurrency=4, poll_seconds=15,
                 deadline_seconds=19800, clock=time.monotonic, sleep=time.sleep):
        self.state = validate_state(state)
        self.plan = state['plan']
        self.github, self.checkpoint = github, checkpoint
        self.concurrency, self.poll_seconds = concurrency, poll_seconds
        require(1 <= concurrency <= 4, 'collect at most four families concurrently')
        self.clock, self.sleep = clock, sleep
        self.started = clock()
        self.deadline = self.started + deadline_seconds

    def persist(self):
        save(self.checkpoint, self.state)

    def check_head(self):
        require(self.github.head() == self.state['expected_head'],
                'branch changed outside this qualification; preserve the checkpoint and start a reviewed plan')

    def title(self, stage, number):
        return f'fr-qualification-{self.state["root_run"]}-{stage["id"]}-{number}'

    def successful_runs(self):
        return {key: row['attempts'][-1]['run_id'] for key, row in self.state['stages'].items()
                if row['status'] == 'passed'}

    def request_ci(self):
        """Submit the final gate once, including across a lost dispatch response."""
        self.check_head()
        request = self.state.get('ci')
        if request is None:
            request = {'title': f'fr-qualification-{self.state["root_run"]}-ci-1',
                       'revision': self.state['expected_head'], 'run_id': 0}
            self.state['ci'] = request
            self.persist()
            prior = self.github.find('ci.yml', request['title'])
            if prior:
                verify_run(prior, repository=self.plan['repository'], branch=self.plan['branch'],
                           workflow='ci.yml', revision=request['revision'], title=request['title'])
                request.update(run_id=prior['id'], url=prior['html_url'])
                self.persist()
                return
            self.github.dispatch('ci.yml', {'qualification_id': request['title']})
        require(request['revision'] == self.state['expected_head'], 'CI request source changed')
        checks = 0
        while checks < DISCOVERY_CHECKS:
            run = (self.github.run(request['run_id']) if request['run_id'] else
                   self.github.find('ci.yml', request['title']))
            if run:
                verify_run(run, repository=self.plan['repository'], branch=self.plan['branch'],
                           workflow='ci.yml', revision=request['revision'], title=request['title'])
                request.update(run_id=run['id'], url=run['html_url'])
                self.persist()
                return
            checks += 0 if self.github.starting('ci.yml') else 1
            self.sleep(self.poll_seconds)
        raise ValueError('CI dispatch is not visible; resume its saved identity without resubmitting')

    def verify(self, stage, attempt, run):
        verify_run(run, repository=self.plan['repository'], branch=self.plan['branch'],
                   workflow=stage['workflow'], revision=attempt['revision'], title=attempt['title'])

    def recover_dispatch(self, stage, attempt):
        run = self.github.find(stage['workflow'], attempt['title'])
        if run:
            self.verify(stage, attempt, run)
            attempt['run_id'] = run['id']
            self.state['stages'][stage['id']]['status'] = 'running'
            self.persist()
        elif not self.github.starting(stage['workflow']):
            attempt['discovery_checks'] = attempt.get('discovery_checks', 0) + 1
            self.persist()
            require(attempt['discovery_checks'] <= DISCOVERY_CHECKS,
                    'dispatch is not visible; preserve its identity and resume after checking GitHub')
        return run

    def launch(self, stage):
        self.check_head()
        row = self.state['stages'][stage['id']]
        require(len(row['attempts']) < 2, 'two failed attempts require a hypothesis review: ' + stage['id'])
        attempt = {'title': self.title(stage, len(row['attempts']) + 1),
                   'revision': self.state['expected_head'], 'run_id': 0}
        row['attempts'].append(attempt)
        row['status'] = 'dispatching'
        self.persist()
        arguments = inputs_for(stage, self.successful_runs())
        arguments['qualification_id'] = attempt['title']
        # Reconcile a previously accepted POST before sending another from a retained checkpoint.
        prior = self.github.find(stage['workflow'], attempt['title'])
        if prior:
            self.verify(stage, attempt, prior)
            attempt['run_id'] = prior['id']
            row['status'] = 'running'
            self.persist()
            print('Recovered ' + stage['id'] + ' as ' + attempt['title'], flush=True)
            return
        self.github.dispatch(stage['workflow'], arguments)
        self.recover_dispatch(stage, attempt)
        print('Dispatched ' + stage['id'] + ' as ' + attempt['title'], flush=True)

    def accept_publication(self, stage, attempt):
        receipt = self.github.publication(attempt['run_id'])
        require(receipt.get('schema') == 'fr-qualification-publication-1', 'unknown publication receipt')
        require(receipt['repository'] == self.plan['repository'] and receipt['branch'] == self.plan['branch'],
                'publication repository or branch changed')
        require(receipt['request'] == attempt['title'] and receipt['run_id'] == attempt['run_id'],
                'publication request changed')
        require(receipt['source'] == attempt['revision'], 'publication source changed')
        require(re.fullmatch('[0-9a-f]{40}', receipt['head']), 'invalid published head')
        require(receipt['parent'] == attempt['revision'], 'publication incorporated an unrelated branch update')
        require(self.github.head() == receipt['head'], 'branch advanced beyond the authenticated publication')
        attempt['publication'] = receipt
        self.state['expected_head'] = receipt['head']

    def poll(self, stage):
        row = self.state['stages'][stage['id']]
        attempt = row['attempts'][-1]
        run = self.github.run(attempt['run_id']) if attempt['run_id'] else self.recover_dispatch(stage, attempt)
        if not run:
            return
        self.verify(stage, attempt, run)
        if run['status'] != 'completed':
            return
        attempt['conclusion'] = run['conclusion']
        attempt['url'] = run['html_url']
        attempt['costs'] = self.github.costs(run['id'], created_at=run.get('created_at'))
        if run['conclusion'] == 'success':
            if stage['publishes']:
                self.accept_publication(stage, attempt)
            else:
                self.check_head()
            row['status'] = 'passed'
            print('Passed ' + stage['id'] + ': ' + run['html_url'], flush=True)
        else:
            row['status'] = 'failed'
            print('Stopped at ' + stage['id'] + ': ' + str(run['conclusion']), flush=True)
        self.persist()

    def resume(self):
        # A publisher may have committed after the previous coordinator stopped.
        running_publishers = [stage for stage in self.plan['stages'] if stage['publishes']
                              and self.state['stages'][stage['id']]['status'] in ('running', 'dispatching')]
        require(len(running_publishers) <= 1, 'concurrent publishers in checkpoint')
        for stage in running_publishers:
            self.poll(stage)
        if not running_publishers:
            self.check_head()
        for stage in self.plan['stages']:
            row = self.state['stages'][stage['id']]
            if row['status'] == 'passed':
                attempt = row['attempts'][-1]
                run = self.github.run(attempt['run_id'])
                self.verify(stage, attempt, run)
                require(run['status'] == 'completed' and run['conclusion'] == 'success', 'successful dependency changed')
            elif row['status'] == 'failed':
                require(not stage['publishes'] or self.github.head() == self.state['expected_head'],
                        'failed publisher changed the branch; inspect before resuming')
                row['status'] = 'pending'
        self.state['status'] = 'running'
        self.state.pop('error', None)
        self.persist()

    def execute(self, *, wait=True):
        """Reconcile and dispatch ready work, optionally leaving waits off the runner."""
        try:
            while True:
                require(self.clock() < self.deadline, 'coordinator deadline reached; resume the retained checkpoint')
                active = [stage for stage in self.plan['stages']
                          if self.state['stages'][stage['id']]['status'] in ('running', 'dispatching')]
                if not wait and not any(stage['publishes'] for stage in active):
                    self.check_head()
                for stage in active:
                    self.poll(stage)
                failed = [key for key, row in self.state['stages'].items() if row['status'] == 'failed']
                require(not failed, 'collection failed; explicit resume may retry: ' + ', '.join(failed))
                if all(row['status'] == 'passed' for row in self.state['stages'].values()):
                    self.check_head()
                    self.state['status'] = 'collected'
                    return self.state
                active = [stage for stage in self.plan['stages']
                          if self.state['stages'][stage['id']]['status'] in ('running', 'dispatching')]
                pending_collectors = [stage for stage in self.plan['stages'] if not stage['publishes']
                                      and self.state['stages'][stage['id']]['status'] == 'pending']
                if not any(stage['publishes'] for stage in active):
                    for stage in pending_collectors[:self.concurrency - len(active)]:
                        require(all(self.state['stages'][key]['status'] == 'passed' for key in stage['needs']),
                                'collector dependencies are not ready')
                        self.launch(stage)
                        active.append(stage)
                if not active and not pending_collectors:
                    stage = next(stage for stage in self.plan['stages']
                                 if self.state['stages'][stage['id']]['status'] == 'pending')
                    require(all(self.state['stages'][key]['status'] == 'passed' for key in stage['needs']),
                            'publisher dependencies are not ready')
                    self.launch(stage)
                if not wait:
                    self.state['status'] = 'waiting'
                    return self.state
                self.sleep(self.poll_seconds)
        except BaseException as error:
            self.state['status'] = 'stopped'
            self.state['error'] = str(error)
            raise
        finally:
            self.state['coordinator_seconds'] += max(0, self.clock() - self.started)
            self.persist()
