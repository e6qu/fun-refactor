"""Check dictionary unions and pair updates against independent Python execution."""
import pytest

from test_graph_analysis import analyze, execute
from test_list_sequences import program


@pytest.mark.parametrize('body,expected', [
    ('values = {"token": read()}\nmerged = values | {"token": 0}\nsend(merged["token"])\nsend(values["token"])', ['0', 'Customer']),
    ('values = {"token": read()}\nmerged = {} | values\nmerged["token"] = 0\nsend(values["token"])', ['Customer']),
    ('inner = [read()]\nvalues = {"token": inner}\nmerged = values | {}\nmerged["token"][0] = 0\nsend(inner[0])', ['0']),
    ('values = {1: read()} | {True: 0}\nsend(values[1])', ['0']),
    ('values = {"a": 0, "b": read()} | {"a": 1, "c": 2}\nsend(values)', ["{'a': 1, 'b': 'Customer', 'c': 2}"]),
    ('values = {"token": read()}\nalias = values\nvalues |= {"token": 0}\nsend(alias["token"])', ['0']),
    ('values = {}\nalias = values\nvalues |= [("token", read())]\nsend(alias["token"])', ['Customer']),
    ('values = {"token": read()}\nvalues |= values\nsend(values["token"])', ['Customer']),
    ('inner = [read()]\nvalues = {}\nvalues |= (("token", inner),)\nvalues["token"][0] = 0\nsend(inner[0])', ['0']),
    ('values = dict([("token", read()), ("token", 0)])\nsend(values["token"])', ['0']),
    ('values = dict((("token", read()),), token=0)\nsend(values["token"])', ['0']),
    ('values = dict([[None, read()], [1, 0], [True, read()]])\nsend(values[None])\nsend(values[1])', ['Customer', 'Customer']),
    ('key = "token"\nvalues = dict([(key, read())])\nsend(values["token"])', ['Customer']),
    ('values = {}\nvalues.update([("token", read())])\nsend(values["token"])', ['Customer']),
    ('values = {"token": read()}\nvalues.update((("token", 0),))\nsend(values["token"])', ['0']),
    ('inner = [read()]\nvalues = dict([("token", inner)])\nvalues["token"][0] = 0\nsend(inner[0])', ['0']),
    ('values = {"token": read()}\ntry:\n    values.update([("token", 0), ("bad",)])\nexcept ValueError:\n    send(values["token"])', ['0']),
    ('values = {"token": read()}\ntry:\n    values |= [("token", 0), 1]\nexcept TypeError:\n    send(values["token"])', ['0']),
    ('values = {"token": read()}\ntry:\n    values.update([("token", 0), ([], 1)])\nexcept TypeError:\n    send(values["token"])', ['0']),
    ('values = {"token": read()}\ntry:\n    values.update([("other", 0), ("bad",)], token=0)\nexcept ValueError:\n    send(values["token"])', ['Customer']),
    ('values = {"token": read()}\ntry:\n    values.update({"token": 0}, {})\nexcept TypeError:\n    send(values["token"])', ['Customer']),
    ('values = {"token": read()}\ntry:\n    values | [("token", 0)]\nexcept TypeError:\n    send(values["token"])', ['Customer']),
    ('values = {"token": read()}\ntry:\n    0 | values\nexcept TypeError:\n    send(values["token"])', ['Customer']),
    ('values = {"token": read()}\ntry:\n    values |= None\nexcept TypeError:\n    send(values["token"])', ['Customer']),
])
@pytest.mark.parametrize('renamed', [False, True])
def test_mapping_operations_match_python(tmp_path, body, expected, renamed):
    source = program(body, renamed=renamed)
    assert execute(source, 'Customer') == expected
    report = analyze(tmp_path, source)
    assert report['complete'], report['cutoffs']
    assert bool(report['witnesses']) is ('Customer' in str(expected))


