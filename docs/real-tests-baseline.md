# First real-repository round: the baseline

This page reports the first round of the [real-test protocol](real-tests.md#real-repository-checks).
Three pinned Python projects ran their own tests under a recorder, and fr answered the same questions.
For example, cachetools' tests made 393 distinct calls between its functions. `fr graph` has 138 of them.

- Date: December 31, 2026. Tool: the `fr` built from the pull request that added this page.
- Runner: the [Real-repository checks](../.github/workflows/real-repositories.yml) workflow, with Python 3.14.
- Inputs: [the project list](../tests/real-repositories/projects.json) and [the pinned test packages](../tests/real-repositories/python-wheels.txt).
- Floor: [the saved summary](../tests/real-repositories/baseline.json). A later run fails when a rate falls below it.
- The floor now holds the rates [after the second fixes](#after-the-second-fixes), not the rates of this first round.

## Agreement

A rate counts recorded facts that fr also has, over all recorded facts.

| Project | Functions that ran | In the graph | Calls recorded | Calls in the graph | Not listed unused | Not listed unreachable |
| --- | --- | --- | --- | --- | --- | --- |
| `tkem/cachetools` | 191 | 191 (100%) | 393 | 138 (35.1%) | 182 (95.3%) | 184 (96.3%) |
| `pallets/itsdangerous` | 49 | 49 (100%) | 87 | 69 (79.3%) | 46 (93.9%) | 49 (100%) |
| `jd/tenacity` | 152 | 152 (100%) | 219 | 124 (56.6%) | 152 (100%) | 150 (98.7%) |
| All three | 392 | 392 (100%) | 699 | 331 (47.4%) | 380 (96.9%) | 383 (97.7%) |

- Every function that ran is a node in the graph. The misses are all edges.
- The graph has fewer than half of the calls that the tests made.
- Twelve functions ran and `fr unused` lists them. Nine functions ran and `fr entrypoints --unreachable` lists them.
- All three suites passed under the recorder. Two runs of each suite wrote the same record.

## Classes of miss in the call graph

The comparison names each miss by the form of the function and of the call site.
The classes below come from that label and from reading the source at each site.

| Class | Misses | Example | Owner |
| --- | --- | --- | --- |
| Special method | 202 | `self[key]` in `Cache.__setitem__` reaches `__getitem__` of each cache class | Fix for `self` and for a written type; limit for a held value |
| Constructor | 40 | `retry_all(self, other)` and `LFUCache._Link(0)` reach `__init__` | Fix: decide by the class the name resolves to, not by its first letter |
| Name absent at the call site | 39 | `action(retry_state)` over a list of bound methods | Limit, unless the value has one written source |
| Nested function reached without its name | 33 | `cache_info()` reaches the `make_info` closure that a decorator stored | Limit, unless the value has one written source |
| Property | 27 | `self.statistics` reaches the `statistics` getter | Fix for `self` and for a written type |
| Method on `self` | 15 | `self.popitem()` in `Cache` reaches `LRUCache.popitem` | Fix: a call on `self` also reaches each override below the class |
| Method on another receiver | 10 | `serializer.dumps({})` reaches `_CompactJSON.dumps` | Limit, unless the receiver has a written type |
| Method on `super()` | 2 | `super().load_payload(...)` in a mixin reaches `Serializer.load_payload` | Fix: follow the base that the class writes |

- The constructor class shows a real mistake. fr links `Name(...)` to `__init__` only when the name starts with a capital letter.
- The special-method class is the largest. Most of its sites subscript, test or delete on `self` inside a mapping class.
- A call through a value in a field or a list has no single written callee. Those stay stated limits.

## Classes of miss in unused and unreachable code

| Question | Misses | Example | Owner |
| --- | --- | --- | --- |
| `fr unused` | 6 | `cache_clear` in a class that a function builds and returns | Fix: a method of a returned class has users outside the function |
| `fr unused` | 4 | `URLSafeSerializerMixin.load_payload`, which the base class calls through `self` | Fix with the override rule above |
| `fr unused` | 2 | `_DescriptorBase.__get__` and `__set_name__` | Fix: the language calls descriptor methods |
| `fr entrypoints --unreachable` | 9 | `lru_cache` in `cachetools.func`, which only the tests call | Investigate: the tests are entry points |

## After the first fixes

The pull request that followed this round changed how `fr graph` reads Python classes. The same workflow ran again on January 1, 2027.

| Project | Calls recorded | First round | After the fixes | Not listed unused | Not listed unreachable |
| --- | --- | --- | --- | --- | --- |
| `tkem/cachetools` | 393 | 138 (35.1%) | 250 (63.6%) | 182 (95.3%) | 184 (96.3%) |
| `pallets/itsdangerous` | 87 | 69 (79.3%) | 80 (92.0%) | 47 (95.9%) | 49 (100%) |
| `jd/tenacity` | 219 | 124 (56.6%) | 143 (65.3%) | 152 (100%) | 150 (98.7%) |
| All three | 699 | 331 (47.4%) | 473 (67.7%) | 381 (97.2%) | 383 (97.7%) |

What changed in fr:

- A call of a name reaches `__init__` when the name resolves to a class, whatever its first letter. An inherited `__init__` counts.
- On `self`, a subscript, a membership test, an operator, `len` and a loop reach the special method of the class and of each class below it.
- A method call on `self` also reaches each override below the class, and a method that only a subclass declares.
- A read of a property reaches its getter. On `self`, the read also reaches an inherited getter and each override.
- A decorated method now counts among the methods its class declares. Before, fr missed every override of one.
- A base written with a type argument, such as `Serializer[str]`, now counts as a base.
- A function or a method kept in a parameter default has an edge from the function that declares the parameter.
- When two files each declare a type of one name, a reference prefers the type in its own file.

What remains, 226 calls:

| Class | Misses | Example | Owner |
| --- | --- | --- | --- |
| Special method | 138 | `with self.timer`, `self.retry(retry_state)` and `cache[key]` on a value without a written type | Fix for a field that holds one constructed object; limit otherwise |
| Nested function reached without its name | 33 | `cache_info()` reaches the `make_info` closure that a decorator stored | Limit |
| Name absent at the call site | 30 | `action(retry_state)` over a list of bound methods | Limit |
| Method on another receiver | 10 | `link.unlink()` and `serializer.dumps({})` | Limit, unless the receiver has a written type |
| Property | 7 | `super().currsize` and `cache.maxsize` | Fix for `super()`; limit for a value without a written type |
| Constructor | 7 | `self.__class__(...)` and `self.signer(...)` | Limit: the class is a value |
| Method on `self` | 1 | `self.sleep(...)`, where a field holds a function | Limit |

- The unused and unreachable misses keep their owners from the table above. One unused miss went away with the override rule.
- fr now reports 903 calls that no test made, up from 810. Nobody has checked the 93 new ones.
- One wrong edge showed up and stays open. `tuple.__hash__(self)` inside `_HashedTuple.__hash__` resolves to that same method.

## After the second fixes

A second pull request followed the misses that the first fixes left. The same workflow ran again on January 2, 2027.

| Project | Calls recorded | After the first fixes | After the second fixes | Not listed unused | Not listed unreachable |
| --- | --- | --- | --- | --- | --- |
| `tkem/cachetools` | 393 | 250 (63.6%) | 285 (72.5%) | 191 (100%) | 191 (100%) |
| `pallets/itsdangerous` | 87 | 80 (92.0%) | 81 (93.1%) | 49 (100%) | 49 (100%) |
| `jd/tenacity` | 219 | 143 (65.3%) | 143 (65.3%) | 152 (100%) | 152 (100%) |
| All three | 699 | 473 (67.7%) | 509 (72.8%) | 392 (100%) | 392 (100%) |

What changed in fr:

- A Python method whose name starts with `test_` is an entry point, as a test function already was.
- An edge that fr adds from a class hierarchy, a held function or a special method now counts as a use of its target.
- An import of a Python module prefers the `.py` file over a `.pyi` stub beside it. Before, the stub made the import ambiguous.
- A class attribute assigned `staticmethod(f)` or `classmethod(f)` holds `f`, and a call through the attribute reaches it.
- A field that a class only ever assigns one constructed class counts as that class. `with self.timer` then reaches `__enter__` and `__exit__`.
- The same holds for a field of a base class in the same file, and for a property that only returns such a field.
- A property read on `super()` reaches the getter of the nearest base.
- A member of a builtin type or of a module outside the workspace gets no edge.
- A parameter named like a builtin, as in `hash=tuple.__hash__`, no longer counts as that builtin.
- Those two rules remove the wrong edge from `_HashedTuple.__hash__` to itself.

What changed in the comparison:

- An unused parameter on the line of a function no longer counts as that function in the unused list.

What remains, 190 calls:

| Class | Misses | Example | Owner |
| --- | --- | --- | --- |
| Special method | 104 | `cache[key]` on a value without a written type, and `self.retry(retry_state)` where a parameter fills the field | Limit, unless the value has a written type |
| Nested function reached without its name | 33 | `cache_info()` reaches the `make_info` closure that a decorator stored | Limit |
| Name absent at the call site | 29 | `action(retry_state)` over a list of bound methods | Limit |
| Method on another receiver | 10 | `link.unlink()` and `serializer.dumps({})` | Limit, unless the receiver has a written type |
| Constructor | 7 | `self.__class__(...)` and `self.signer(...)` | Limit: the class is a value |
| Property | 6 | `cache.maxsize` on a value without a written type | Limit |
| Method on `self` | 1 | `self.sleep(...)`, where a field holds a function | Limit |

- Every function that ran now stays off the unused and unreachable lists on all three projects.
- fr now reports 891 calls that no test made, down from 903. Nobody has checked them.
- `fr unused` still lists declarations inside a `.pyi` stub. That stays open.

## Limits of this round

- The recorder shows only what the tests exercised. A reported call that no test made counts as unknown, not wrong.
- fr reports 810 calls between these projects' functions that no test made. Nobody has checked them.
- One tenacity test stays out. It bounds elapsed time, and the recorder slows the run.
- All three projects are Python libraries that fr's earlier studies already used. They do not stand for unfamiliar code.
- This round covers the call graph and unused code. Types, renames and duplicates come [after it](real-tests.md#prepared-and-remaining-work).

## Run it again

- Open a pull request that touches the analysis, or start the workflow by hand.
- The run uploads each project's test log, record, fr answers and comparison as the `real-repository-round` artifact.
- After a fix raises a rate, copy the new `summary.json` over the saved summary in the same pull request.

## Related records

- [Protocol](real-tests.md): the questions, the oracles and the pass rule.
- [Plan](../PLAN.md#next-work): how these classes become the next work.
- [Evaluation index](evaluations.md): every other study and its limits.
