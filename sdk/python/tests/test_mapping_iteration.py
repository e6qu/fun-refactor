"""Exercise dictionary iteration, tuple keys and indexed updates against CPython."""
import pytest

from test_graph_analysis import analyze, execute
from test_list_sequences import program


def compare(tmp_path, body, expected, prelude='', renamed=False):
    source = program(body, prelude, renamed=renamed)
    if renamed:
        source = source.replace('.customers()', '.values()')
    assert execute(source, 'Customer') == expected
    report = analyze(tmp_path, source)
    assert report['complete'], report['cutoffs']
    assert bool(report['witnesses']) is ('Customer' in str(expected))
    return report


@pytest.mark.parametrize('renamed', [False, True])
@pytest.mark.parametrize('body,expected', [
    ('values = {"a": read(), "b": 0}\nfor key in values:\n    send(values[key])', ['Customer', '0']),
    ('values = {"a": read(), "b": 0}\nfor key in values.keys():\n    send(key)', ['a', 'b']),
    ('values = {"a": read(), "b": 0}\nfor value in values.values():\n    send(value)', ['Customer', '0']),
    ('values = {"a": read(), "b": 0}\nfor key, value in values.items():\n    send(value)', ['Customer', '0']),
    ('values = {"a": read(), "b": 0}\nfor key, value in values.items():\n    pass\nsend(value)', ['0']),
    ('values = {"a": 0, "b": read()}\nfor value in values.values():\n    values["b"] = 0\nsend(value)', ['0']),
    ('values = {"a": 0, "b": read()}\nfor key, value in values.items():\n    values["b"] = 0\nsend(value)', ['0']),
    ('values = {"a": read()}\nfor key in values:\n    values[key] = 0\nsend(values["a"])', ['0']),
    ('values = {"a": read(), "b": 0}\nfor value in values.values():\n    break\nelse:\n    value = 0\nsend(value)', ['Customer']),
    ('values = {"a": read()}\nfor value in values.values():\n    continue\nelse:\n    value = 0\nsend(value)', ['0']),
    ('values = {}\nvalue = read()\nfor value in values.values():\n    value = 0\nsend(value)', ['Customer']),
    ('values = {}\nfor value in values.values():\n    send(read())\nelse:\n    send(0)', ['0']),
    ('inner = [read()]\nvalues = {"a": inner}\nfor item in values.values():\n    item[0] = 0\nsend(inner[0])', ['0']),
    ('values = {"a": {"x": read()}, "b": {"x": 0}}\nfor inner in values.values():\n    for value in inner.values():\n        pass\nsend(value)', ['0']),
    ('values = {"a": read()}\nalias = values.values()\nvalues = {"a": 0}\nfor value in alias:\n    send(value)', ['Customer']),
    ('values = {"a": read()}\nalias = values.values()\nvalues["b"] = 0\nfor value in alias:\n    pass\nsend(value)', ['0']),
    ('values = {"a": read()}\nfor key in values:\n    values.clear()\n    break\nsend(0)', ['0']),
    ('values = {"a": read()}\nfor key in values:\n    values.clear()\n    return\nsend(read())', []),
    ('values = {"a": read()}\ntry:\n    for key in values:\n        values["b"] = 0\n    else:\n        send(read())\nexcept RuntimeError:\n    send(values["a"])', ['Customer']),
    ('values = {"a": read()}\ntry:\n    for key in values:\n        del values[key]\nexcept Exception:\n    send(0)', ['0']),
    ('values = {"a": read()}\ntry:\n    for value in values.values():\n        try:\n            values.clear()\n            continue\n        finally:\n            value = 0\nexcept RuntimeError:\n    send(value)', ['0']),
    ('values = {"a": read()}\ntry:\n    for key, value, extra in values.items():\n        send(read())\nexcept ValueError:\n    send(0)', ['0']),
    ('values = {("a", 1): read(), ("b", 2): 0}\nfor (key, number), value in values.items():\n    pass\nsend(values[key, number])', ['0']),
    ('values = {"a": read()}\nfor key, *rest in values.items():\n    send(rest[0])', ['Customer']),
])
def test_mapping_loops_match_python(tmp_path, body, expected, renamed):
    compare(tmp_path, body, expected, renamed=renamed)


