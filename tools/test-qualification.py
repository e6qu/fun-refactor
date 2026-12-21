"""Exercise qualification planning, interrupted dispatch and publication boundaries."""
import copy
import json
import os
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import qualification_plan as planner
from qualification_runner import GitHub, Runner, new_state, validate_state, verify_run

REVISION = 'a' * 40
REPOSITORY = 'e6qu/fun-refactor'
BRANCH = 'feat/qualification-test'


def report(*names, state='stale'):
    return {'schema': 'fr-evidence-preflight-1', 'passed': state != 'stale', 'reports': [
        {'path': f'tests/agent-eval/results/current-{name}/result.json', 'selected_by': [name],
         'state': state, 'changed_sources': ['src/lib.rs'] if state == 'stale' else []} for name in names]}


def make_plan(value):
    return planner.plan(value, repository=REPOSITORY, branch=BRANCH, revision=REVISION, prefix='qualification-test')


class Planning(unittest.TestCase):
    def test_fresh_inputs_do_not_recollect_behavior(self):
        result = make_plan(report(*planner.KNOWN, state='current'))
        self.assertEqual([stage['id'] for stage in result['stages']], ['docs-review'])
        self.assertEqual(result['fresh_reports'], len(planner.KNOWN))

    def test_any_scalar_change_preserves_the_atomic_retention_family(self):
        for name in planner.SCALAR:
            with self.subTest(selector=name):
                result = make_plan(report(name))
                nodes = {stage['id']: stage for stage in result['stages']}
                self.assertEqual(set(nodes['retain-scalar']['needs']), {'flow-contract', 'compiler-profile',
                    'index-resolution', 'python-repositories', 'python-contract', 'workflow-routes',
                    'source-repair', 'fixed-arity-probes'})
                self.assertNotIn('retain-python-contract', nodes)
                self.assertNotIn('retain-workflows', nodes)
                planner.validate_plan(result)

    def test_contract_only_and_route_only_changes_do_not_expand_to_scalar(self):
        self.assertEqual([node['id'] for node in make_plan(report('python-contract'))['stages']],
                         ['python-contract', 'retain-python-contract', 'docs-review'])
        self.assertEqual([node['id'] for node in make_plan(report('source-repair-context'))['stages']],
                         ['workflow-routes', 'source-repair', 'retain-workflows', 'docs-review'])

    def test_all_current_selectors_have_one_family_and_explicit_dependencies(self):
        result = make_plan(report(*sorted(planner.KNOWN)))
        planner.validate_plan(result)
        ids = [stage['id'] for stage in result['stages']]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertIn('change-scope', ids)
        self.assertIn('package-replay', ids)
        self.assertIn('project-replay', ids)
        self.assertIn('session-cost', ids)
        self.assertEqual(ids[-1], 'docs-review')
        self.assertEqual(set(result['stages'][-1]['needs']), set(ids[:-1]))
        replay = next(stage for stage in result['stages'] if stage['id'] == 'project-replay')
        self.assertEqual(replay['inputs']['run_ci'], 'false')

    def test_unmapped_selector_or_corruption_cannot_be_silently_skipped(self):
        for value in (report('new-current-report'), report('python-contract', state='error')):
            with self.assertRaises(ValueError):
                make_plan(value)
        value = report('python-contract')
        value['reports'].append(copy.deepcopy(value['reports'][0]))
        with self.assertRaisesRegex(ValueError, 'duplicate report'):
            make_plan(value)

    def test_plan_tampering_and_missing_successful_dependencies_refuse(self):
        value = make_plan(report('python-contract'))
        publisher = value['stages'][1]
        with self.assertRaisesRegex(ValueError, 'dependency'):
            planner.inputs_for(publisher, {})
        self.assertEqual(planner.inputs_for(publisher, {'python-contract': 17})['collection_run'], '17')
        value['stages'].pop(0)
        with self.assertRaisesRegex(ValueError, 'plan changed'):
            planner.validate_plan(value)

    def test_main_and_invalid_source_or_prefix_refuse(self):
        arguments = {'repository': REPOSITORY, 'branch': BRANCH, 'revision': REVISION, 'prefix': 'example'}
        for key, value in (('branch', 'main'), ('revision', 'HEAD'), ('prefix', '../outside')):
            with self.subTest(key=key), self.assertRaises(ValueError):
                planner.plan(report(), **{**arguments, key: value})

    def test_repository_current_selectors_are_all_mapped(self):
        selections = planner.preflight.selections(planner.preflight.Reader(planner.ROOT))
        names = {name for row in selections for name in row['selected_by']}
        self.assertLessEqual(names, planner.KNOWN)
        self.assertTrue(set(planner.preflight.CURRENT_CATALOG) <= names)