@pytest.mark.parametrize('expression', ['values | relay(values)', 'dict(relay(values))'])
def test_operands_are_evaluated_before_mapping_contents_are_read(tmp_path, expression):
    source = program(f'values = {{"token": read()}}\nmerged = {expression}\nsend(merged["token"])',
                     'def relay(table):\n    table["token"] = 0\n    return table\n')
    assert execute(source, 'Customer') == ['0']
    report = analyze(tmp_path, source)
    assert report['complete'] and not report['witnesses'], report['cutoffs']


def test_helper_failure_and_cleanup_preserve_partial_mapping_updates(tmp_path):
    source = program('values = {"token": read()}\ntry:\n    relay(values)\nexcept ValueError:\n    send(values["token"])',
        'def relay(table):\n    try:\n        table |= [("token", 0), ("bad",)]\n    finally:\n        table["other"] = 1\n')
    assert execute(source, 'Customer') == ['0']
    report = analyze(tmp_path, source)
    assert report['complete'] and not report['witnesses'], report['cutoffs']


@pytest.mark.parametrize('call', ['dict(pairs, spare=change(pairs))', 'relay(pairs, change(pairs))'])
def test_pair_contents_are_read_after_all_call_arguments(tmp_path, call):
    source = program(f'pairs = [["token", read()]]\nvalues = {call}\nsend(values["token"])',
        'def change(pairs):\n    pairs[0][1] = 0\n    return 1\n'
        'def relay(pairs, unused):\n    return dict(pairs)\n')
    assert execute(source, 'Customer') == ['0']
    report = analyze(tmp_path, source)
    assert report['complete'] and not report['witnesses'], report['cutoffs']


def test_known_pair_keys_survive_helper_binding_and_reads(tmp_path):
    source = program('keys = ["token"]\nvalues = relay(keys[0], read())\nsend(values["token"])',
                     'def relay(key, value):\n    return dict([(key, value)])\n')
    assert execute(source, 'Customer') == ['Customer']
    report = analyze(tmp_path, source)
    assert report['complete'] and report['witnesses'], report['cutoffs']


@pytest.mark.parametrize('body', [
    'values = dict([(read(), 0)])\nsend(values)',
    'values = {"token": read()}\nvalues |= arbitrary()\nsend(values)',
    'values = {"token": read()}\nmerged = values | arbitrary()\nsend(merged)',
    'key = "first"\nif read():\n    key = "second"\nvalues = dict([(key, 0)])\nsend(values)',
])
def test_unknown_protocols_keys_and_targets_remain_incomplete(tmp_path, body):
    report = analyze(tmp_path, program(body))
    assert not report['complete'] and report['cutoffs']


@pytest.mark.parametrize('count,complete', [(64, True), (65, False)])
@pytest.mark.parametrize('operation', ['values | extra', 'values.update(extra)', 'values |= extra'])
def test_combined_mapping_budget(tmp_path, count, complete, operation):
    pairs = ', '.join(f'"k{i}": 0' for i in range(count - 1))
    body = f'values = {{{pairs}}}\nextra = {{"token": read()}}\n'
    body += f'merged = {operation}\nsend(merged)' if operation == 'values | extra' else f'{operation}\nsend(values)'
    report = analyze(tmp_path, program(body))
    assert report['complete'] is complete, report['cutoffs']
    if complete:
        assert report['witnesses']


