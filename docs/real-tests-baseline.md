# First real-repository round: the baseline

This page reports the first round of the [real-test protocol](real-tests.md#real-repository-checks).
Three pinned Python projects ran their own tests under a recorder, and fr answered the same questions.
For example, cachetools' tests made 393 distinct calls between its functions. `fr graph` has 138 of them.

- Date: December 31, 2026. Tool: the `fr` built from the pull request that added this page.
- Runner: the [Real-repository checks](../.github/workflows/real-repositories.yml) workflow, with Python 3.14.
- Inputs: [the project list](../tests/real-repositories/projects.json) and [the pinned test packages](../tests/real-repositories/python-wheels.txt).
- Floor: [the saved summary](../tests/real-repositories/baseline.json). A later run fails when a rate falls below it.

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