class FakeGitHub:
    def __init__(self):
        self.tip = REVISION
        self.runs = {}
        self.dispatches = []
        self.failure_titles = set()
        self.publications = {}
        self.fail_post = False
        self.fail_receipt = False
        self.visibility = True
        self.unstarted = 0
        self.auto_complete = True
        self.cost_calls = []

    def head(self):
        return self.tip

    def dispatch(self, workflow, inputs):
        run_id = len(self.runs) + 1
        title = inputs['qualification_id']
        row = {'id': run_id, 'event': 'workflow_dispatch', 'head_branch': BRANCH,
               'head_repository': {'full_name': REPOSITORY}, 'head_sha': self.tip,
               'path': '.github/workflows/' + workflow, 'display_title': title,
               'run_attempt': 1, 'status': 'in_progress', 'conclusion': None,
               'html_url': f'https://github.com/{REPOSITORY}/actions/runs/{run_id}'}
        self.runs[run_id] = row
        self.dispatches.append((workflow, inputs.copy(), self.tip))
        if self.fail_post:
            self.fail_post = False
            raise OSError('connection lost after accepted dispatch')

    def find(self, workflow, title):
        found = [row for row in self.runs.values() if row['display_title'] == title]
        return copy.deepcopy(found[0]) if found and self.visibility and not self.unstarted else None

    def starting(self, workflow):
        self.unstarted = max(0, self.unstarted - 1)
        return self.unstarted > 0

    def run(self, run_id):
        row = self.runs[run_id]
        if self.auto_complete:
            row['status'] = 'completed'
            row['conclusion'] = 'failure' if row['display_title'] in self.failure_titles else 'success'
        return copy.deepcopy(row)

    def publication(self, run_id):
        if self.fail_receipt:
            raise ValueError('missing publication artifact')
        if run_id not in self.publications:
            row = self.runs[run_id]
            head = f'{run_id:040x}'
            self.tip = head
            self.publications[run_id] = {'schema': 'fr-qualification-publication-1',
                'repository': REPOSITORY, 'branch': BRANCH, 'request': row['display_title'],
                'run_id': run_id, 'source': row['head_sha'], 'head': head, 'parent': row['head_sha']}
        return copy.deepcopy(self.publications[run_id])

    def costs(self, run_id, *, created_at=None):
        self.cost_calls.append(run_id)
        return {'job_seconds': 10, 'artifact_bytes': 123, 'billing': 'unknown'}


class Measurements(unittest.TestCase):
    def test_child_costs_include_first_job_delay_without_counting_skipped_jobs(self):
        github = GitHub(REPOSITORY, BRANCH)
        github.api = lambda path: {'jobs': [
            {'conclusion': 'skipped', 'started_at': '2026-12-01T04:51:01Z', 'completed_at': '2026-12-01T04:51:01Z'},
            {'conclusion': 'success', 'started_at': '2026-12-01T04:51:10Z', 'completed_at': '2026-12-01T04:52:00Z'},
            {'conclusion': 'failure', 'started_at': '2026-12-01T04:51:30Z', 'completed_at': '2026-12-01T04:52:12Z'},
        ]} if '/jobs?' in path else {'artifacts': [{'size_in_bytes': 123}]}
        result = github.costs(1, created_at='2026-12-01T04:51:00Z')
        self.assertEqual(result['job_seconds'], 92)
        self.assertEqual(result['first_job_delay_seconds'], 10)
        self.assertEqual(result['artifact_bytes'], 123)
        self.assertEqual(result['billing'], 'unknown')