@pytest.mark.parametrize('body,expected', [
    ('values = {"a": read()}\nalias = values.values()\nvalues["a"] = 0\nsend(list(alias))', ['[0]']),
    ('values = {"a": read()}\nalias = values.items()\nvalues["a"] = 0\nsend(dict(alias)["a"])', ['0']),
    ('values = {"a": read()}\nalias = list(values.values())\nvalues["a"] = 0\nsend(alias[0])', ['Customer']),
    ('values = {"a": read()}\nalias = []\nalias.extend(values.values())\nvalues["a"] = 0\nsend(alias[0])', ['Customer']),
    ('values = {"a": read()}\nalias = []\nalias.extend(values)\nsend(alias[0])', ['a']),
    ('values = {"a": read()}\nsend(tuple(values))', ["('a',)"]),
    ('values = {"a": read()}\n(key, value), = values.items()\nsend(value)', ['Customer']),
    ('values = {"a": read()}\nview = values.values()\nsend([*view][0])', ['Customer']),
    ('values = {"a": read()}\nalias = {"b": 0}\nalias.update(values.items())\nsend(alias["a"])', ['Customer']),
    ('values = {"a": read()}\nsend(values.keys())', ["dict_keys(['a'])"]),
    ('values = {"a": read()}\nalias = values.values()\nvalues.clear()\nsend(alias)', ['dict_values([])']),
])
def test_live_views_and_snapshots(tmp_path, body, expected):
    compare(tmp_path, body, expected)


@pytest.mark.parametrize('renamed', [False, True])
@pytest.mark.parametrize('body,expected', [
    ('values = {"a": read(), "b": 0}\nsend([*values.values()][0])', ['Customer']),
    ('values = {"a": read(), "b": 0}\nsend((*values.values(),)[1])', ['0']),
    ('values = {"a": read(), "b": 0}\nsend([*(values.keys())][0])', ['a']),
    ('values = {"a": read(), "b": 0}\nsend([*values.items()][1][1])', ['0']),
    ('values = {}\nsend([*values.values()])', ['[]']),
    ('values = {"a": read()}\nsend([* # snapshot the view\nvalues.values()][0])', ['Customer']),
    ('values = {"a": [read()]}\nalias = [*values.values()]\nalias[0][0] = 0\nsend(values["a"][0])', ['0']),
])
def test_inline_dictionary_view_expansion(tmp_path, body, expected, renamed):
    compare(tmp_path, body, expected, renamed=renamed)


@pytest.mark.parametrize('position,expected', [(0, ['Customer']), (2, ['0'])])
def test_inline_view_expansion_reads_at_its_position(tmp_path, position, expected):
    prelude = 'def relay(table):\n    table["a"] = 0\n    return 17\n'
    body = ('values = {"a": read()}\nalias = [*values.values(), relay(values), *values.values()]'
            f'\nsend(alias[{position}])')
    compare(tmp_path, body, expected, prelude)


@pytest.mark.parametrize('key', ['()', '(1,)', '(1, True, None, "a")', '(("a", 1), (None, ()))'])
@pytest.mark.parametrize('operation', [
    'values = {key: read()}\nsend(values[key])',
    'values = {{}}\nvalues[key] = read()\nsend(values.get(key))',
    'values = dict([(key, read())])\nsend(values.pop(key))',
    'values = {{}}\nvalues.setdefault(key, read())\nsend(values[key])',
    'values = {{}}\nvalues.update([(key, read())])\nsend(values[key])',
    'values = {{key: read()}}\ndel values[key]\nsend(values.get(key, 0))',
])
def test_tuple_keys_across_mapping_operations(tmp_path, key, operation):
    body = operation.replace('{{', '{').replace('}}', '}').replace('key', key)
    compare(tmp_path, body, ['0'] if 'del values' in body else ['Customer'])


