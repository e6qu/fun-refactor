# Can this Python input reach that output?

Suppose your application reads a user value and passes it to a helper. You want to know whether
that value can reach an output, or whether the code replaces it first.

This guide models a limited part of Python rather than executing your application.
A parameter is a named function slot; an argument is the value a call supplies to it.
In `choose(left, right)`, returning `left` selects the first slot, even if the caller writes named arguments in another order.
`read_input()` and `send()` below stand for external functions your project supplies.
You must configure their roles as input and output; they are not built-ins or calls this guide asks you to execute.

```python
def choose(left, right):
    return left

def selected():
    return send(choose(read_input(), 0))

def blocked():
    return send(choose(0, read_input()))
```

To try this analysis example, save the Python definitions above as `app.py` in a new folder.
They describe calls to your external functions; this example asks `fr` to inspect them without invoking those functions.
Save this JSON as `rules.json` beside it:

```json
{
  "version": "tutorial",
  "sources": ["read_input"],
  "sinks": ["send"],
  "sanitizers": {},
  "propagators": []
}
```

The source list names calls supplying the tracked input; the sink list names calls receiving it.
Empty sanitizer and propagator settings add no external cleaning or forwarding rules.
`version` identifies this rule set so changed rules can invalidate saved results.
From that folder, find the selected function and ask for a trace:

```sh
fr -C . --json project find selected
fr -C . --json project dataflow '<HANDLE>' --summaries --rules rules.json
```

Replace `<HANDLE>`, including the brackets, with the full reference returned by `find`.
For `selected`, the model can follow input through the first argument and report a possible connection.
Repeat `find` for `blocked` and use its new handle: returning the first argument then discards the tracked second argument.
Read completion and cutoffs before accepting either answer.
The rules are your assumptions about external calls, not a discovery of their complete implementation.

## Read the answer before relying on it

For several questions, [share preparation within one request](check-python-together.md)
or [save checked preparation for a later request](save-python-startup.md).
The later request still verifies files and resolves imports.

A trace, called a witness in the report, records a possible connection in the supported model.
An empty trace list answers the question only when the model completes, with its assumptions and
limits still in view. If `complete` is false, read `cutoffs`: the tool could not finish answering.
[Result meanings](understanding-results.md) explains these cases with concrete examples.

Even `complete: true` does not establish every Python runtime behavior. For example, the model
can follow `value - value` back to the input although ordinary numeric execution produces zero.
It also does not account for every exception Python may raise. Use runtime checks for the actual
behavior and keep a model result separate from a safety claim.

## Common questions and limits

| Your question | A supported example | Where the answer remains limited |
| --- | --- | --- |
| “Does overwriting remove the original input?” | `value = read_input(); value = 0; send(value)` | Local list aliases have a separate bounded model. General object and attribute writes remain unchecked. |
| “Which argument does this helper return?” | `choose(right=read_input(), left=0)` | Bounded list/tuple and dictionary expansions bind fixed and variadic slots. Custom iterators and mappings remain incomplete. |
| “What if the caller omits an argument?” | `def relay(value=0): ...` called as `relay()` uses the literal default. | A default such as `value=read_input()` executes when Python defines the function and remains unchecked. |
| “Does this expression skip a call?” | `False and send(read_input())` skips both calls. | The model does not decide the truth of arbitrary variables, comparisons or returned values. |
| “Does an unused function run its body?” | An uncalled plain function can contain unsupported body code without executing it during import. | Decorators and defaults execute during definition. Explicit built-in models check the documented numeric defaults. Use the supported future directive for annotations. |
| “Can a plain module constant block the trace?” | Distinct `metadata = 0` and literal package metadata bindings are inert during initialization. | Global reads, rebinding, import controls and evaluated initialization remain unsupported. |
| “Can I follow a helper in another file?” | A supported static local import can retain the helper’s defining file and argument trace. | Missing or ambiguous imports, names read too early in a cycle and unsupported startup code keep the answer incomplete. |
| “What if the helper raises?” | Supported builtin errors follow matching `except` clauses and run `finally` cleanup. Mutations before a list failure remain visible through aliases. | Known list bounds and slice failures and base-ten conversion of known strings have modeled error paths. Other implicit errors and custom classes remain unchecked. |

The [cleanup repair lesson](check-python-cleanup.md) follows customer text through an imported helper.
It explains why returning a cleanup status hides the customer's message and checks a one-function repair.
The [error-handler repair](catch-python-errors.md) uses an original Boltons import and catches the class that the library actually raises.

## Import an unused value beside a helper

The following snippets illustrate separate files, identified by their comments.
Importing makes a name from one module available in another. An alias gives it another local name; a re-export exposes an imported name again.
These examples extend the configured input/output question above. They do not ask you to run undefined external calls.

```python
# helpers.py
LIMIT = 10

def relay(value):
    return value

# app.py
from helpers import LIMIT, relay

def entry():
    return send(relay(read_input()))
```

The unused `LIMIT` import no longer blocks this trace. The report identifies it as a value
and retains its defining file and declaration position. This covers previously supported
scalar and bounded collection literals, plain classes, and instances created by a plain
class without a custom constructor. Aliased imports, static re-exports (making an imported name available from another module) and literal export
lists can carry these values too. Names must be ASCII; special metadata imports remain unchecked.