class Execution(unittest.TestCase):
    def test_coordinator_rerun_refuses_before_dispatch_or_checkpoint_replacement(self):
        command = planner.load('qualify-evidence')
        with patch.dict(os.environ, {'GITHUB_ACTIONS': 'true', 'GITHUB_EVENT_NAME': 'workflow_dispatch',
                                     'GITHUB_RUN_ATTEMPT': '2'}):
            with self.assertRaisesRegex(ValueError, 'do not rerun the coordinator'):
                command.execute(None)

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.checkpoint = Path(temporary.name) / 'state.json'
        self.github = FakeGitHub()
        self.now = 0

    def sleep(self, seconds):
        self.now += seconds

    def runner(self, state, **kwargs):
        return Runner(state, self.github, self.checkpoint, poll_seconds=1,
                      clock=lambda: self.now, sleep=self.sleep, **kwargs)

    def state(self, *names):
        initial = report(*names)
        return new_state(make_plan(initial), 999, initial)

    def test_collectors_share_source_and_publishers_follow_each_other(self):
        state = self.state('python-contract', 'checked-translation')
        self.runner(state).execute()
        self.assertEqual(state['status'], 'collected')
        self.assertEqual(len(self.github.dispatches), 5)
        self.assertEqual([item[2] for item in self.github.dispatches[:2]], [REVISION, REVISION])
        publisher_sources = [item[2] for item in self.github.dispatches[2:]]
        self.assertEqual(len(set(publisher_sources)), 3)
        self.assertTrue(all(row['status'] == 'passed' for row in state['stages'].values()))
        self.assertEqual(json.loads(self.checkpoint.read_text())['expected_head'], self.github.tip)

    def test_failed_collection_stops_publication_and_resume_reuses_success(self):
        state = self.state('python-contract', 'checked-translation')
        self.github.failure_titles.add('fr-qualification-999-language-behavior-1')
        with self.assertRaisesRegex(ValueError, 'collection failed'):
            self.runner(state).execute()
        self.assertEqual(len(self.github.dispatches), 2)
        self.assertEqual(state['stages']['python-contract']['status'], 'passed')
        next_runner = self.runner(json.loads(self.checkpoint.read_text()))
        next_runner.resume()
        next_runner.execute()
        titles = [inputs['qualification_id'] for _, inputs, _ in self.github.dispatches]
        self.assertEqual(titles.count('fr-qualification-999-python-contract-1'), 1)
        self.assertIn('fr-qualification-999-language-behavior-2', titles)
        self.assertEqual(len(next_runner.state['stages']['language-behavior']['attempts']), 2)

    def test_advance_resumes_cancelled_collector_and_keeps_successful_sibling(self):
        state = self.state('python-contract', 'checked-translation')
        self.github.auto_complete = False

        def advance(resume=True):
            current = json.loads(self.checkpoint.read_text()) if resume else state
            runner = self.runner(current)
            if resume:
                runner.resume()
            return runner.execute(wait=False)

        self.assertEqual(advance(resume=False)['status'], 'waiting')
        self.assertEqual(self.now, 0)
        self.assertEqual(len(self.github.dispatches), 2)
        self.github.runs[1].update(status='completed', conclusion='success')
        self.github.runs[2].update(status='completed', conclusion='cancelled')
        with self.assertRaisesRegex(ValueError, 'collection failed'):
            advance()
        self.assertEqual(len(self.github.dispatches), 2)

        paused = advance()
        self.assertEqual(paused['stages']['python-contract']['status'], 'passed')
        self.assertEqual(paused['stages']['language-behavior']['attempts'][0]['conclusion'], 'cancelled')
        self.assertEqual(len(paused['stages']['language-behavior']['attempts']), 2)
        self.assertEqual(len(self.github.dispatches), 3)
        self.github.runs[3].update(status='completed', conclusion='success')
        self.assertEqual(advance()['status'], 'waiting')
        self.assertEqual(len(self.github.dispatches), 4)

        # The publisher finishes after the coordinator releases its runner.
        self.github.runs[4].update(status='completed', conclusion='success')
        receipt = self.github.publication(4)
        self.assertEqual(advance()['expected_head'], receipt['head'])
        self.assertEqual(self.github.dispatches[-1][2], receipt['head'])
        self.assertEqual(len(self.github.dispatches), 5)
        self.assertEqual(self.now, 0)

    def test_advance_refuses_a_stale_source_before_launching_more_work(self):
        state = self.state('python-contract')
        self.github.auto_complete = False
        self.runner(state).execute(wait=False)
        self.github.tip = 'b' * 40
        with self.assertRaisesRegex(ValueError, 'branch changed'):
            self.runner(json.loads(self.checkpoint.read_text())).resume()
        self.assertEqual(len(self.github.dispatches), 1)

    def test_recover_visible_dispatch_from_before_the_checkpoint(self):
        state = self.state('python-contract')
        stage = state['plan']['stages'][0]
        self.github.dispatch(stage['workflow'], {'qualification_id': 'fr-qualification-999-python-contract-1'})
        self.github.auto_complete = False
        self.runner(state).execute(wait=False)
        self.assertEqual(len(self.github.dispatches), 1)
        self.assertEqual(state['stages']['python-contract']['attempts'][0]['run_id'], 1)

    def test_lost_dispatch_reply_is_recovered_without_another_post(self):
        state = self.state('python-contract')
        self.github.fail_post = True
        with self.assertRaisesRegex(OSError, 'connection lost'):
            self.runner(state).execute()
        runner = self.runner(json.loads(self.checkpoint.read_text()))
        runner.resume()
        runner.execute()
        self.assertEqual(len(self.github.dispatches), 3)
        self.assertEqual(len(runner.state['stages']['python-contract']['attempts']), 1)

    def test_a_run_that_waits_to_start_is_not_a_lost_dispatch(self):
        self.github.unstarted = 100
        state = self.state('python-contract')
        runner = self.runner(state)
        runner.execute()
        self.assertEqual(runner.state['stages']['python-contract']['status'], 'passed')
        self.assertEqual(len(runner.state['stages']['python-contract']['attempts']), 1)
        self.assertEqual(len(self.github.dispatches), 3)

    def test_no_visible_dispatch_stops_without_duplicate_submission(self):
        self.github.visibility = False
        state = self.state('python-contract')
        with self.assertRaisesRegex(ValueError, 'dispatch is not visible'):
            self.runner(state).execute()
        self.assertEqual(len(self.github.dispatches), 1)

    def test_final_ci_lost_reply_and_repeated_resume_submit_only_once(self):
        state = self.state()
        self.github.fail_post = True
        with self.assertRaisesRegex(OSError, 'connection lost'):
            self.runner(state).request_ci()
        runner = self.runner(json.loads(self.checkpoint.read_text()))
        runner.request_ci()
        runner.request_ci()
        self.assertEqual(len(self.github.dispatches), 1)
        self.assertEqual(runner.state['ci']['run_id'], 1)

    def test_advance_persists_ci_request_without_running_freshness_or_ci_early(self):
        self.github.api = lambda path: {'default_branch': 'main'}
        self.github.auto_complete = False
        command = planner.load('qualify-evidence')
        args = SimpleNamespace(operation='advance', resume_run=None, output=self.checkpoint,
                               concurrency=1, run_ci=True, prefix='qualification-test')
        env = {'GITHUB_ACTIONS': 'true', 'GITHUB_EVENT_NAME': 'workflow_dispatch',
               'GITHUB_RUN_ATTEMPT': '1', 'GITHUB_RUN_ID': '999', 'GITHUB_REPOSITORY': REPOSITORY,
               'GITHUB_REF_NAME': BRANCH, 'GITHUB_REF': 'refs/heads/' + BRANCH}
        with patch.dict(os.environ, env, clear=True), patch.object(command, 'GitHub', return_value=self.github), \
                patch.object(command, 'git', return_value=REVISION) as git, \
                patch.object(command.preflight, 'compute', return_value=report(state='current')) as preflight:
            command.execute(args)
        state = json.loads(self.checkpoint.read_text())
        self.assertEqual(state['status'], 'waiting')
        self.assertEqual(state['coordinator_runs'], [999])
        self.assertTrue(state['run_ci_requested'])
        self.assertIsNone(state['ci'])
        self.assertEqual(preflight.call_count, 1)
        git.assert_called_once_with('rev-parse', 'HEAD')

    def test_cli_resume_recovers_existing_ci_without_repeating_the_flag(self):
        state = self.state()
        self.runner(state).execute()
        state['ci'] = {'title': 'fr-qualification-999-ci-1',
                       'revision': self.github.tip, 'run_id': 0}
        self.github.dispatch('ci.yml', {'qualification_id': state['ci']['title']})
        # The POST succeeded, but the prior coordinator never saved its response.
        state['status'] = 'stopped'
        state['error'] = 'lost dispatch response'
        self.github.runs[999] = {**self.github.runs[1], 'id': 999, 'status': 'completed'}
        self.github.api = lambda path: {'default_branch': 'main'}
        self.github.artifact = lambda run_id, name: copy.deepcopy(state)
        command = planner.load('qualify-evidence')
        args = SimpleNamespace(operation='execute', resume_run=999, output=self.checkpoint, concurrency=1, run_ci=False)
        environment = {'GITHUB_ACTIONS': 'true', 'GITHUB_EVENT_NAME': 'workflow_dispatch',
                       'GITHUB_RUN_ATTEMPT': '1', 'GITHUB_REPOSITORY': REPOSITORY,
                       'GITHUB_REF_NAME': BRANCH, 'GITHUB_REF': 'refs/heads/' + BRANCH}
        with patch.dict(os.environ, environment, clear=True), \
                patch.object(command, 'GitHub', return_value=self.github), \
                patch.object(command, 'git'), \
                patch.object(command.preflight, 'compute', return_value=report(state='current')):
            command.execute(args)
        saved = json.loads(self.checkpoint.read_text())
        self.assertEqual(saved['status'], 'qualified')
        self.assertEqual(saved['ci']['run_id'], 2)
        self.assertEqual(len(self.github.dispatches), 2)
        self.assertNotIn('error', saved)

    def test_final_ci_invisible_dispatch_preserves_intent(self):
        self.github.visibility = False
        state = self.state()
        for _ in range(2):
            with self.assertRaisesRegex(ValueError, 'CI dispatch is not visible'):
                self.runner(state).request_ci()
        self.assertEqual(len(self.github.dispatches), 1)

    def test_final_ci_changed_branch_refuses_before_submission(self):
        self.github.tip = 'b' * 40
        with self.assertRaisesRegex(ValueError, 'branch changed'):
            self.runner(self.state()).request_ci()
        self.assertEqual(self.github.dispatches, [])

    def test_outside_branch_change_stops_before_any_dispatch(self):
        state = self.state('python-contract')
        self.github.tip = 'b' * 40
        with self.assertRaisesRegex(ValueError, 'branch changed'):
            self.runner(state).execute()
        self.assertEqual(self.github.dispatches, [])

    def test_missing_publication_receipt_never_advances_the_head(self):
        state = self.state('python-contract')
        self.github.fail_receipt = True
        with self.assertRaisesRegex(ValueError, 'publication artifact'):
            self.runner(state).execute()
        self.assertEqual(state['expected_head'], REVISION)
        self.assertEqual(state['stages']['retain-python-contract']['status'], 'running')
        self.assertEqual(state['stages']['docs-review']['status'], 'pending')

    def test_publisher_completion_after_interruption_is_adopted_on_resume(self):
        state = self.state()
        runner = self.runner(state)
        stage = state['plan']['stages'][0]
        runner.launch(stage)
        run_id = state['stages']['docs-review']['attempts'][-1]['run_id']
        self.github.run(run_id)
        receipt = self.github.publication(run_id)
        resumed = self.runner(json.loads(self.checkpoint.read_text()))
        resumed.resume()
        resumed.execute()
        self.assertEqual(resumed.state['expected_head'], receipt['head'])
        self.assertEqual(len(self.github.dispatches), 1)

    def test_unrelated_publication_parent_refuses(self):
        state = self.state()
        runner = self.runner(state)
        runner.launch(state['plan']['stages'][0])
        receipt = self.github.publication(1)
        self.github.publications[1] = {**receipt, 'parent': 'c' * 40}
        with self.assertRaisesRegex(ValueError, 'unrelated branch update'):
            runner.execute()

    def test_deadline_keeps_pending_work_and_does_not_retry(self):
        state = self.state('python-contract')
        self.github.auto_complete = False
        with self.assertRaisesRegex(ValueError, 'deadline'):
            self.runner(state, deadline_seconds=2).execute()
        self.assertEqual(len(self.github.dispatches), 1)
        self.assertEqual(state['stages']['python-contract']['status'], 'running')
        self.assertEqual(state['stages']['retain-python-contract']['status'], 'pending')

    def test_resume_rejects_changed_source_run_and_unproved_success(self):
        state = self.state('python-contract')
        state['stages']['python-contract']['status'] = 'passed'
        with self.assertRaisesRegex(ValueError, 'lacks a successful'):
            validate_state(state)
        original = self.state('python-contract')
        self.github.failure_titles.add('fr-qualification-999-python-contract-1')
        with self.assertRaises(ValueError):
            self.runner(original).execute()
        self.github.runs[1]['head_sha'] = 'c' * 40
        self.github.runs[1]['conclusion'] = 'success'
        original['stages']['python-contract']['status'] = 'passed'
        original['stages']['python-contract']['attempts'][-1]['conclusion'] = 'success'
        with self.assertRaisesRegex(ValueError, 'different source'):
            self.runner(original).resume()

    def test_two_failed_attempts_stop_further_retries(self):
        state = self.state('python-contract')
        self.github.failure_titles.update(('fr-qualification-999-python-contract-1',
                                           'fr-qualification-999-python-contract-2'))
        for _ in range(2):
            runner = self.runner(state)
            runner.resume()
            with self.assertRaisesRegex(ValueError, 'collection failed'):
                runner.execute()
        runner = self.runner(state)
        runner.resume()
        with self.assertRaisesRegex(ValueError, 'hypothesis review'):
            runner.execute()
        self.assertEqual(len(self.github.dispatches), 2)

    def test_immutable_run_identity_rejects_forks_wrong_workflows_and_reruns(self):
        self.github.dispatch('refinement-evidence.yml', {'qualification_id': 'expected'})
        original = self.github.run(1)
        for changes in ({'head_repository': {'full_name': 'attacker/fork'}}, {'run_attempt': 2},
                        {'path': '.github/workflows/other.yml'}, {'head_branch': 'main'},
                        {'display_title': 'other'}, {'event': 'pull_request'}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                verify_run({**original, **changes}, repository=REPOSITORY, branch=BRANCH,
                           workflow='refinement-evidence.yml', revision=REVISION, title='expected')


if __name__ == '__main__':
    unittest.main()