@pytest.mark.parametrize('body,expected', [
    ('key = (1, (True, None))\nvalues = {key: read()}\nvalues[(True, (1, None))] = 0\nsend(values[key])', ['0']),
    ('part = "a"\nkey = (part, 1)\nvalues = {key: read()}\nsend(values["a", True])', ['Customer']),
    ('values = {(1,): read()}\nsend(values[1,])', ['Customer']),
    ('key = ("a", (1,))\nvalues = {key: read()}\nfor alias in values:\n    send(values[alias])', ['Customer']),
    ('values = {(1, 2): read()} | {(True, 2): 0}\nsend(values[1, 2])', ['0']),
])
def test_tuple_key_identity_and_iteration(tmp_path, body, expected):
    compare(tmp_path, body, expected)


@pytest.mark.parametrize('key', ['[]', '{}', '(1, [])', '((), (1, {}))'])
@pytest.mark.parametrize('operation', [
    'values[key] = read()', 'values.get(key)', 'values.pop(key)',
    'values.setdefault(key, read())', 'values.update([(key, read())])',
    'values = {key: read()}', 'del values[key]', 'values[key]',
])
def test_unhashable_keys_follow_handlers(tmp_path, key, operation):
    body = 'values = {"present": 0}\ntry:\n    ' + operation.replace('key', key) + '\n    send(read())\nexcept TypeError:\n    send(0)'
    report = compare(tmp_path, body, ['0'])
    assert not report['completion']['may_raise']


@pytest.mark.parametrize('key', ['[]', '{}', '(1, [])', '((), (1, {}))'])
@pytest.mark.parametrize('default', [False, True])
def test_empty_pop_checks_size_before_hashing(tmp_path, key, default):
    operation = f'send(values.pop({key}, read()))' if default else f'values.pop({key})'
    body = 'values = {}\ntry:\n    ' + operation + '\nexcept KeyError:\n    send(0)'
    compare(tmp_path, body, ['Customer'] if default else ['0'])


@pytest.mark.parametrize('renamed', [False, True])
@pytest.mark.parametrize('body,expected', [
    ('values = {"a": read()}\nouter = [values]\nouter[0] |= {"a": 0}\nsend(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = {("slot", 1): values}\nouter["slot", True] |= [("a", 0)]\nsend(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = [[values]]\nouter[0][-1] |= {"a": 0}\nsend(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = (values,)\ntry:\n    outer[0] |= {"a": 0}\nexcept TypeError:\n    send(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = [values]\ntry:\n    outer[0] |= [("a", 0), ("bad",)]\nexcept ValueError:\n    send(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = [values]\ntry:\n    outer[0] |= [("a", 0), ([], 1)]\nexcept TypeError:\n    send(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = [values]\nindices = [0]\nouter[indices.pop()] |= {"a": 0}\nsend(values["a"])', ['0']),
    ('values = {"a": read()}\nouter = [values]\ntry:\n    outer[1] |= {"b": read()}\nexcept IndexError:\n    send(0)', ['0']),
    ('values = {(1, 2): read()}\nouter = {"a": values}\nfor key in outer:\n    outer[key] |= [((1, 2), 0)]\nsend(values[1, 2])', ['0']),
])
def test_indexed_updates_match_python(tmp_path, body, expected, renamed):
    compare(tmp_path, body, expected, renamed=renamed)


@pytest.mark.parametrize('mutation,index,error', [
    ('outer.clear()', '0', 'IndexError'),
    ('outer.append({})', '-1', None),
    ('outer[0] = {}', '0', None),
])
def test_indexed_update_reuses_receiver_but_resolves_final_position(tmp_path, mutation, index, error):
    prelude = 'def relay(outer):\n    ' + mutation + '\n    return {"a": 0}\n'
    operation = f'outer[{index}] |= relay(outer)'
    body = 'values = {"a": read()}\nouter = [values]\n'
    if error:
        body += f'try:\n    {operation}\nexcept {error}:\n    send(values["a"])'
    else:
        body += operation + f'\nsend(outer[{index}]["a"])\nsend(values["a"])'
    compare(tmp_path, body, ['0'] if error else ['0', '0'], prelude)


