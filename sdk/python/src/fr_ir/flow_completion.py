"""The bounded exits and error paths understood by the checker."""
from dataclasses import dataclass
from typing import Any

from .runtime import FrReport, FrRuntimeError


_CONTRACT: dict[str, Any] = {
    'schema': 'fr-scalar-completion',
    'finally': 'Capture values before cleanup; nested cleanup may replace exits.',
    'except': 'Ordered builtin handlers; delete local error names on exit.',
    'classes': ['IndexError', 'KeyError', 'LookupError', 'ValueError', 'TypeError', 'RuntimeError', 'Exception', 'BaseException'],
    'reraise': 'Lexically active known error.',
    'handler_nodes': 128,
    'local_call_raises': True,
    'block_limit': 512,
    'implicit_exceptions': False,
    'integer_conversion': 'Known-string base-ten conversion may raise ValueError.',
    'list_errors': 'Known bounds: IndexError; zero step or extended-slice length mismatch: ValueError. Retain earlier mutations.',
}


_ITERATOR_CONTRACT = {
    **_CONTRACT,
    'classes': [
        'IndexError', 'KeyError', 'LookupError', 'ValueError', 'TypeError',
        'RuntimeError', 'StopIteration', 'Exception', 'BaseException',
    ],
}

@dataclass(frozen=True)
class CompletionControl:
    finally_rule: str
    local_call_raises: bool
    block_limit: int
    implicit_exceptions: bool
    except_rule: str
    exception_classes: tuple[str, ...]
    reraise_rule: str
    handler_nodes: int

    @classmethod
    def from_report(cls, report: FrReport) -> 'CompletionControl':
        data = report.to_data()
        try:
            value = data['inputs']['completion_control']
            if ('completion_control' in data or not isinstance(value, dict)
                    or value not in (_CONTRACT, _ITERATOR_CONTRACT)
                    or type(value['block_limit']) is not int
                    or type(value['handler_nodes']) is not int
                    or value['local_call_raises'] is not True
                    or value['implicit_exceptions'] is not False):
                raise FrRuntimeError('unsupported scalar completion contract')
            return cls(_CONTRACT['finally'], True, _CONTRACT['block_limit'], False,
                _CONTRACT['except'], tuple(value['classes']), _CONTRACT['reraise'], 128)
        except (KeyError, TypeError) as error:
            raise FrRuntimeError('missing or malformed scalar completion contract') from error
