"""Explicit trusted standard-library interfaces, with competing imports retained."""
from __future__ import annotations

from typing import Any

from .runtime import FrRuntimeError


NAMESPACE_DIGEST = 'd566d3f7ccca2afddbade52d5b5afb71254a383076b78a995dcbc9430b422eb7'

MEMBERS = {
    'builtins': ['abs', 'int', 'float', 'str', 'bool', 'round', 'min', 'max', 'ValueError', 'IndexError', 'KeyError', 'dict', 'list', 'tuple', 'LookupError', 'TypeError', 'RuntimeError', 'Exception', 'BaseException'],
    're': ['compile', 'escape', 'sub', 'subn', 'split', 'findall', 'finditer', 'match', 'fullmatch', 'search',
           'Pattern', 'Match', 'RegexFlag', 'PatternError', 'error', 'purge',
           'ASCII', 'IGNORECASE', 'MULTILINE', 'DOTALL', 'VERBOSE', 'NOFLAG', 'UNICODE', 'LOCALE'],
    'math': ['ceil', 'floor', 'trunc', 'sqrt', 'fabs', 'isfinite', 'isinf', 'isnan', 'inf', 'nan', 'pi', 'e', 'tau', 'modf'],
    'bisect': ['bisect', 'bisect_left', 'bisect_right', 'insort', 'insort_left', 'insort_right'],
    'binascii': ['Error', 'Incomplete', 'hexlify', 'unhexlify', 'b2a_hex', 'a2b_hex', 'b2a_base64', 'a2b_base64', 'crc32', 'crc_hqx'],
    'datetime': ['date', 'datetime', 'time', 'timedelta', 'timezone', 'tzinfo', 'MINYEAR', 'MAXYEAR', 'UTC'],
    'sys': ['version_info', 'version', 'platform', 'maxsize', 'implementation', 'modules'],
}


_LEGACY_CALLS = 'Scalar abs/int/float/str/bool/round and multi-argument min/max; bounded dict/list/tuple construction; KeyError/IndexError/LookupError/ValueError/TypeError/RuntimeError/Exception/BaseException construction in raise; math scalar functions and datetime.date. The re namespace supplies references; its calls remain unchecked.'
_CURRENT_CALLS = 'Scalar abs/int/float/str/bool/round and multi-argument min/max; bounded dict/list/tuple construction and dictionary iter/next; KeyError/IndexError/LookupError/ValueError/TypeError/RuntimeError/StopIteration/Exception/BaseException construction in raise; math scalar functions and datetime.date. The re namespace supplies references; its calls remain unchecked.'

def contract(selection: tuple[str, ...], *, legacy: bool = False) -> dict[str, Any] | None:
    if (not isinstance(selection, tuple) or any(not isinstance(name, str) or name not in MEMBERS for name in selection)
            or len(set(selection)) != len(selection)):
        raise FrRuntimeError('standard-library models must be an explicit tuple of unique supported module names')
    if not selection:
        return None
    modules = {name: MEMBERS[name][:] for name in selection}
    if not legacy and 'builtins' in modules:
        builtins = modules['builtins']
        after_runtime_error = builtins.index('RuntimeError') + 1
        builtins[after_runtime_error:after_runtime_error] = ['StopIteration', 'iter', 'next']
    calls = _LEGACY_CALLS if legacy else _CURRENT_CALLS
    return {
        'schema': 'fr-python-standard-library', 'modules': modules,
        'runtime': 'CPython 3.14.8',
        'namespace_digest': NAMESPACE_DIGEST,
        'imports': 'Explicit selected standard modules; competing local source, package, stub, directory, bytecode and extension candidates must be absent, including transitive standard-library names.',
        'calls': calls,
        'string_methods': {
            'methods': [[name, minimum, maximum] for name, minimum, maximum in (
                ('lower', 0, 0), ('upper', 0, 0), ('casefold', 0, 0), ('capitalize', 0, 0),
                ('swapcase', 0, 0), ('title', 0, 0), ('strip', 0, 1), ('lstrip', 0, 1),
                ('rstrip', 0, 1), ('removeprefix', 1, 1), ('removesuffix', 1, 1), ('replace', 2, 3))],
            'receiver_nodes': 128,
            'receiver': 'Plain str from literals, checked str conversions, local bindings and normal helper summaries; annotations do not establish runtime types.',
            'arguments': 'Positional text arguments only; stripping also accepts None, and replacement counts require literal integers.',
            'evaluation': 'Receiver once, then arguments left-to-right; preserve all possible origins without mutating the receiver.',
            'boundary': 'Unknown receivers, expanded arguments and unsupported signatures remain incomplete. These calls do not establish runtime exception safety.',
        } if 'builtins' in selection else None,
        'boundary': 'Standard CPython library and builtins, scalars, bounded dictionaries and immutable dates; no replacement import hooks, monkey patching or overloaded protocols. Known-string base-ten integer conversion has a possible ValueError path; other implicit exceptions remain unchecked.',
    }


def selected_contract(value: Any) -> tuple[str, ...]:
    if value is None:
        return ()
    if not isinstance(value, dict) or not isinstance(value.get('modules'), dict):
        raise FrRuntimeError('missing explicit standard-library contract')
    names = tuple(value['modules'])
    if value != contract(names) and value != contract(names, legacy=True):
        raise FrRuntimeError('unsupported standard-library contract')
    return names