@pytest.mark.parametrize('module', ['helpers', 'moved_helpers'])
def test_imported_mapping_update_invalidates_cached_answers(tmp_path, module):
    import json
    import subprocess
    import sys
    from fr_ir.runtime import FrClient
    from fr_ir.context import MemoryObjectStore
    from fr_ir.flow import FlowCache
    from test_graph_analysis import ROOT

    helper = tmp_path / (module + '.py')
    helper.write_text('def relay(table):\n    table |= {}\n')
    source = program('values = {"token": read()}\nrelay(values)\nsend(values["token"])', f'from {module} import relay\n')
    analyze(tmp_path, source)
    client = FrClient(tmp_path, executable=str(ROOT / 'target/debug/fr'), max_output_bytes=1048576)
    cache = FlowCache(MemoryObjectStore())

    def query(selected):
        handle = client.project('find', 'entry').definition_target().handle
        return selected.analyze(client, handle, standard_library=('builtins',),
                                rules=tmp_path / 'rules.json', context='html', steps=4096,
                                depth=8, max_bytes=1048576, summaries=True, imports=True)

    def runtime():
        driver = ('import sys,json\n' + f'sys.path.insert(0, {str(tmp_path)!r})\n'
                  'sent=[]\ndef read(): return "Customer"\ndef send(value): sent.append(value)\n'
                  + source + '\nentry()\nprint(json.dumps(sent))\n')
        return json.loads(subprocess.check_output([sys.executable, '-I', '-B', '-c', driver], text=True, timeout=10))

    assert runtime() == ['Customer']
    cold = query(cache)
    assert cold.report.at('/complete') and cold.witnesses
    assert query(cache).reused
    helper.write_text('def relay(table):\n    table |= [("token", 0)]\n')
    assert runtime() == [0]
    changed = query(cache)
    assert not changed.reused and changed.report.at('/complete') and not changed.witnesses
    fresh = query(FlowCache(MemoryObjectStore()))
    assert changed.witnesses == fresh.witnesses
    for pointer in ('/input_digest', '/completion', '/cutoffs', '/events'):
        assert changed.report.at(pointer) == fresh.report.at(pointer)


def pending_workspace(root, helper, body, moved):
    if moved:
        package = root / 'dispatch'
        package.mkdir()
        (package / '__init__.py').write_text('')
        path, module, name = package / 'routes.py', 'dispatch.routes', 'finish_work'
        helper = helper.replace('take_work', name).replace('table', 'queue')
        body = body.replace('take_work', name)
    else:
        path, module, name = root / 'worker.py', 'worker', 'take_work'
    path.write_text(helper)
    return path, program(body, f'from {module} import {name}\n')


def run_pending_workspace(root, value):
    import json
    import subprocess
    import sys

    driver = (
        'import json, runpy, sys\n'
        'sys.path.insert(0, sys.argv[1])\n'
        'sent = []\n'
        'def read(): return sys.argv[2]\n'
        'def send(value): sent.append(value)\n'
        'namespace = runpy.run_path(sys.argv[1] + "/subject.py", '
        'init_globals={"read": read, "send": send})\n'
        'namespace["entry"]()\n'
        'print(json.dumps(sent))\n'
    )
    return json.loads(subprocess.check_output(
        [sys.executable, '-I', '-B', '-c', driver, str(root), value], text=True, timeout=10,
    ))


def only_pending_witness(report, source, expected):
    witnesses = report['witnesses']
    assert len(witnesses) == 1, witnesses
    site = witnesses[0]['site']
    assert site['path'] == 'subject.py'
    span = site['location']['span']
    assert source.encode()[span['start']:span['end']].decode() == expected


@pytest.mark.parametrize('moved', [False, True])
def test_imported_popitem_returns_the_latest_pair_and_preserves_aliases(tmp_path, moved):
    helper = 'def take_work(table):\n    return table.popitem()\n'
    body = ('payload = [read()]\n'
            'pending = {"older": 0, ("job", 1): payload}\n'
            'alias = pending\n'
            'key, item = take_work(pending)\n'
            'send(key[0])\n'
            'send(item[0])\n'
            'item[0] = 0\n'
            'send(payload[0])\n'
            'send(alias)')
    _, source = pending_workspace(tmp_path, helper, body, moved)
    report = analyze(tmp_path, source)
    for value in ('Customer A', 'Customer B'):
        assert run_pending_workspace(tmp_path, value) == ['job', value, 0, {'older': 0}]
    assert report['complete'], report['cutoffs']
    only_pending_witness(report, source, 'send(item[0])')