def test_helper_views_keys_and_cleanup_preserve_aliases(tmp_path):
    compare(tmp_path, 'values = {("a", 1): [read()]}\nfor key, item in relay(values):\n    item[0] = 0\nsend(values["a", 1][0])',
            ['0'], 'def relay(table):\n    return table.items()\n')
    compare(tmp_path, 'values = {"a": read()}\ntry:\n    relay(values)\nexcept RuntimeError:\n    send(values.get("a", 0))',
            ['0'], 'def relay(table):\n    try:\n        for key in table:\n            table.clear()\n    finally:\n        table["a"] = 0\n')


def test_receiver_and_index_are_each_evaluated_once(tmp_path):
    compare(tmp_path, 'values = {"a": read()}\nouter = [values]\nticks = [0]\nindices = [0]\nrelay(outer, ticks)[indices.pop()] |= {"a": 0}\nsend(values["a"])',
            ['0'], 'def relay(outer, ticks):\n    ticks.pop()\n    return outer\n')


def test_dictionary_writeback_reinserts_a_key_deleted_by_rhs(tmp_path):
    compare(tmp_path, 'values = {"a": read()}\nouter = {"slot": values}\nouter["slot"] |= relay(outer)\nsend(outer["slot"]["a"])',
            ['0'], 'def relay(outer):\n    del outer["slot"]\n    return {"a": 0}\n')


def test_missing_index_does_not_evaluate_rhs(tmp_path):
    compare(tmp_path, 'values = {"a": read()}\nouter = {}\ntry:\n    outer["missing"] |= relay(values)\nexcept KeyError:\n    send(values["a"])',
            ['Customer'], 'def relay(values):\n    values["a"] = 0\n    return values\n')


@pytest.mark.parametrize('consumption', ['loop', 'snapshot', 'iterator'])
def test_imported_dictionary_features_invalidate_cached_answers(tmp_path, consumption):
    from fr_ir.context import MemoryObjectStore
    from fr_ir.flow import FlowCache
    from fr_ir.runtime import FrClient
    from test_graph_analysis import ROOT

    helper = tmp_path / 'helpers.py'
    helper.write_text('def relay(table):\n    for key in table:\n        table[key] |= {}\n    return table.values()\n')
    body = 'values = {("a", 1): {"token": read()}}\n'
    if consumption == 'snapshot':
        body += 'alias = [*relay(values)]\nsend(alias[0]["token"])'
    elif consumption == 'iterator':
        body += 'send(next(iter(relay(values)))["token"])'
    else:
        body += 'for item in relay(values):\n    send(item["token"])'
    source = program(body, 'from helpers import relay\n')
    analyze(tmp_path, source)
    client = FrClient(tmp_path, executable=str(ROOT / 'target/debug/fr'), max_output_bytes=1048576)
    cache = FlowCache(MemoryObjectStore())

    def query(selected):
        handle = client.project('find', 'entry').definition_target().handle
        return selected.analyze(client, handle, standard_library=('builtins',),
            rules=tmp_path / 'rules.json', context='html', steps=4096, depth=8,
            max_bytes=1048576, summaries=True, imports=True)

    cold = query(cache)
    assert cold.report.at('/complete') and cold.witnesses
    assert 'StopIteration' in cold.completion_control.exception_classes
    if consumption == 'loop':
        assert any(node.operation == 'for-next' for graph in cold.graphs for node in graph.nodes)
    assert query(cache).reused
    helper.write_text('def relay(table):\n    for key in table:\n        table[key] |= {"token": 0}\n    return table.values()\n')
    changed = query(cache)
    assert not changed.reused and changed.report.at('/complete') and not changed.witnesses
    fresh = query(FlowCache(MemoryObjectStore()))
    for pointer in ('/input_digest', '/completion', '/cutoffs', '/events'):
        assert changed.report.at(pointer) == fresh.report.at(pointer)


