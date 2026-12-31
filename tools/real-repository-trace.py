#!/usr/bin/env python3
"""Run a project's own tests and record which of its functions call which."""
import argparse
import json
import os
import runpy
import sys
import threading
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', required=True, help='the project checkout')
    parser.add_argument('--source', required=True, action='append',
                        help='a source directory inside the checkout; repeat for several')
    parser.add_argument('--output', required=True, help='where to write the JSON record')
    parser.add_argument('module', help='the test runner module, such as unittest or pytest')
    parser.add_argument('arguments', nargs=argparse.REMAINDER)
    options = parser.parse_args()

    root = Path(options.root).resolve()
    sources = [str((root / source).resolve()) + os.sep for source in options.source]
    calls, ran = set(), set()

    def place(code):
        file = os.path.realpath(code.co_filename)
        if not any(file.startswith(source) for source in sources):
            return None
        return (os.path.relpath(file, root), code.co_qualname, code.co_firstlineno)

    def watch(frame, event, _argument):
        if event != 'call':
            return
        callee = place(frame.f_code)
        if callee is None:
            return
        ran.add(callee)
        caller = frame.f_back
        origin = place(caller.f_code) if caller is not None else None
        if origin is not None:
            calls.add((origin, caller.f_lineno, callee))

    os.chdir(root)
    sys.path[:0] = [str(root)] + [source.rstrip(os.sep) for source in sources]
    sys.path[:0] = [str(Path(source).parent) for source in sources]
    sys.argv = [options.module] + options.arguments
    threading.setprofile(watch)
    sys.setprofile(watch)
    status = 0
    try:
        runpy.run_module(options.module, run_name='__main__', alter_sys=True)
    except SystemExit as stop:
        status = stop.code if isinstance(stop.code, int) else int(bool(stop.code))
    finally:
        sys.setprofile(None)
        threading.setprofile(None)

    def shown(found):
        return {'file': found[0], 'name': found[1], 'line': found[2]}

    record = {
        'tests_passed': status == 0,
        'ran': [shown(one) for one in sorted(ran)],
        'calls': [{'from': shown(origin), 'at': line, 'to': shown(callee)}
                  for origin, line, callee in sorted(calls)],
    }
    Path(options.output).write_text(json.dumps(record, indent=1) + '\n')
    print(f"{len(record['ran'])} functions ran, {len(record['calls'])} calls between them, "
          f"tests {'passed' if status == 0 else 'failed'}")
    return 0 if status == 0 else 1


if __name__ == '__main__':
    sys.exit(main())