@pytest.mark.parametrize('moved', [False, True])
def test_imported_popitem_failure_preserves_work_and_invalidates_saved_trace(tmp_path, moved):
    from fr_ir.context import MemoryObjectStore
    from fr_ir.flow import FlowCache
    from fr_ir.runtime import FrClient
    from test_graph_analysis import ROOT

    helper = ('def take_work(table, delivered):\n'
              '    key, item = table.popitem()\n'
              '    delivered.append(item)\n'
              '    table.popitem()\n'
              '    table.popitem()\n'
              '    delivered[0] = 0\n')
    body = ('pending = {"older": 0, "newest": read()}\n'
            'alias = pending\n'
            'delivered = []\n'
            'try:\n'
            '    take_work(alias, delivered)\n'
            '    send(read())\n'
            'except LookupError:\n'
            '    send(alias)\n'
            '    send(delivered[0])')
    path, source = pending_workspace(tmp_path, helper, body, moved)
    direct = analyze(tmp_path, source)
    for value in ('Customer A', 'Customer B'):
        assert run_pending_workspace(tmp_path, value) == [{}, value]
    assert direct['complete'], direct['cutoffs']
    assert not direct['completion']['may_raise']
    only_pending_witness(direct, source, 'send(delivered[0])')

    relative = path.relative_to(tmp_path).as_posix()
    events = [event for event in direct['events'] if event.get('exception') == 'KeyError']
    assert events
    expected = 'queue.popitem()' if moved else 'table.popitem()'
    # Summary solving can visit a site more than once. Every event must locate
    # the same certain failure, not an earlier pop or work after the error.
    locations = set()
    for event in events:
        assert event['kind'] == 'sequence-error' and event['certain']
        occurrence = event['occurrence']
        location = occurrence['location']
        span = location['span']
        selected = path.read_bytes()[span['start']:span['end']].decode()
        locations.add((occurrence['path'], location['range']['start']['line'], selected))
    assert locations == {(relative, 5, expected)}

    client = FrClient(tmp_path, executable=str(ROOT / 'target/debug/fr'), max_output_bytes=1048576)
    cache = FlowCache(MemoryObjectStore())

    def query(selected):
        handle = client.project('find', 'entry').definition_target().handle
        return selected.analyze(client, handle, standard_library=('builtins',),
                                rules=tmp_path / 'rules.json', context='html', steps=4096,
                                depth=8, max_bytes=1048576, summaries=True, imports=True)

    original = query(cache)
    assert original.report.at('/complete') and original.witnesses
    assert query(cache).reused
    path.write_text(path.read_text().replace('delivered.append(item)', 'delivered.append(0)'))
    assert run_pending_workspace(tmp_path, 'Customer B') == [{}, 0]
    changed = query(cache)
    fresh = query(FlowCache(MemoryObjectStore()))
    assert not changed.reused and changed.report.at('/complete') and not changed.witnesses
    assert changed.witnesses == fresh.witnesses
    for pointer in ('/input_digest', '/completion', '/cutoffs', '/events'):
        assert changed.report.at(pointer) == fresh.report.at(pointer)


@pytest.mark.parametrize('arguments', ['send(read())', 'ignored=send(read())'])
def test_popitem_checks_arguments_after_their_side_effects(tmp_path, arguments):
    source = program('values = {"token": read()}\ntry:\n'
                     f'    values.popitem({arguments})\n'
                     'except TypeError:\n    send(values["token"])')
    assert execute(source, 'Customer') == ['Customer', 'Customer']
    report = analyze(tmp_path, source)
    assert report['complete'], report['cutoffs']
    assert len(report['witnesses']) == 2


def test_popitem_refuses_to_guess_an_uncertain_insertion_order(tmp_path):
    source = program('values = {}\nif read():\n'
                     '    values["first"] = 0\n    values["second"] = read()\n'
                     'else:\n    values["second"] = read()\n    values["first"] = 0\n'
                     'key, value = values.popitem()\nsend(value)')
    assert execute(source, 'Customer') == ['Customer']
    assert execute(source, '') == ['0']
    report = analyze(tmp_path, source)
    assert not report['complete']
    assert 'dictionary-shape-unchecked' in report['cutoffs']
