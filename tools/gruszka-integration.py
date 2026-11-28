#!/usr/bin/env python3
"""Qualify exported declarations and real fr delivery with the pinned Gruszka bundle."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

import gruszka_check as checker

FIXTURE = '''prelude
import Init.Data.Int.DivMod.Lemmas
namespace GruszkaFixture
def keep (value : Bool) : Bool := value
theorem identity (value : Bool) : keep value = value := by rfl
theorem successor (n : Nat) : n + 1 > n := by omega
universe u
theorem polymorphic (α : Sort u) (x : α) : x = x := by rfl
end GruszkaFixture
'''


def small_export(wrong=False, axiom_root=False):
    rows = [{'meta': {'exporter': {'name': 'fr-negative-control', 'version': '1'},
                     'format': {'version': '3.1.0'}, 'lean': {'version': '4.28.0', 'githash': 'test'}}}]
    for index, name in enumerate(('P', 'Q', 'p', 'Target'), 1):
        rows.append({'in': index, 'str': {'pre': 0, 'str': name}})
    rows += [{'ie': 0, 'sort': 0},
             {'axiom': {'name': 1, 'type': 0, 'levelParams': [], 'isUnsafe': False}},
             {'axiom': {'name': 2, 'type': 0, 'levelParams': [], 'isUnsafe': False}},
             {'ie': 1, 'const': {'name': 1, 'us': []}},
             {'ie': 2, 'const': {'name': 2, 'us': []}},
             {'axiom': {'name': 3, 'type': 1, 'levelParams': [], 'isUnsafe': False}},
             {'ie': 3, 'const': {'name': 3, 'us': []}}]
    if axiom_root:
        rows.append({'axiom': {'name': 4, 'type': 1, 'levelParams': [], 'isUnsafe': False}})
    else:
        rows.append({'thm': {'name': 4, 'type': 2 if wrong else 1,
                             'value': 3, 'levelParams': [], 'all': [4]}})
    return '\n'.join(json.dumps(row) for row in rows) + '\n'


def listing(stream):
    rows, total = {}, 0
    for raw in iter(lambda: stream.readline(4097), b''):
        total += len(raw)
        checker.require(len(raw) <= 4096 and total <= 16 * 1024**2, 'reference listing exceeded its bounds')
        line = raw.decode().rstrip('\n')
        match = re.fullmatch(r'([a-f0-9]{64}) (axiom|def|thm|opaque|quot|inductive) (.+)', line)
        if match:
            value, kind, name = match.groups()
            key = kind + ' ' + name
            checker.require(key not in rows, 'duplicate exported declaration')
            rows[key] = value
    checker.require(rows, 'empty declaration listing')
    return rows


def prepare_export(tools, lean, project):
    env = checker.environment(lean, project)
    export = project / 'proof.susz'
    checker.run([lean / 'bin/lake', 'build', '--wfail'], project, env)
    checker.run([tools / 'bin/susz-olean', '-L', project / '.lake/build/lib/lean', '-L', lean / 'lib/lean',
                 'FrSpecs', '-o', export, '--jobs', '1', '--threads', '1', '--no-index'], project, env)


def compare_exporters(tools, lean, project):
    env = checker.environment(lean, project)
    export = project / 'proof.susz'
    with subprocess.Popen([str(tools / 'bin/susz'), 'digest', str(export), '--kernel', '--each'],
                          cwd=project, env=env, stdout=subprocess.PIPE) as process:
        actual = listing(process.stdout)
        checker.require(process.wait() == 0, 'Rust export digest failed')
    # The preceding case already checked this complete export with the kernel.
    # Release it before retaining the compressed reference export in scratch space.
    export.unlink()
    manifest = checker.load(tools / 'bin/provenance.json')
    reference = manifest['reference_exporter']
    checker.require({k: reference[k] for k in ('repository', 'commit')} == checker.policy()['reference_exporter']
                    and checker.digest(tools / 'bin/lean4export') == reference['sha256'], 'reference exporter differs')
    with subprocess.Popen([str(tools / 'bin/lean4export'), 'FrSpecs'], cwd=project, env=env,
                          stdout=subprocess.PIPE) as exporter:
        with gzip.open(project / 'reference.ndjson.gz', 'wb', compresslevel=1) as compressed:
            shutil.copyfileobj(exporter.stdout, compressed, length=65536)
        checker.require(exporter.wait() == 0, 'Lean reference exporter failed')
    # Neither the reference exporter nor the Rust export reader overlaps this reader.
    with subprocess.Popen(['gzip', '-dc', str(project / 'reference.ndjson.gz')],
                          cwd=project, env=env, stdout=subprocess.PIPE) as decompressor:
        with subprocess.Popen([str(tools / 'bin/susz'), 'digest', '-', '--kernel', '--each'],
                              cwd=project, env=env, stdin=decompressor.stdout, stdout=subprocess.PIPE) as reader:
            decompressor.stdout.close()
            expected = listing(reader.stdout)
            checker.require(reader.wait() == 0, 'Lean export digest failed')
        checker.require(decompressor.wait() == 0, 'reference decompression failed')
    differences = sorted(k for k in actual.keys() | expected.keys() if actual.get(k) != expected.get(k))
    checker.require(not differences, 'exporters disagree: ' + repr(differences[:12]))
    foundations = checker.axiom_foundations(tools)
    for declarations in foundations.values():
        for name, declaration in declarations.items():
            checker.require(expected.get(declaration['kind'] + ' ' + name) == declaration['digest'],
                            'approved axiom foundation differs from the independent exporter')
    print(json.dumps({'declarations': len(actual), 'declarations_sha256': checker.fingerprint(actual),
                      'agreement': True, 'axiom_foundations_sha256': checker.fingerprint(foundations),
                      'reference_exporter': reference}))


class Qualification:
    def __init__(self, args):
        self.args = args
        self.output = args.output
        self.output.mkdir(parents=True, exist_ok=True)
        self.work = self.output / 'work'
        self.work.mkdir(exist_ok=True)
        self.env = dict(os.environ, PATH=str(args.lean_prefix / 'bin') + os.pathsep + os.environ['PATH'],
                        LEAN_NUM_THREADS='1', FR_LEAN_JOBS='1')
        summary = self.output / 'summary.json'
        self.report = checker.load(summary) if summary.exists() else {
            'schema': 'fr-gruszka-integration-1', 'run': os.environ['GITHUB_RUN_ID'],
            'source_commit': os.environ['GITHUB_SHA'], 'policy_sha256': checker.digest(checker.POLICY),
            'platform': sys.platform, 'cases': [], 'completed_phases': [], 'passed': False,
            'reference_comparison_scope': 'complete generated-package import environment',
            'full_std_reference_comparison': 'unqualified: reference exporter exceeds 1 GiB'}

    def save(self):
        (self.output / 'summary.json').write_text(json.dumps(self.report, indent=2) + '\n')

    def run(self, name, argv, cwd, expected=0):
        directory = self.output / name
        directory.mkdir()
        with (directory / 'stdout').open('w+b') as stdout, (directory / 'stderr').open('w+b') as stderr:
            resources = checker.bounded_host.run([str(a) for a in argv], b'', stdout, stderr,
                self.work, cwd=cwd, env=self.env, **checker.policy()['limits'])
        output = (directory / 'stdout').read_text()
        row = {'name': name, 'expected_exit': expected, 'resources': resources,
               'stdout_sha256': checker.digest(directory / 'stdout'), 'stderr_sha256': checker.digest(directory / 'stderr')}
        row['passed'] = (resources['exit_code'] == expected and resources['stop_reason'] is None
                         and resources['monitor_error'] is None)
        self.report['cases'].append(row)
        self.save()
        checker.require(row['passed'], name + ' failed: ' + json.dumps(row) + '\n' + output[-4096:] +
                        (directory / 'stderr').read_text()[-4096:])
        return output

    def exports(self):
        std = self.work / 'stdlib'
        std.mkdir()
        (std / 'lakefile.toml').write_text(checker.LAKEFILE)
        (std / 'lean-toolchain').write_text('leanprover/lean4:v4.28.0\n')
        (std / 'FrSpecs.lean').write_text(FIXTURE.replace('prelude\nimport Init.Data.Int.DivMod.Lemmas', 'import Std'))
        self.run('stdlib-build-export', [sys.executable, '-B', __file__, '_prepare',
                 self.args.tools, self.args.lean_prefix, std], std)
        verdict = self.run('stdlib-kernel', [self.args.tools / 'bin/gruszka', std / 'proof.susz', '1'], std)
        checker.require(verdict.splitlines() == ['accepted'], 'Std needs full kernel acceptance')
        project = self.work / 'exports'
        project.mkdir()
        (project / 'lakefile.toml').write_text(checker.LAKEFILE)
        (project / 'lean-toolchain').write_text('leanprover/lean4:v4.28.0\n')
        (project / 'FrSpecs.lean').write_text(FIXTURE)
        self.run('fixture-build-export', [sys.executable, '-B', __file__, '_prepare',
                 self.args.tools, self.args.lean_prefix, project], project)
        verdict = self.run('fixture-kernel', [self.args.tools / 'bin/gruszka', project / 'proof.susz', '1'], project)
        checker.require(verdict.splitlines() == ['accepted'], 'fixture needs full kernel acceptance')
        output = self.run('independent-exporters', [sys.executable, '-B', __file__, '_compare',
                          self.args.tools, self.args.lean_prefix, project], project)
        self.report['export_comparison'] = json.loads(output)
        forged = self.work / 'forged-axioms'
        forged.mkdir()
        (forged / 'lakefile.toml').write_text(checker.LAKEFILE)
        (forged / 'lean-toolchain').write_text('leanprover/lean4:v4.28.0\n')
        (forged / 'FrSpecs.lean').write_text('prelude\naxiom propext : Prop\n'
            'axiom Classical.choice : propext\ntheorem forged : propext := Classical.choice\n')
        self.run('forged-axioms-build-export', [sys.executable, '-B', __file__, '_prepare',
                 self.args.tools, self.args.lean_prefix, forged], forged)
        verdict = self.run('forged-axioms-kernel', [self.args.tools / 'bin/gruszka', forged / 'proof.susz', '1'], forged)
        checker.require(verdict.splitlines() == ['accepted'], 'forged axioms must reach the policy check')
        # Keep the package free of precompiled inputs before the standalone fresh check.
        (forged / 'proof.susz').unlink()
        rejection = self.run('forged-axioms-policy', [sys.executable, '-B', self.args.tools / 'gruszka_check.py',
            '--package', forged, '--lean-prefix', self.args.lean_prefix, '--theorem', 'forged'], forged, expected=1)
        rejected = json.loads(rejection)
        checker.require(rejected['passed'] is False and 'nonstandard axiom foundation' in rejected['error'],
                        'forged axiom names did not reach the declaration identity check')
        for name, wrong, axiom_root in (('valid-assumption', False, False), ('incorrect-proof', True, False),
                                        ('axiom-root', False, True)):
            ndjson = self.work / (name + '.ndjson')
            ndjson.write_text(small_export(wrong, axiom_root))
            export = ndjson.with_suffix('.susz')
            self.run(name + '-pack', [self.args.tools / 'bin/susz', 'pack', ndjson, export,
                                     '--no-index', '--threads', '1'], project)
            result = self.run(name + '-kernel', [self.args.tools / 'bin/gruszka', export, '1'],
                              project, expected=1 if wrong else 0)
            checker.require(('rejected' in result) if wrong else result.strip() == 'accepted', 'unexpected kernel verdict')
            if not wrong:
                rejection = self.run(name + '-policy', [sys.executable, '-B', __file__, '_verify',
                         self.args.tools, self.args.lean_prefix, project, export, 'Target'], project, expected=1)
                reason = 'requested root must be a theorem' if axiom_root else 'unapproved axiom dependency'
                checker.require(reason in rejection, 'policy control failed for an unexpected reason')
        valid = (self.work / 'valid-assumption.susz').read_bytes()
        for name, data in (('truncated', valid[:30]), ('invalid-magic', b'BAD!' + valid[4:])):
            export = self.work / (name + '.susz')
            export.write_bytes(data)
            self.run(name, [sys.executable, '-B', __file__, '_verify', self.args.tools,
                           self.args.lean_prefix, project, export, 'Target'], project, expected=1)

    def fr(self, name, root, *args, expected=0):
        return json.loads(self.run(name, [self.args.fr, '--json', '--no-cache', '-C', root, *args], root, expected))

    def delivery(self):
        checker.require(self.args.fr is not None, 'delivery needs the compiled fr executable')
        for label, theorem in (('accepted', 'FrSpecs.keepModel_identity'), ('missing-root', 'FrSpecs.absent')):
            root = self.work / label
            (root / 'src').mkdir(parents=True)
            (root / 'src/lib.rs').write_text('pub fn keep(value: bool) -> bool { value }\n')
            (root / 'Cargo.toml').write_text('[workspace]\n')
            self.fr(label + '-init', root, 'spec', 'init', '--write')
            plan = self.fr(label + '-plan', root, 'spec', 'plan', 'src/lib.rs::keep', '--property', 'identity')
            (root / 'plan.json').write_text(json.dumps(plan))
            self.fr(label + '-scaffold', root, 'spec', 'scaffold', '--from', 'plan.json', '--write')
            bundle = root / '.fr/gruszka'
            shutil.copytree(self.args.tools, bundle, ignore=shutil.ignore_patterns('lean4export'))
            config = {'schema': 1, 'checks': [{'name': 'gruszka', 'cwd': '.', 'timeout_seconds': 60,
                'argv': [sys.executable, '-B', str(bundle / 'gruszka_check.py'), '--package', 'specs',
                         '--lean-prefix', str(self.args.lean_prefix), '--theorem', theorem],
                'covers': ['Complete exported proof and approved axiom dependencies.'],
                'identity_files': ['.fr/gruszka/bin/provenance.json',
                                   *['.fr/gruszka/' + n for n in checker.HELPERS]]}]}
            (root / '.fr/checks.json').write_text(json.dumps(config))
            target = 'specs/FrSpecs/SrcLibRsKeep.lean::keepModel_identity'
            if label == 'accepted':
                self.fr('proof-start', root, 'proof', 'start', target, '--draft', 'draft.tactics',
                        '--bytes', '8192', '--timeout-seconds', '30')
                rejected = self.fr('unfinished-draft', root, 'proof', 'check', target, '--draft', 'draft.tactics',
                                   '--bytes', '8192', '--timeout-seconds', '30', expected=1)
                checker.require(rejected['passed'] is False and rejected['receipt'] is None, 'unfinished proof accepted')
                (root / 'draft.tactics').write_text('exact True.intro\n')
                rejected = self.fr('incorrect-draft', root, 'proof', 'check', target, '--draft', 'draft.tactics',
                                   '--bytes', '8192', '--timeout-seconds', '30', expected=1)
                checker.require(rejected['passed'] is False and rejected['receipt'] is None, 'incorrect proof accepted')
            (root / 'draft.tactics').write_text('rfl\n')
            before = checker.digest(root / 'specs/FrSpecs/SrcLibRsKeep.lean')
            saved = self.fr(label + '-delivery', root, 'proof', 'save', target, '--draft', 'draft.tactics',
                            '--bytes', '8192', '--timeout-seconds', '30', '--deliver', 'change.patch',
                            expected=0 if label == 'accepted' else 1)
            delivered = label == 'accepted'
            checker.require(saved['delivery']['delivered'] is delivered and (root / 'change.patch').exists() is delivered,
                            'delivery did not obey the Gruszka check')
            checker.require(before != checker.digest(root / 'specs/FrSpecs/SrcLibRsKeep.lean'), 'proof was not saved')
            if not delivered:
                checker.require(saved['delivery']['stage'] == 'checks', 'delivery failed before the package check')
            if delivered:
                patch = (root / 'change.patch').read_text()
                checker.require('+  rfl' in patch, 'delivered patch omitted the proof')
                report = self.run('package-check', [sys.executable, '-B', bundle / 'gruszka_check.py', '--package',
                    root / 'specs', '--lean-prefix', self.args.lean_prefix, '--theorem', theorem], root)
                self.report['package_check'] = json.loads(report)
                (root / 'specs/FrSpecs/Orphan.lean').write_text('theorem impossible : False := by trivial\n')
                rejection = self.run('stale-build-and-orphan', [sys.executable, '-B', bundle / 'gruszka_check.py', '--package',
                    root / 'specs', '--lean-prefix', self.args.lean_prefix, '--theorem', theorem], root, expected=1)
                rejected = json.loads(rejection)
                checker.require(rejected['passed'] is False and 'lake rejected the check' in rejected['error'],
                                'orphan control failed for an unexpected reason')

    def complete(self, phase):
        self.report['completed_phases'].append(phase)
        self.report['passed'] = self.report['completed_phases'] == ['exports', 'delivery']
        self.save()


def main():
    if sys.argv[1:2] == ['_prepare']:
        prepare_export(*(Path(p) for p in sys.argv[2:5]))
        return
    if sys.argv[1:2] == ['_compare']:
        compare_exporters(*(Path(p) for p in sys.argv[2:5]))
        return
    if sys.argv[1:2] == ['_verify']:
        try:
            tools, lean, project, export = (Path(p) for p in sys.argv[2:6])
            checker.verify_export(export, tools, project, checker.environment(lean, project), [sys.argv[6]])
        except (ValueError, OSError) as error:
            print(str(error))
            sys.exit(1)
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--phase', choices=['exports', 'delivery'], required=True)
    parser.add_argument('--tools', type=Path, required=True)
    parser.add_argument('--lean-prefix', type=Path, required=True)
    parser.add_argument('--fr', type=Path)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    checker.require(os.environ.get('GITHUB_ACTIONS') == 'true', 'qualify on GitHub runners')
    case = Qualification(args)
    getattr(case, args.phase)()
    case.complete(args.phase)


if __name__ == '__main__':
    main()
