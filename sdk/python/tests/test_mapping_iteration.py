"""Exercise dictionary iteration, tuple keys and indexed updates against CPython."""
import pytest

from test_graph_analysis import analyze, execute
from test_list_sequences import program


def compare(tmp_path, body, expected, prelude='', renamed=False):
    source = program(body, prelude, renamed=renamed)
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
    ('values = {"a": read()}\nsend([*values.values()][0])', ['Customer']),
    ('values = {"a": read()}\nalias = {"b": 0}\nalias.update(values.items())\nsend(alias["a"])', ['Customer']),
    ('values = {"a": read()}\nsend(values.keys())', ["dict_keys(['a'])"]),
    ('values = {"a": read()}\nalias = values.values()\nvalues.clear()\nsend(alias)', ['dict_values([])']),
])
def test_live_views_and_snapshots(tmp_path, body, expected):
    compare(tmp_path, body, expected)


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
    # Replace only the placeholder; braces in literal dictionaries are intentional.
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
    body = 'values = {}\ntry:\n    ' + operation.replace('key', key) + '\n    send(read())\nexcept TypeError:\n    send(0)'
    report = compare(tmp_path, body, ['0'])
    assert not report['completion']['may_raise']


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


@pytest.mark.parametrize('body,cutoff', [
    ('values = {"a": read()}\nfor key in values:\n    del values[key]\n    values["b"] = 0', 'dictionary-iteration-keys-changed'),
    ('values = {"a": read()}\nfor key in values:\n    values.clear()\n    values["a"] = 0', 'dictionary-iteration-keys-changed'),
    ('values = {(read(),): 0}', 'dictionary-key-unchecked'),
    ('for key in arbitrary():\n    send(key)', 'dictionary-iteration-unchecked'),
    ('values = {"a": read()}\nsend(values.keys() | {"b"})', 'list-operator-unchecked'),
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