@pytest.mark.parametrize('body,cutoff', [
    ('values = {"a": read()}\nfor key in values:\n    del values[key]\n    values["b"] = 0', 'dictionary-iteration-keys-changed'),
    ('values = {"a": read()}\nfor key in values:\n    values.clear()\n    values["a"] = 0', 'dictionary-iteration-keys-changed'),
    ('values = {(read(),): 0}', 'dictionary-key-unchecked'),
    ('for key in arbitrary():\n    send(key)', 'dictionary-iteration-unchecked'),
    ('values = {"a": read()}\nsend(values.keys() | {"b"})', 'list-operator-unchecked'),
    ('send([*read()][0])', 'list-sequence-target-unchecked'),
])
def test_unmodeled_protocols_and_key_replacement_stay_incomplete(tmp_path, body, cutoff):
    report = analyze(tmp_path, program(body))
    assert not report['complete'] and cutoff in report['cutoffs'], report['cutoffs']


@pytest.mark.parametrize('count,complete', [(64, True), (65, False)])
def test_iteration_keeps_existing_item_limit(tmp_path, count, complete):
    entries = ', '.join(f'{i}: 0' for i in range(count))
    source = program(f'values = {{{entries}}}\nfor key in values:\n    pass\nsend(0)')
    report = analyze(tmp_path, source)
    assert report['complete'] is complete, report['cutoffs']


def test_tuple_key_depth_is_bounded(tmp_path):
    key = '0'
    for _ in range(17):
        key = '(' + key + ',)'
    report = analyze(tmp_path, program(f'values = {{{key}: read()}}'))
    assert not report['complete'] and 'dictionary-key-budget' in report['cutoffs']


@pytest.mark.parametrize('method', ['keys', 'values', 'items'])
@pytest.mark.parametrize('expand', [False, True])
def test_view_arguments_preserve_effects_before_typeerror(tmp_path, method, expand):
    operation = f'values.{method}(values.clear())'
    if expand:
        operation = f'[*{operation}]'
    compare(tmp_path, f'values = {{"a": read()}}\ntry:\n    {operation}\nexcept TypeError:\n    send(values)', ['{}'])


def test_tuple_key_expansion_and_partial_loop_binding(tmp_path):
    compare(tmp_path, 'key = ("a", 1)\nvalues = {key: read()}\nsend(values.get(*[key]))', ['Customer'])
    compare(tmp_path, 'values = {"a": (0,)}\nkey = read()\ntry:\n    for key, (left, right) in values.items():\n        pass\nexcept ValueError:\n    send(key)', ['a'])


@pytest.mark.parametrize('expression', ['values | values.keys()', 'values.keys() | values', 'values | values.items()'])
def test_reflected_view_set_operations_remain_incomplete(tmp_path, expression):
    report = analyze(tmp_path, program(f'values = {{"a": read()}}\nsend({expression})'))
    assert not report['complete'] and 'dictionary-union-view-unchecked' in report['cutoffs']


@pytest.mark.parametrize('expression', ['list(values)', 'tuple(values)', 'list(values.keys())', 'tuple(values.keys())'])
def test_snapshot_iteration_allows_dictionary_deletion(tmp_path, expression):
    compare(tmp_path, f'values = {{"a": read(), "b": 0}}\nfor key in {expression}:\n    del values[key]\nsend(values)', ['{}'])


@pytest.mark.parametrize('expression', ['list(values.items())', 'tuple(values.items())'])
def test_snapshot_pairs_keep_shared_values(tmp_path, expression):
    compare(tmp_path, f'inner = [read()]\nvalues = {{("a", 1): inner}}\nfor key, value in {expression}:\n    values.clear()\n    value[0] = 0\nsend(inner[0])', ['0'])