Importing a value does not add a model for reading or calling it. For example,
`send(LIMIT)` and `LIMIT(read_input())` still leave the answer incomplete.
An unused module function such as `def unused(key=LIMIT): ...` can read a previously available value
without running its body. The [default-name example](#read-a-known-name-in-an-unused-functions-default)
explains this declaration rule. Calls can use the supported earlier local or imported scalar defaults described below.
Computed setup, missing imports, conflicting bindings
and cycle reads of unavailable names remain unfinished. A declared package value takes precedence over
a same-named child file; it cannot be treated as that child to obtain a callable helper.

## Follow imports that return to a file already loading

An import cycle happens when files import each other, directly or through other files.
Python pauses the first file while it loads the next one. A return import can use names the first file has already created.
It cannot read a function that Python has not yet defined.

This illustration extends the configured input/output question above. The comments identify three files to create:

```python
# helpers.py
def relay(value):
    return value

from neighbor import ready

# neighbor.py
from helpers import relay
ready = 0

# app.py
from helpers import relay

def entry():
    return send(relay(read_input()))
```

Find `entry` and request its trace with `--summaries --imports`, using the input/output rules above.
Python defines `relay` before loading `neighbor`. The return import therefore finds an available function, and the analyzer can finish this trace.
Changing `relay` to return `0` removes the modeled input connection while keeping the same imports.

Move `from neighbor import ready` above the definition of `relay` to create a failing import.
Python then raises `ImportError`; the analysis keeps `cyclic-module-initialization` and an incomplete answer.
An empty trace in that result cannot establish that input never reaches the output.

The check follows imports in statement order, including aliases, re-exports and the supported literal export lists.
A package is a folder of modules; its `__init__.py` supplies startup code. A child module is a file inside that folder.
The startup file runs before a child module. Importing a module without reading a member can return its partly loaded module object.
Reading a member still requires that name to exist at that point.

For `from pkg import marker, child`, Python loads the requested child module before binding either name in the caller.
The child cannot read `marker` back from that caller yet, even though `marker` appears first.
An ordinary statement such as `import first, second` binds `first` before loading `second`.
An export list, written as `__all__`, names values for `from pkg import *`.
Requested child modules load in the list's written order; sorting that list can change whether an import succeeds.

All existing file, source-size and import-search limits apply. Unknown startup operations remain unchecked even when the import order works.
If a dependency prevents this order check, `import-initialization-order-unchecked` keeps the answer incomplete without claiming a known cycle failure.
This supports some cycles; it does not establish complete behavior for a package or for arbitrary import hooks.

## Read a known name in an unused function's default

Python reads a default when it defines the function. Reading an already-created object does not
construct it again or run the function body:

```python
class EmptyType:
    pass

EMPTY = EmptyType()

def unused(key=EMPTY):
    return unknown_operation(key)

def relay(value):
    return value

def entry():
    return send(relay(read_input()))
```

The unused function no longer blocks the supported entry trace. Its default reads the earlier `EMPTY`
binding. This covers earlier checked literals, collections, plain classes and supported instances,
including static value imports before the definition. Names must be ASCII and exclude special metadata.
Parentheses and fixed or variadic parameter kinds follow the call-binding rules below.

Moving `EMPTY = EmptyType()` below the definition is different: Python raises `NameError` while defining
the function. Deleted, conflicting and unknown bindings remain unchecked. Unsupported setup clears
the known bindings available to later defaults. A later declaration cannot repair an earlier read.

Calling `unused()` consumes an object default and remains unfinished.
An explicit replacement such as `unused(17)` can bind the parameter; its body still needs supported behavior.
The [complete replacement lesson](replace-python-defaults.md) supplies files, commands and a comparison with Python execution.
Shared object defaults and global reads inside analyzed bodies remain unchecked.
`key=EmptyType()`, attributes, subscripts and other computed defaults remain unchecked.
Decorators, class-method defaults and unsupported annotation evaluation keep their separate boundaries.

## Store a function as a default without calling it

Suppose a module offers an optional callback: a function to use later when its caller asks.
A default argument stores the chosen object when Python defines the function.
Looking up `selected` stores that function; `selected(0)` calls it immediately.

```python
# helpers.py
def selected(value):
    return unknown_operation(value)

def unused(value, follow=selected, factory=dict):
    return follow(factory(value))

def relay(value):
    return value

# app.py
from helpers import relay

def entry():
    return send(relay(read_input()))
```

Save these as `helpers.py` and `app.py`. Use the `rules.json` from the first lesson,
which names `read_input` as the input and `send` as the output. Then find the entry function:

```sh
fr --json -C . project find entry
fr --json -C . project dataflow <HANDLE> --summaries --imports --rules rules.json
```

Replace `<HANDLE>` with the handle returned by `find`. This trace can finish and show the
input reaching `send`: neither `selected` nor `unused` is called during import.
The built-in name `dict` refers to Python's dictionary constructor; storing it does not create a dictionary.
Earlier plain function definitions, their checked aliases and static imports can supply a default.
Built-in names must be unshadowed: an earlier assignment can replace what a name such as `dict` means.

Change `follow=selected` to `follow=selected(0)` and the definition now calls unsupported code.
The answer stays incomplete and reports `definition-time-code` at `unused`.
Moving `selected` below `unused` makes Python raise `NameError` before the entry can run.
Explicit replacements can bind these parameters. This example's calls through `follow` and `factory` still remain unchecked.
The [replacement lesson](replace-python-defaults.md) contrasts a supported scalar replacement with consuming the stored object.

## Save several helper names in one assignment

Suppose a module offers two helpers: one returns its input and the other replaces it with zero.
An alias is another name for an existing object, such as one of these functions.
Python can assign several aliases at once. Unpacking matches each value on the right with a name on the left.
It reads all the values before writing any of those names.

Create a new folder and save these two files:

```python
# helpers.py
def relay(value):
    return value

def discard(value):
    return 0

forwarded, stopped = relay, discard
_map, _filter = map, filter

# app.py
from helpers import forwarded

def entry():
    return send(forwarded(read_input()))
```

The assignment stores the functions without calling them.
Likewise, `_map` and `_filter` store Python's existing built-in functions; the underscore is part of each new name.
`read_input` supplies the tracked input and `send` receives the output.
Save their roles as `rules.json` beside the Python files:

```json
{
  "version": "tutorial",
  "sources": ["read_input"],
  "sinks": ["send"],
  "sanitizers": {},
  "propagators": []
}
```

This rule set adds no external cleaning or forwarding assumptions.
With `fr` installed, run these commands from that folder:

```sh
fr --json -C . project find entry
fr --json -C . project dataflow '<HANDLE>' --summaries --imports --rules rules.json
```

Replace `<HANDLE>`, including its brackets, with the full reference returned by `find`.
The trace can finish and show the input reaching `send` through `relay`.
Swap `relay, discard` to `discard, relay`: the new `forwarded` returns zero, so the complete trace has no input connection.

Tuple and list patterns, including nested patterns, can hold literal values, earlier checked functions and unshadowed built-in references. Literal sequence expansion is also accepted.
Each destination must be a new ASCII name, such as `forwarded`; accented names such as `données` remain unchecked here.
The whole assignment must fit the existing 128-node syntax limit.
A syntax node is one parsed element, such as a name or literal; surrounding structure and comments count too.
This limit counts syntax elements rather than lines.
Function aliases can be imported or reexported. Literal bindings retain their distinct source positions.
Function and checked value aliases share the existing 128 alias slots per analysis, even when several are assigned together.
Stored built-in references remain limited to unused setup and defaults; importing or calling those aliases is not added here.
Starred module targets, repeated destinations, rebinding, evaluated calls and arbitrary iterables remain unchecked.
For example, `forwarded, stopped = (relay,)` has too few values: Python raises `ValueError` and the analysis stays incomplete.
With no earlier `first`, `first, second = relay, first` raises `NameError` before writing either name.
Reading ordinary global values inside a function still needs more support.

## Call a helper with an earlier scalar default

You can ask whether supplied input reaches `send` through this helper:

```python
LIMIT = 10

def choose(value=LIMIT):
    return value

def entry():
    send(choose())              # the captured default has no input origin
    return send(choose(read_input()))  # the supplied input reaches send
```

The analyzer accepts an earlier immutable scalar literal assigned in the function's own module or imported from a checked local file.
This includes `None`, Booleans, numbers, ordinary strings and bytes. Parentheses around the name are allowed.
The function may itself be imported or reexported. Its default still belongs to the defining file.
Omitted arguments have no source origins; explicit arguments keep their own origins and effects.

Python captures `LIMIT` when it defines `choose`. Changing or deleting `LIMIT` afterward does not
replace the captured default. Such module changes remain unchecked, so the overall answer stays incomplete.
A forward reference, an earlier rebinding or unknown setup cannot establish a supported scalar capture.
[Checked scalar aliases](#give-a-shared-setting-another-name) can supply defaults too.
Collections and object markers remain unsupported for calls, even when an explicit argument replaces the default.
Ordinary global reads in the body also stay unchecked.
The analysis does not specialize branches using the default's concrete value.

## Share a default value between files

Suppose several parts of your application use the same initial limit.
A default is the value a function uses when its caller leaves an argument out.
A scalar is one simple value, such as `0`, `None` or an ordinary string; a list is not a scalar.
In `LIMIT = 0`, the `0` is a literal: a value written directly in the code.
Python captures the default while defining the function, before a later call supplies any arguments.

Create a new folder and save these three files:

```python
# settings.py
LIMIT = 0

# helpers.py
from settings import LIMIT

def choose(value=LIMIT):
    return value

# app.py
from helpers import choose

def entry():
    return send(choose())
```

The import makes the earlier value available before Python defines `choose`.
`send` receives the output. `read_input` will supply the tracked input in the second variant below.
Save their roles as `rules.json` beside the Python files:

```json
{
  "version": "tutorial",
  "sources": ["read_input"],
  "sinks": ["send"],
  "sanitizers": {},
  "propagators": []
}
```

This rule set adds no external cleaning or forwarding assumptions.
`find` returns a reference to `entry`; `dataflow` asks for its input-to-output trace.
`--summaries` follows the supported helper calls, and `--imports` follows the checked local files.
With `fr` installed, run these commands from that folder:

```sh
fr --json -C . project find entry
fr --json -C . project dataflow '<HANDLE>' --summaries --imports --rules rules.json
```

Replace `<HANDLE>`, including its brackets, with the full reference returned by `find`.
The trace can finish with no input connection: `choose()` returns its stored default.
Now change `choose()` in `app.py` to `choose(read_input())`.
That explicit argument replaces the default, so the complete trace shows the input reaching `send`.

Changing `LIMIT = 0` to `LIMIT = []` stores a list instead.
Python accepts an explicit argument, and the analysis can follow that replacement.
Calls that consume the stored collection remain unfinished; see the [replacement lesson](replace-python-defaults.md).
Moving the import below the definition raises `NameError` in Python and leaves the analysis incomplete.
Import cycles also require the value to exist before another file requests it.

An import can give the value another name, as in `from settings import LIMIT as saved`.
Renamed imports, reexports and supported wildcard imports can retain the original literal declaration.
A reexport is a file making an imported name available to another file.
In a wildcard import, `from settings import *` requests the names selected by that module's supported `__all__` list.
Saved answers depend on that declaring file; changing the scalar into a list invalidates reuse.
The analysis can load at most sixteen files and follow at most sixteen links through imports or aliases for one name.
The existing import-search limits still apply.
Use plain letters, digits and underscores for imported names and parameters, as in the example.
Names with accented letters remain unchecked here.
Only checked scalar declarations supply omitted defaults.
Stored objects require [explicit replacements](replace-python-defaults.md).
Calls, overwritten names and attribute expressions such as `settings.LIMIT` remain unchecked during definition.
Returning `LIMIT` inside the function would read a global value each time; that remains unchecked too.
This analysis tracks whether input can reach output. It does not use the default's concrete value to choose branches.

## Give a shared setting another name

Suppose a settings file defines an initial limit, and a helper uses a more specific name for it.
An alias is another name for an existing value. Assigning `LIMIT = BASE` reads `BASE` before creating `LIMIT`.
It does not call the value or create a copy of a shared object.
A default supplies a function argument when its caller leaves that argument out.
A scalar is one simple value, such as a number, `None` or an ordinary string.

Create an empty folder and save these three files:

```python
# settings.py
BASE = 0
LIMIT = BASE

# helpers.py
from settings import LIMIT
FALLBACK = LIMIT

def choose(value=FALLBACK):
    return value

# app.py
from helpers import choose

def entry():
    return send(choose())
```

`choose()` uses the value captured while Python defines the function.
The alias does not introduce external input. `send` is the output call we want to check.
Save `rules.json` beside the Python files; it also identifies `read_input` for the next variant:

```json
{
  "version": "tutorial",
  "sources": ["read_input"],
  "sinks": ["send"],
  "sanitizers": {},
  "propagators": []
}
```

With `fr` installed, run these commands from that folder:

```sh
fr --json -C . project find entry
fr --json -C . project dataflow '<HANDLE>' --summaries --imports --rules rules.json
```

`find` returns a reference to `entry`. Replace `<HANDLE>`, including the brackets, with that full reference.
`--summaries` follows supported helper calls; `--imports` follows checked local files.
The trace can finish without an input connection because the omitted argument uses the stored scalar.
Change `choose()` to `choose(read_input())` in `app.py` to see supplied input reach `send` instead.

Now change `BASE = 0` to `BASE = []`.
Both `BASE` and `LIMIT` refer to the same list. The alias keeps its original kind; it does not turn the list into a scalar.
Calls that consume that list remain unfinished. Supplying an explicit replacement can finish under the stated rules.
The [replacement lesson](replace-python-defaults.md) supplies both forms and their Python outcomes.
Global reads and operations on shared objects remain unchecked.

Use earlier checked names and fresh destinations. `LIMIT = BASE` before `BASE` exists raises `NameError` in Python.
Overwriting or deleting either name leaves the analysis incomplete, even when Python could still use a previously captured value.
Flat pairs such as `LIMIT, OTHER = BASE, None` read all values before creating any destination.
A new destination cannot supply another value in that same assignment.
Plain name assignments are supported; attribute expressions, nested patterns and computed values remain unchecked.

Aliases preserve the original declaration in import records and depend on the files they pass through.
Changing the original scalar into a list invalidates a saved answer.
Value and function aliases share the existing 128 slots, and a binding chain has at most sixteen links.
The sixteen-file and import-search limits also remain unchanged.
Imported names must resolve to checked declarations in loaded local files.
Unknown native imports remain unknown; giving such an object another name does not add support for its behavior.

## Keep declarations separate from reads

For example, an inert declaration does not mean the model can read its global value:

```python
metadata = 0

def entry():
    return send(metadata)
```

Python can read this value. The current analyzer still reports an unknown binding in the function,
so the trace answer remains incomplete. Supporting initialization and supporting global reads are
separate pieces of work.

A library may update a function's help text after defining it:

```python
# helpers.py
def relay(value):
    return value

relay.__doc__ = "Return the supplied value."
```

Your `send(relay(read_input()))` trace can still follow the original helper.
Python changes the help text; this write does not change the supported scalar call.
The allowance covers a literal text string or `None` assigned to `__doc__` on a plain,
undecorated function already defined in that file, with a supported signature.
Repeated documentation writes are allowed. Replacing the function, importing after its
definition, or executing unchecked code removes this allowance for that function.

Writing through an alias or to an imported function stays unchecked.
So do computed values, formatted strings, byte strings, template strings, annotated or
chained assignments, and other attributes. For example, `relay.__doc__ = read_input()`
executes a call, while `relay.__defaults__ = (0,)` changes omitted arguments.
Both keep the answer incomplete. Reading `relay.__doc__` inside the selected function
also remains unsupported; admitting a write does not add a model of metadata reads.

An unused module can also prepare a literal collection while defining a helper:

```python
# helpers.py
registry = {}
modules = ("calc", "colls", "tree")

def relay(value):
    return value
```

These declarations no longer block an otherwise supported `send(relay(read_input()))` trace.
Module lists, tuples, dictionaries and sets can contain scalar literals and nested literal collections.
Each initializer must fit within 128 named syntax nodes, including wrappers, strings and comments.
Dictionary keys and set members must contain only hashable scalar literals or tuples of those values.
Python's [collection display rules](https://docs.python.org/3.14/reference/expressions.html#displays-for-lists-sets-and-dictionaries)
explain which expressions run while creating a collection.

For example, `registry = {"input": read_input()}` executes a call during import and remains unchecked.
Unpacking, comprehensions, names, formatted or template strings and computed values remain unsupported.
Reading `registry` also leaves the answer incomplete. The allowance applies to distinct
ASCII module names; class attributes, function defaults and special metadata keep their existing rules.

## Prepare a callback table without calling its entries

The [startup-call lesson](check-python-startup.md) also fills such a table through a small function called during import.
It receives dictionaries created in the same file, either as explicit arguments or stored dictionary defaults.
For example, `def register(output=table): ...` stores the current dictionary, and `register(other_table)` replaces that argument for one call.
The check follows the underlying object when two parameters receive the same dictionary; rebinding a stored default's name stays unfinished.
It supplies all files, compares the result with Python, and changes startup to replace the helper as an unfinished control.
The whole registration function and its repeated loop work must each fit the existing 128-node bound.
The lesson explains copying known literal entries into a different dictionary; unknown calls, shared writes and other control flow remain unchecked.

A dictionary stores values under keys. A callback is a function stored for a later call;
`lambda value: value` creates a function that returns its argument when called.
Creating that function does not execute its body. Its defaults, however, are evaluated immediately.

Suppose `helpers.py` prepares a table while your application imports an unrelated scalar helper:

```python
# helpers.py
handlers = dict(send=lambda value: unknown_operation(value))
handlers['label'] = 'example'
handlers.update(blocked=lambda: 0)

def relay(value):
    return value

# app.py
from helpers import handlers, relay

def entry():
    return send(relay(read_input()))
```

Use the input/output rules at the start of this guide, find `entry`, and include `--imports`
when asking for its trace. The example describes source files to analyze, not a script with
implementations of `read_input()`, `send()` or `unknown_operation()`.
The analyzer can finish this trace because preparing the table does not call its entries.
Changing `relay` to return `0` removes the modeled connection even though the table stays the same.

The checked construction forms are literal lists, tuples and dictionaries containing literals
or deferred callbacks, plus unshadowed built-in `dict` calls.
For example, `dict({'send': lambda value: value}, label='example')` combines a literal dictionary
with named entries. Dictionaries can nest, and callbacks may have immutable scalar defaults.
For an imported value created this way, the report uses the `allocation` kind and retains
its defining file and declaration position.
Importing that value still does not permit reading its contents or calling it in a scalar trace.

Item assignment and `update` are checked only for a dictionary created earlier in the same module.
Keys must be hashable literals: ordinary strings, numbers, booleans, `None` or tuples of those values.
Values must use the checked allocation forms. Replacing one such value cannot run a user finalizer.
A syntax node is one part of the parsed expression, such as a call or string.
Each initializer has the existing 128-node syntax allowance; a write counts its whole statement.
Comments and wrappers count. The callback's body also counts toward the syntax limit even though it is deferred.

These similar-looking changes leave the answer incomplete:

| Change to the example | Why more checking is needed |
| --- | --- |
| `handlers = dict(send=read_input())` | Construction calls `read_input()` immediately. |
| `handlers = dict(send=lambda value=read_input(): value)` | The callback default calls `read_input()` immediately. |
| `handlers.update(send=read_input())` | Populating the table executes a call. |
| `from other import handlers; handlers['label'] = 'example'` | The dictionary belongs to another module and may be shared. |
| `configure(handlers); handlers['label'] = 'example'` | An unknown call may change the dictionary or expose it elsewhere. |
| `handlers['send'](read_input())` inside `entry` | Calling stored callbacks and tracing shared objects need a different model. |

Imports and unrecognized startup operations end the local ownership allowance.
Aliases, nested item writes, unpacking, computed keys, custom objects and other dictionary methods remain unchecked.
If the name `dict` was replaced by a local function or import, its spelling does not make it a built-in constructor.
Package import limits, response limits and deadlines remain unchanged.
This checks more startup syntax; it does not establish complete support for a utility package or reduced agent cost.

## Declare package metadata

A helper package can also declare ordinary release and author information:

```python
# helpers.py
__version__ = "8.1.0"
__author__ = "Example contributors"

def relay(value):
    return value
```

When your application calls `send(relay(read_input()))`, these unused literal declarations
no longer prevent an otherwise supported trace. The exception covers `__version__`, `__author__`,
`__license__` and `__copyright__` at module scope, using the same immutable scalar literals as
ordinary module constants. It does not admit evaluated expressions, mutable values, annotated
assignments, repeated bindings or class metadata. Reading `__version__` inside a function still
leaves the answer incomplete.

Assignments to import controls such as `__path__`, `__package__` and `__spec__` remain unchecked.
Python uses these attributes when loading modules; see its
[import rules](https://docs.python.org/3.14/reference/import.html#module-spec).
Other special names remain outside this metadata exception.

A package may already contain this version lookup:

```python
try:
    from ._version import version as __version__
except ImportError:
    __version__ = 'unknown'
```

Python runs the `except` block if the import raises `ImportError`.

The analyzer can select the literal handler only after checking that the sibling
module is absent. The record retains the original statement locations and every
competing import path. Source, stubs, bytecode, native extensions or a namespace
directory prevent that selection. Changing one of those paths invalidates reuse.
This allowance covers one sibling from-import and one unshadowed `ImportError`
handler containing only literal package metadata assignments. Other handlers and
evaluated metadata remain unchecked.

Plain, unused `__getattr__` and `__dir__` functions also defer their bodies.
Python can call `__getattr__` when a module member is missing. An import that
needs that hook remains unchecked, even when a same-named child file exists.

A library may create an unused marker while it defines a helper:

```python
class Marker:
    def __repr__(self):
        return 'marker'

EMPTY = Marker()

def relay(value):
    return value
```

This plain declaration and default empty construction do not prevent an otherwise supported answer.
The method body stays deferred. The supported class has no base or one direct, unshadowed built-in
base: `object`, `dict` or `Exception`. Parentheses and comments around that base are allowed.
Decorators, type parameters, multiple bases, unpacking and explicit metaclasses remain unchecked.
Its body contains comments, literal strings, `pass`, scalar attributes or supported method declarations with inert defaults.
It may also declare literal `__slots__`: a string, tuple or list of distinct ASCII
attribute names that do not conflict with class declarations or start with `__`.
For example, `__slots__ = ('value',)` reserves one instance attribute named `value`.
Unshadowed built-in `classmethod`, `staticmethod` and `property` can decorate an
unused method. These wrap the method during class creation without calling its
body. Custom decorators, stacks of decorators and calling those methods remain
outside this allowance.
Default instance construction requires no base or `object`; constructing a `dict` or `Exception`
subclass stays unchecked. The call must name an unchanged class defined earlier in the same file
and pass no arguments.

For example, a helper module can declare an exception and a cache type before the function you need:

```python
class SkipMemory(Exception):
    pass

class CacheMemory(dict):
    def __init__(self, timeout):
        self.timeout = timeout

def relay(value):
    return value
```

The declarations no longer block a supported `send(relay(read_input()))` trace. Neither constructor
runs merely because its class is defined. An imported class value keeps its defining file and
declaration position. Required base names must be unshadowed in that module; explicit `__builtins__`
access disables this base allowance. A custom base can run `__init_subclass__`, so
`class CacheMemory(CustomBase): ...` remains unchecked even when it looks similar.

For example, adding `def __init__(self): read_input()` makes `EMPTY = Marker()` execute custom code.
That initialization remains unchecked, as do instances with custom `__new__` or `__del__` methods,
custom descriptors and other evaluated class-body statements.
Python's [class creation and construction rules](https://docs.python.org/3.14/reference/datamodel.html#creating-the-class-object)
explain these calls. Constructing imported classes, special class metadata and rebinding remain incomplete.
Reading `EMPTY` in a function also remains incomplete: the scalar model does not trace global object values.

## Follow a helper through another function name

Suppose a module exposes its helper under a shorter name:

```python
# helpers.py
def relay(value):
    return value

public = relay
```

With summaries enabled, fr can follow `send(public(read_input()))` to `relay`.
The same applies when `relay` was imported from a supported local module before the assignment.
Imports, re-exports and literal export lists can expose `public` to other modules.
The trace retains the original helper's parameter and return locations.
Changing `relay` to return zero removes the connection to that output.

The assignment only binds a new name; it does not call the function.
See Python's [assignment rules](https://docs.python.org/3.14/reference/simple_stmts.html#assignment-statements).
Both sides must be plain ASCII names, with the original name already bound in that module.
The target name must be new, and the source must resolve to a function within the existing sixteen-hop limit.
Import and alias hops share that limit. A single-file alias chain counts its final function too.
Each analysis admits at most 128 function-alias declarations, without changing the import lookup limit.
Dependency records retain each admitted assignment and reject missing or inconsistent alias hops.

For example, `public = relay` before defining or importing `relay` remains unchecked.
So do `public = relay()`, attribute reads, annotated or chained assignments, and rebinding either name.
Calls through stored built-ins, classes, module objects and global values remain unsupported.
Reading the function object in an expression also remains incomplete; supported alias calls are a separate case.
Local shadowing (a nearer declaration hiding an earlier name), explicit global declarations, function attribute changes and shared mutable objects still need separate handling.

## Trace a helper beside an unused built-in reference

Suppose a module stores Python's sorting function for another part of the program:

```python
# helpers.py
sorter = sorted
map = map

def relay(value):
    return value
```

With summaries enabled, fr can still follow `send(relay(read_input()))`.
These assignments store functions without calling them. Changing `relay` to return zero
removes the connection to the output. Supported local imports behave the same way.
Calling `sorter`, or reading that function object as a value, still leaves the answer incomplete.

Both sides must be plain ASCII names, and the destination must be new.
The source must be an unshadowed name from Python's [built-in function and type list](https://docs.python.org/3.14/library/functions.html).
`help` is excluded because the `site` module supplies it. Special destination names are excluded too.
For example, `sorted = 0; sorter = sorted` does not qualify as a built-in reference.
A previously defined local function named `sorted` instead follows the ordinary function-alias rules.
Calls, attributes, parentheses, annotations, chained assignments and rebinding remain unchecked.
Any explicit `__builtins__` reference in the module prevents this admission, including a deferred function parameter.
The result assumes ordinary, unchanged built-ins; it does not establish behavior under custom loading or monkey patching.
Python's [name-resolution rules](https://docs.python.org/3.14/reference/executionmodel.html#resolution-of-names)
explain why a module binding takes precedence over a built-in with the same name.

## Keep a built-in type map during import

A library may prepare a map of built-in types before defining the helper you want to trace:

```python
FACTORIES = {
    type(object.__dict__): dict,
    type({}.keys()): list,
    type({}.values()): list,
    type({}.items()): list,
}

def relay(value):
    return value
```

That setup no longer blocks a supported `send(relay(read_input()))` trace.
The map stores known type objects; it does not construct any of its values.
It also preserves earlier known markers for an unused declaration such as `def unused(key=EMPTY): ...`.

Keys may be direct built-in type names or `type(...)` applied to a supported literal, `object.__dict__`,
or an empty dictionary's argument-free `keys()`, `values()` or `items()` call.
Values must be direct built-in type references. The admitted names are `bool`, `bytes`, `complex`,
`dict`, `float`, `frozenset`, `int`, `list`, `object`, `set`, `str`, `tuple` and `type`.
Parentheses and comments are allowed. The whole initializer still fits within 128 named syntax nodes.

The destination must be a new ASCII module name outside special metadata. Required built-in names
must be unshadowed; any explicit `__builtins__` reference disables this allowance.
Custom objects, arbitrary attributes, computed arguments, constructor calls, unpacking and comprehensions remain unchecked.
For example, `type(custom.keys())` may execute user code, while `type({}.keys())` uses an empty built-in dictionary.
An imported map retains its defining file, declaration position and distinct `registry` value kind.
Import aliases, reexports and explicit star exports preserve that record.
Reading, calling, changing or rebinding the map still leaves the answer incomplete.
The rule describes supported startup behavior; it does not establish a working full-package trace.

## Trace a helper that has type annotations

Suppose your helper declares types, but your question is whether it forwards an input:

```python
# helpers.py
from __future__ import annotations

def relay(value: MissingType) -> MissingType:
    return value
```

With summaries and imports enabled, fr can follow `send(relay(read_input()))` through this helper.
Python postpones these annotations, so the missing type name does not prevent the module from loading.
The directive must appear at the beginning of the defining module, after any module docstring or comments.
A directive in the caller does not apply to its imported helpers.
See Python's [future statement rules](https://docs.python.org/3.14/reference/simple_stmts.html#future-statements).
Python 3.14 also defers ordinary annotations, but this analyzer supports the explicit directive only.
The [Python 3.14 changes](https://docs.python.org/3.14/whatsnew/3.14.html#pep-649-pep-749-deferred-evaluation-of-annotations)
describe that broader behavior.

The import still matters. fr checks for a local `__future__.py`, package, stub or directory.
It assumes the standard CPython feature only when all five local candidates are missing.
Each lookup retains those missing paths; adding a local shadow changes the saved answer's inputs.
A local shadow remains subject to the ordinary import and initialization checks.

Defaults still execute: `def relay(value: MissingType = read_input()): ...` leaves the answer unfinished.
Decorators, type parameters, annotation inspection and annotated class attributes also remain unchecked.
The supported directive imports `annotations` without an alias. It may appear alongside
`division`, `print_function`, `absolute_import` or `unicode_literals`: these request behavior
already mandatory in the declared Python 3 runtime. Those four features alone do not enable
postponed annotations. Unknown features, renamed imports and misplaced directives remain unchecked.
The [imported-module lesson](leap-year-package-question.md) explains the independent Python checks.
Single-file analysis cannot accept it because that mode does not check the import candidates.
Annotations containing `await`, `yield`, assignment expressions or type unpacking remain unchecked.
Each supported annotation contains at most 128 syntax nodes.

## Find the statement that prevents an answer

Suppose a helper's module reads a value while Python imports it:

```python
# helpers.py
metadata = read_input()

def relay(value):
    return value
```

Your selected function may only call `send(relay(0))`. An empty trace for that function does not
check the earlier `read_input()` call. The report stays incomplete and points to
`metadata = read_input()` in `helpers.py` with the reason `startup-call`.
That means the statement contains a call during import that the model cannot check.
It does not mean the call failed or that Python necessarily reached it.

The Python SDK exposes these locations through `analysis.initialization.sites`.
Each site has an exact source occurrence, reasons and plain-language explanations.
For example, use `site.occurrence.path` and `site.occurrence.location.range.start.line`
to find the file and line. `site.occurrence.text(source, revision=analysis.report.at('/revision'))`
reads the corresponding statement from that file's source.

The same result exposes `analysis.initialization.by_file`, a sequence of file summaries.
Each has a `path`, a count of unchecked `statements`, and `reasons` as pairs of reason names and counts.
For the helper above, the summary names `helpers.py`, one statement and one `startup-call`.
Counts include statements beyond the displayed locations. A statement with two reasons counts once
in `statements` and once under each reason, so reason counts can add up to more than the statement count.

| Reported reason | What to inspect in your code |
| --- | --- |
| `startup-call` | A call such as `metadata = read_input()` or `prepare()`. Its effects remain unknown. |
| `startup-assignment` | An unsupported assigned value, such as `metadata = other_value`. |
| `startup-write` | A write to an object or shared table, such as `shared['name'] = value`. |
| `class-definition` or `decorated-definition` | Class setup or a decorator that runs while defining a function or class. |
| `startup-control-flow` | A branch, loop or handler at module level. The model has not decided which startup statements it executes. |
| `initializer-node-budget` | An initializer exceeding the existing 128-node syntax limit. A node is one element of parsed syntax; this is not a line count. |

For example, a long table of callbacks can exceed that syntax limit even though Python only stores the functions.
This reason identifies a checking limit; it does not establish that all the table's other operations are supported.
The detailed locations still point to the whole original statement.

The report shows at most sixteen blocking statements in file and source order.
`analysis.initialization.omitted` counts additional statements or locations omitted to fit the response budget.
Per-file counts survive that omission. They cover only loaded files; a file or source-size limit can leave further files unexamined.
An omitted location does not mean the statement was checked. Import resolution errors remain in
the dependency records and cutoffs; this list describes initialization in files the analyzer loaded.
These locations explain a model limitation and do not assert that the statement executed.

## Rules and executable examples

The rule registry and independently written programs live in
[`python_contract_cases.py`](../tools/python_contract_cases.py). Each program has an explicit
CPython outcome and a separate expected analysis result. Every program also runs with renamed
identifiers, extra Unicode text and a different file location. Only source syntax and declared
caller contracts select analyzer behavior; repository names and expected answers do not.

UTF-8 encodes text as bytes. For example, `é` occupies two bytes, so byte limits can differ from character counts.

| Area | Contract | Explicit limit |
| --- | --- | --- |
| Operands | Evaluate scalar operands in source order; join their origins. Ignore comments. | Arithmetic values are not interpreted. `x - x` retains the origins of `x`. |
| Assignments | Evaluate RHS values once, then write bounded list/tuple targets left to right, including nested and starred patterns. Preserve shared identities and completed writes on failure. | No arbitrary iterables or general object/attribute writes. Up to 64 target writes and nesting depth 16. See the [list limits](analysis-coverage.md#trace-a-shared-list). |
| Expression selectors | `and`, `or`, `not` and conditional expressions preserve evaluation order. Boolean and None literals can select a path. | Variables, numeric values and call results have unknown truth. |
| Comparisons | Transfer operands left to right; later operands may be skipped. | Comparison results remain unknown. Overloaded protocols are outside the model. |
| Statements | Join `if`/`elif`/`else` paths and while fixed points. Iterate bounded dictionaries and live views in insertion order. Preserve nested loops, loop `else`, `break`, `continue`, returns and cleanup. | Statement conditions retain both CFG edges; joins lose correlations. Iteration shares the existing step and collection budgets. Custom iterators remain unchecked. |
| Calls | Evaluate positional expressions before keywords; expand bounded lists/tuples, dictionaries and dictionary views into fixed or variadic parameter slots. A sole `*value` expands after keywords; other positional expansions occur before them. Uncalled inert declarations defer their bodies. | No dynamic dispatch (choosing a callable from runtime values), custom mappings, arbitrary iterators, unpostponed annotations, type parameters, unchecked evaluated defaults or coroutine/generator execution. Expanded and variadic binding errors raise `TypeError`; other invalid bindings remain incomplete. |
| Defaults | Omitted checked scalars have no source origins; explicit arguments replace checked scalar or object defaults. | Consuming object defaults and unchecked definition-time effects remain unfinished. |
| Returns | Direct helper summaries substitute parameter origins. Capture return and modeled error values before cleanup; `finally` can replace the pending exit. | General implicit exceptions, custom error classes and explicit causes remain outside the contract. |
| Cleanup | Run a `finally` section after normal flow, return, explicit raise, break or continue. Keep pending values separate in nested sections. A local helper's explicit raise also enters cleanup. | Cleanup copies count toward the existing 512-block limit. |
| Error handlers | Match builtin `KeyError`, `IndexError`, `LookupError`, `ValueError`, `TypeError`, `Exception` and `BaseException` in order. Preserve origins across helpers and local caught-error names. Handle tuples, bare handlers, `else` and known reraises. Delete caught-error names on exit. | Base-ten conversion of known strings models a possible `ValueError`. Known list bounds and slice failures use the list state at failure. Other implicit exceptions, custom classes and exception groups remain unchecked. Handler expressions have a 128-node syntax limit. |
| Shared lists | Preserve local, returned and nested identities, signed fixed-index reads/writes, append, extend, clear, insert, pop, reverse, copy, slices, concatenation, deletion and checked helper calls. Known bounds failures raise `IndexError`; zero slice steps and extended-slice length mismatches raise `ValueError`. Cleanup and handlers retain earlier mutations. | Up to 64 shared collection objects and 64 items each. Unknown indices, mixed list/scalar receivers, repeated allocation at one call path and recursive list helpers remain incomplete. Insert, pop, reverse and sequence operations require one fixed-length list; slice bounds must be signed integer constants or omitted/None. Exception paths require summaries. |
| Dictionaries | Literal keys, shared identities, reads/writes, deletion, get/pop/setdefault/update/clear/copy, bounded expansion and selected builtin dict construction. `popitem()` returns the last inserted pair and raises `KeyError` on empty dictionaries. Variadic calls pack fresh containers while preserving nested aliases. | `popitem()` needs a known plain dictionary and insertion order. Its tuple shares nested values and an error does not undo earlier removals. |
| Dictionary unions and pairs | Shallow binary unions, named and indexed in-place updates and construction/update from bounded pairs. Indexed targets evaluate once; write-back follows RHS changes to the original container. Errors preserve earlier writes. | Known string, integer, Boolean, None and nested tuple keys; 64 objects/items, 64 key components and depth 16. Attribute targets and custom protocols remain unchecked. |
| Dictionary iteration | Dictionary, keys, values and items iteration reads live entries in insertion order. Saved views retain the original dictionary; list/tuple construction and unpacking make shallow snapshots. Size changes raise `RuntimeError` on advancement. | Equal-size key replacement during active iteration remains incomplete, including deletion and restoration of the original keys. View set operations and custom iterator protocols remain unchecked. |
| Recursion | Direct and mutual recursion grow scalar summaries to a fixed point. Each call substitutes its own arguments. | No modeled normal return does not prove runtime divergence. Stack exhaustion is an implicit exception. |
| Imports | Resolve static local modules, packages, namespaces and re-exports under one root. Check cyclic imports in execution order. Preserve each helper's defining file. Distinct scalar and bounded collection literal bindings stay inert. Literal help text writes to prior unchanged plain functions preserve scalar calls. | No arbitrary search paths, import hooks, evaluated initialization or global value reads. Rebinding, other mutations, special attribute writes, unavailable cycle members and unresolved imports stay incomplete. |
| Caller rules | Named sources introduce origins; sinks report them; sanitizers remove matching contexts; propagators forward them. | These are user-supplied assumptions, not facts inferred about external functions. |
| Names | Local bindings and shadowing prevent guessed external calls and unbound value claims. | Call binding uses the documented ASCII parameter subset. Python name normalization is not universally supported. |
| Locations | Source revisions and exact UTF-8 source byte ranges accompany witnesses. Lines and Unicode columns are one-based. | A derivation trace is not an executable path or mutation authority. |
| Budgets and refusals | Unsupported constructs and exhausted searches carry cutoffs and remain incomplete. Invalid entry syntax, invalid budgets and conflicting caller rules refuse analysis. | A CLI error has no completeness or witness answer. Absence of witnesses in an incomplete report establishes no absence of flow. |

The Python reference defines [expression evaluation order](https://docs.python.org/3.14/reference/expressions.html#evaluation-order),
[assignment semantics](https://docs.python.org/3.14/reference/simple_stmts.html#assignment-statements) and
[name resolution](https://docs.python.org/3.14/reference/executionmodel.html#resolution-of-names).
The table describes the smaller `fr` contract. Detailed limits remain in
[scalar assignments](scalar-assignments.md), [expression control](expression-control.md),
[call binding](call-binding.md) and [literal defaults](literal-defaults.md).

## How to interpret differences

For a helper imported with `from helpers import *`, fr can read a fixed export declaration:

```python
# helpers.py
__all__ = ['relay']

def relay(value):
    return value
```

With `--imports`, a call through `relay` keeps its defining file and can carry the input to an output.
A literal tuple works too; an empty list imports no names but still records the imported file.
A listed name beginning with `_` still counts as an export. Python defines these rules in its
[import reference](https://docs.python.org/3.14/reference/simple_stmts.html#the-import-statement).

The supported declaration uses plain quoted ASCII names in one list or tuple.
Each declaration admits at most 128 names. A wildcard import searches for its provider once,
then keeps a binding record for every exported name. For example, if a module exports `relay`
and 127 other functions, asking whether `send(relay(read_input()))` carries input does not require
128 separate searches for the same module. Its startup code remains part of the answer.

Names in a single `from` statement also share their provider search:

```python
from helpers import relay as selected, another_helper

def entry():
    return send(selected(read_input()))
```

Here fr searches for `helpers` once and keeps both requested bindings, including the alias `selected`.
This works for at most 128 names per statement, with or without parentheses and trailing commas.
A longer list stays incomplete. Separate statements consume separate searches, even for the same provider.
Sharing a provider does not hide its startup code or choose a guessed binding after a collision.

Ordinary imports and shared provider searches use the existing 128-search budget. Every package-child
search, including one from an ordinary named import, also consumes that budget. The source limit stays at 256 KiB
across at most 16 modules. More than 128 distinct imported value declarations refuses analysis;
sharing a provider search does not remove that declaration limit.

The current dependency record stores each provider search in `inputs.modules.lookups`. A wildcard record
contains its literal `exports` and matching `members`; each member keeps its name, resolution,
binding chain, child search and terminal module. Its provider candidates appear once.
A named `from` record stores the first binding and a `names` inventory of `[alias, member]` pairs in source order.
Its `members` hold the remaining bindings, each with an alias, member, prefix, resolution, binding chain,
child search and terminal module. Module imports and wildcard records have a null `names` inventory.
Missing, extra or reordered bindings fail validation. The fixed `names_per_import` limit is 128.
The SDK's `analysis.dependencies.lookups` exposes the expanded binding evidence, while
`analysis.dependencies.lookup_count` reports the searches charged against the budget.

Computed export sets, direct mutations, aliases to the export list and missing declarations remain incomplete.
Colliding imports or local bindings also remain incomplete. A listed package child must preserve an
existing package object before considering a file. Other import-time effects remain unchecked.

The corpus records deliberate differences rather than hiding them as successful execution
predictions. `3 < 2 < sink(source())` does not call the sink in Python. The analysis may retain
that call because it does not evaluate comparison truth. Likewise, arithmetic cancellation
can leave an origin in the model even when Python returns zero.

An implicit exception is a stronger boundary: `1 // 0` stops Python before the following
statement, while the current scalar model can retain that statement with `complete: true`.
Do not use that result as an exception-safety claim. Explicit raise tests check path termination
and argument ordering; they do not establish that the model and Python raise the same error classes for every input.

An unresolved import can stop Python before entry while `fr` retains argument origins through
the unknown call. Such a witness is incomplete and cannot establish that the call can execute.
Imported sink traces can end with caller records after the sink. The audit checks the exact
sink site and permits only AST-backed summary calls after it.

Static module resolution follows the [package-flow contract](agent-investigations.md#static-local-imports).
This corpus does not establish arbitrary imports, general object mutation, async behavior or whole-language
correctness. The earlier repository-flow and effects qualification obligations remain separate.

The authored corpus pairs every program with a renamed/relocated case for each declared rule.
The retained-results report owns the current source-bound inventory counts for this earlier qualification.
Import cases rename module paths as well as identifiers. Separate Python processes prevent
module caches from leaking between programs. Runtime results distinguish definition failures
from exceptions after calling the entry function. External source and sink hooks remain assumptions.

| Coverage | Examples |
| --- | --- |
| Binding | Selected and discarded arguments for positional-only, ordinary and keyword-only parameters (slots that calls must supply by name), including mixed separators; seven invalid bindings retain argument effects. |
| Defaults | Omitted and overridden defaults, required/default mixtures, seven literal forms, evaluated defaults and definition failure. |
| Dictionaries | Shared identities, literal keys, reads/writes, deletion and selected methods. Unions create shallow copies; in-place unions and pair updates preserve aliases and partial writes. Variadic calls pack fresh containers while preserving nested aliases. |
| Recursion | Direct and mutual return, constant return, independent callers, keyword substitution, explicit raise, no normal return and step exhaustion. |
| Imports | Absolute, relative, dotted, aliased and continued imports; regular, namespace and mixed trees; re-exports, child fallback and module alias chains. Each has positive and negative helper bodies. |
| Cross-file evidence | Keyword binding, defaults, equal helper names in different files, explicit raise, inert scalar bindings, initialization effects, cycles and missing modules. |
| Sequence unpacking | Flat, nested and starred local targets; list/tuple expansion; fixed-slot calls; partial writes and evaluation order on failures. |
| List sequences | Slices, shallow copies, concatenation, slice replacement and deletion; scalar snapshots, shared inner lists and ordered side effects. |
| List identities | Returned aliases and fresh factories, nested shared writes, replacing outer slots, pop, cycles, cleanup mutation versus rebinding, imported helpers and literal conditional selection. |
| Refusals | Entry syntax errors, local and imported rule conflicts, competing entry stubs, and invalid step, depth and byte budgets. Runtime definition failures and entry exceptions stay separate. |
| Discovery | Two-hop helper discovery with depths two and three; a stopped search has no absence authority. The summary-function count also has an explicit boundary example. |
| Import boundaries | Competing modules/packages and stubs; parameter, assignment and global shadowing; conflicting bindings; module-count, source-byte, lookup-count, component and binding-chain limits. Positive and negative arguments remain independent expectations. |

Hosted collection and tests that reject altered records validate the full inventory, including deliberate
CLI refusals and emitted incomplete reports. B.contract requires every independently reviewed
assertion in the active report. The earlier 252-case report remains historical evidence.
The reviewed corpus targets 597 authored examples and 1,194 original/renamed cases.
Dictionary unions and pair updates add twelve examples, including partial writes
on failure and imported helpers. The expected totals remain 352 incomplete cases and 18 refusals; every earlier
example remains. Hosted qualification must confirm these counts before accepting a report.
The [dictionary guide](analysis-coverage.md#trace-dictionaries-and-variadic-calls) explains
the supported behavior and limits.
`tools/python-contract-qualification.py` audits the retained report, requires all catalog assertions
to match, and checks that every declared rule has paired original and renamed/moved examples.
It reports counts for complete, incomplete and refused cases separately and never rewrites acceptance criteria.
The active report tied to recorded source inputs and acceptance assertions are selected by the
[generated roadmap status](roadmap-status.md#bcontract-specify-reusable-python-behavior).
Repository-general flow and exception/alias semantics remain separate acceptance items.

## Evidence and regression checks

`tools/python-contract.py` collects CPython outcomes and bounded `fr` reports on GitHub runners.
Its offline audit checks the full case inventory, recorded input fingerprints, caller rules, completeness,
cutoffs, declared model differences and exact syntax-tree source locations in every witness. It also checks
module inventories, candidate file states, callee identities, parameter kinds and default locations.
Budget-limited reports must retain the exact independently declared admitted file subset; candidate
facts still correspond to the entire authored workspace. A declared binding-chain cutoff checks the
entry lookup's resolution and sixteen-hop length. Renaming preserves both `.py` and `.pyi` suffixes.
The version-three report retains exit codes, stderr and structured CLI errors separately from
successful reports. The audit checks commands and runtime outcomes even when analysis is refused.
The audit memoizes authored runtime executions; retained outcomes are compared on every audit.
Source and binary
identities are retained. Output digests detect changes; they do not attest that execution occurred.

Focused regressions check comments between operands and explicit continuations inside module names.
Both LF and CRLF imports must preserve binding, runtime results and witness locations.
Full builds and evidence collection stay on hosted runners to protect local interactivity.

The [two-question lesson](check-python-together.md) checks shared startup once in one request,
with separate answers and one shared work and output budget. It introduces the input/output
assumptions and compares both answers with ordinary Python.
