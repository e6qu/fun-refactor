"""Select existing evidence families without changing their acceptance rules."""
from __future__ import annotations

import hashlib
import importlib.util
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace('-', '_'), ROOT / 'tools' / (name + '.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


preflight = load('evidence-preflight')
REFINEMENT = 'refinement-evidence.yml'
SCALAR = frozenset(('flow-fixed-point', 'recursive-flow', 'flow-facts', 'imported-flow',
    'flow-cache', 'package-flow', 'package-reexports', 'module-aliases', 'expression-control',
    'call-binding', 'literal-defaults', 'namespace-packages', 'scalar-assignments',
    'compiler-profile', 'index-resolution', 'python-repositories', 'fixed-arity-probes'))
ROUTES = frozenset(('workflow-route-context', 'guide-body-context',
                    'recovery-delivery-context', 'source-repair-context'))
CORE = frozenset(('model-relations', 'model-comparisons', 'checked-outcomes',
                  'completion-workflows', 'structural', 'structural-change'))
DEPENDENCY = frozenset(('host-recovery', 'retained-proofs', 'resumable-correspondence', 'index-consumers'))
CONTEXTS = frozenset(('project-batch-context', 'task-bundle-context', 'task-change-context', 'workflow-context'))
SDK = frozenset(('agent-context-workspace', 'agent-guide-context', 'agent-runtime-context',
                 'native-intent-context', 'intent-action-context'))
LANGUAGE = frozenset(('checked-translation', 'python-effects', 'python-text-flow'))
EXTRA = frozenset(('python-contract', 'original-package-questions', 'current-project-changes',
                   'current-saved-work-cost', 'current-answer-storage-cost', 'change-scope'))
KNOWN = SCALAR | ROUTES | CORE | DEPENDENCY | CONTEXTS | SDK | LANGUAGE | EXTRA


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def plan(report, *, repository, branch, revision, prefix):
    require(report.get('schema') == 'fr-evidence-preflight-1', 'unknown freshness report')
    require(re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', repository), 'invalid repository')
    require(branch and branch != 'main' and not branch.startswith('-')
            and not any(c in branch for c in '\n\r\x00'), 'use a working branch')
    require(re.fullmatch('[0-9a-f]{40}', revision), 'need the exact source commit')
    require(re.fullmatch('[A-Za-z0-9][A-Za-z0-9_-]{0,47}', prefix), 'prefix must be 1..48 plain characters')
    reasons, paths, selected = {}, set(), set()
    for row in report['reports']:
        require(row['path'] not in paths, 'duplicate report path')
        paths.add(row['path'])
        names = set(row['selected_by'])
        require(names and names <= KNOWN, 'unmapped report selectors: ' + ', '.join(sorted(names - KNOWN)))
        require(row['state'] in ('current', 'stale', 'not-source-bound'),
                'repair invalid evidence before collection: ' + row['path'])
        if row['state'] == 'stale':
            require(row['changed_sources'], 'stale report has no changed inputs')
            selected.update(names)
            for name in names:
                reasons.setdefault(name, []).append({'path': row['path'], 'changed_sources': row['changed_sources']})
    nodes = []

    def add(key, workflow, inputs, *, dependencies=(), publishes=False):
        require(key not in {node['id'] for node in nodes}, 'duplicate qualification stage')
        nodes.append({'id': key, 'workflow': workflow, 'inputs': inputs,
                      'needs': list(dependencies), 'publishes': publishes})
        return key

    def collect(group):
        return add(group, REFINEMENT, {'group': group, 'prefix': prefix})

    def publish(group, inputs, dependencies):
        return add(group, REFINEMENT, {'group': group, 'prefix': prefix, **inputs},
                   dependencies=dependencies, publishes=True)

    scalar = bool(selected & SCALAR)
    if scalar:
        collections = {'flow': 'flow-contract', 'compiler': 'compiler-profile', 'index': 'index-resolution',
                       'repositories': 'python-repositories', 'python': 'python-contract',
                       'routes': 'workflow-routes', 'repair': 'source-repair', 'probes': 'fixed-arity-probes'}
        for group in collections.values():
            collect(group)
        publish('retain-scalar', {'evidence_runs': {key: {'run': group} for key, group in collections.items()}},
                collections.values())
    else:
        if 'python-contract' in selected:
            collect('python-contract')
            publish('retain-python-contract', {'collection_run': {'run': 'python-contract'}}, ['python-contract'])
        if selected & ROUTES:
            collect('workflow-routes')
            collect('source-repair')
            publish('retain-workflows', {'collection_run': {'run': 'workflow-routes'},
                                        'repair_run': {'run': 'source-repair'}}, ['workflow-routes', 'source-repair'])
    batches = {}
    for names, group in ((CORE, 'all'), (DEPENDENCY, 'dependency'), (CONTEXTS, 'contexts'), (SDK, 'sdk-contexts')):
        if selected & names:
            collect(group)
            batches[group] = {'run': group}
    if batches:
        publish('retain-ci-reports', {'evidence_runs': batches}, batches)
    if selected & LANGUAGE:
        collect('language-behavior')
        publish('retain-language-behavior', {'collection_run': {'run': 'language-behavior'}}, ['language-behavior'])
    if 'current-answer-storage-cost' in selected:
        add('storage-measure', 'saved-answer-improvement.yml', {'phase': 'measure'})
        add('storage-publish', 'saved-answer-improvement.yml',
            {'phase': 'publish', 'collection_run': {'run': 'storage-measure'}},
            dependencies=['storage-measure'], publishes=True)
    for selector, key, workflow, inputs in (
        ('original-package-questions', 'package-replay', 'recheck-text-package.yml', {'prefix': prefix}),
        ('current-project-changes', 'project-replay', 'project-changes-recheck.yml', {'prefix': prefix, 'run_ci': 'false'}),
        ('current-saved-work-cost', 'session-cost', 'project-session-cost.yml', {}),
        ('change-scope', 'change-scope', REFINEMENT, {'group': 'project-change-consumer-scope', 'prefix': prefix}),
    ):
        if selector in selected:
            add(key, workflow, inputs, publishes=True)
    # Reading-size projections and generated indexes follow the final published selectors.
    add('docs-review', REFINEMENT, {'group': 'docs-review', 'prefix': prefix},
        dependencies=[node['id'] for node in nodes], publishes=True)
    result = {'schema': 'fr-qualification-plan-1', 'repository': repository, 'branch': branch,
              'revision': revision, 'prefix': prefix, 'reasons': reasons, 'stages': nodes,
              'fresh_reports': sum(row['state'] == 'current' for row in report['reports']),
              'unbound_reports': [row['path'] for row in report['reports'] if row['state'] == 'not-source-bound'],
              'stale_reports': sum(row['state'] == 'stale' for row in report['reports']),
              'scope': 'Current evidence qualification. Historical studies, native admission and live calls remain separate.'}
    result['digest'] = digest(result)
    return result


def validate_plan(value):
    expected = value.copy()
    claimed = expected.pop('digest', None)
    require(claimed == digest(expected), 'qualification plan changed')
    require(value.get('schema') == 'fr-qualification-plan-1', 'unknown qualification plan')
    allowed = {REFINEMENT, 'saved-answer-improvement.yml', 'recheck-text-package.yml',
               'project-changes-recheck.yml', 'project-session-cost.yml'}
    seen = set()
    for stage in value['stages']:
        require(stage['workflow'] in allowed and stage['id'] not in seen, 'invalid qualification stage')
        require(set(stage['needs']) <= seen, 'stage dependency is missing or out of order')
        seen.add(stage['id'])
    return value


def inputs_for(stage, runs):
    def resolve(value):
        if isinstance(value, dict) and set(value) == {'run'}:
            require(value['run'] in runs, 'dependency has no successful run: ' + value['run'])
            return runs[value['run']]
        if isinstance(value, dict):
            return {key: resolve(child) for key, child in value.items()}
        return value
    result = {}
    for key, value in stage['inputs'].items():
        resolved = resolve(value)
        result[key] = json.dumps(resolved, sort_keys=True) if isinstance(resolved, dict) else str(resolved)
    return result