@pytest.mark.parametrize('body,expected', [
    ('values = [0, read()]\nfor value in values:\n    values[1] = 0\nsend(value)', ['0']),
    ('values = [read()]\nfor value in values:\n    values.clear()\nsend(value)', ['Customer']),
    ('values = [0, read(), 0]\nfor value in values:\n    values.pop(0)\nsend(value)', ['0']),
    ('values = (read(), 0)\nfor value in values:\n    pass\nsend(value)', ['0']),
])
def test_bounded_sequence_iteration_uses_current_positions(tmp_path, body, expected):
    compare(tmp_path, body, expected)


@pytest.mark.parametrize('body,expected', [
    ('table = {"a": read()}\nsend(next(iter(table.values())))', ['Customer']),
    ('table = {"a": read()}\nsend(next(iter(table)))', ['a']),
    ('table = {"a": read()}\nsend(next(iter(table.keys())))', ['a']),
    ('table = {("a", 1): read()}\nkey, value = next(iter(table.items()))\nsend(table[key])',
     ['Customer']),
    ('table = {"a": [read()]}\nalias = next(iter(table.values()))\nalias[0] = 0\nsend(table["a"][0])',
     ['0']),
    ('table = {"a": 0, "b": read()}\ncursor = iter(table.values())\nalias = iter(cursor)\n'
     'next(alias)\nsend(next(cursor))\nsend(next(alias, "end"))', ['Customer', 'end']),
    ('table = {"a": read()}\ncursor = iter(table.values())\n'
     'table["a"] = 0\nsend(next(cursor, read()))', ['0']),
    ('cursor = iter({})\nsend(next(cursor, read()))', ['Customer']),
    ('cursor = iter({})\ntry:\n    next(cursor)\n    send(0)\n'
     'except StopIteration:\n    send(read())', ['Customer']),
    ('table = {}\ncursor = iter(table)\nnext(cursor, 0)\n'
     'table["a"] = 0\nsend(next(cursor, read()))', ['Customer']),
    ('table = {"a": 0}\ncursor = iter(table)\nnext(cursor)\n'
     'table["b"] = 0\ntry:\n    send(next(cursor, "end"))\n'
     'except RuntimeError:\n    send(read())', ['Customer']),
    ('table = {"a": 0}\ncursor = iter(table)\ntable.clear()\n'
     'try:\n    next(cursor)\nexcept RuntimeError:\n    table["a"] = 0\n'
     'try:\n    send(next(cursor, "end"))\nexcept RuntimeError:\n    send(read())', ['Customer']),
])
def test_explicit_dictionary_iterator_steps_match_cpython(tmp_path, body, expected):
    compare(tmp_path, body, expected)


def test_dictionary_iterator_alias_survives_helper(tmp_path):
    compare(
        tmp_path,
        'table = {"a": 0, "b": read()}\ncursor = iter(table.values())\nstep(cursor)\nsend(next(cursor))',
        ['Customer'],
        'def step(iterator):\n    return next(iterator)\n',
    )


def test_dictionary_iterator_default_is_evaluated_before_the_cursor_moves(tmp_path):
    compare(
        tmp_path,
        'table = {"a": read()}\ncursor = iter(table.values())\nsend(next(cursor, replace(table)))',
        ['0'],
        'def replace(table):\n    table["a"] = 0\n    return read()\n',
    )


def test_dictionary_iterator_uses_actual_builtin_binding(tmp_path):
    compare(tmp_path, 'table = {"a": read()}\nsend(next(table))', ['Customer'],
            'def next(table):\n    return table["a"]\n')


@pytest.mark.parametrize('body,cutoff', [
    ('send(next(iter([read()])))', 'dictionary-iterator-unchecked'),
    ('send(next(iter(read, 0)))', 'dictionary-iterator-unchecked'),
    ('table = {"a": read()}\ncursor = iter(table)\ndel table["a"]\ntable["b"] = 0\nnext(cursor)',
     'dictionary-iteration-keys-changed'),
])
def test_explicit_iterator_unsupported_protocols_stay_incomplete(tmp_path, body, cutoff):
    report = analyze(tmp_path, program(body))
    assert not report['complete']
    assert cutoff in report['cutoffs']
