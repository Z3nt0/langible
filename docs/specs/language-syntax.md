# Language syntax

Status: selected syntax direction; incomplete language specification.

The creator selected compact declarations, explicit `set` updates, descriptive
collection operations, and explicit `end` blocks on 2026-12-14. These conventions
replace the earlier alternatives discussed in chat. The creator subsequently
selected Rust + Cargo, Rust source generation, native compilation through `rustc`,
and `show` output. The [first compiler contract](first-compiler.md) records the text
milestone. The implemented [numbers and collections contract](numbers-and-collections.md)
extends it with checked integers and eager integer-list pipelines.

Langible source files use `.ngbl`, UTF-8 text, and LF line endings. The examples
below are supported by the current compiler within the numeric/list contract.
Other proposed language features remain draft.

The [functions and control-flow contract](functions-and-control-flow.md) is
implemented. It defines readable type annotations, optional checked block labels,
lexical scopes, Boolean operators, and parameter-only value functions that cannot
`show`.

## Goal

Nontechnical people and AI-assisted programmers should be able to understand,
review, safely edit, and maintain programs. Vocabulary should communicate changes
to state and differences between collection operations. Readability and safe-editing
benefits remain hypotheses until evaluated with representative users.

## Selected output

`show expression` writes the value's text representation and an LF to standard
output. Text is displayed directly, integers in decimal, Boolean comparison results
as `true` or `false`, and integer lists with brackets and comma-space separators.
Dictionaries use braces and quote text keys and values.

## Selected declarations and updates

```text
let pass_mark = 80
var passed = 0

set passed to passed + 1
```

- `let name = expression` declares a binding that cannot be reassigned.
- `var name = expression` declares a binding that can be reassigned.
- `set name to expression` evaluates the expression using the current values, then
  updates an existing `var` binding. It does not create a name.
- `=` introduces a declaration's initial value. Bare assignment such as
  `passed = passed + 1` is not an update statement.

After this example, `pass_mark` is `80` and `passed` is `1`.

The distinction concerns bindings. Updates preserve the type inferred by the
declaration. Current text values and integer-list elements cannot be mutated, and
list bindings/pipelines preserve value snapshots. The
[ownership contract](ownership.md) adds changing a caller's value with `change` and
resources that have one owner.

## Selected collection direction

Use descriptive operations whose meanings remain distinct:

| Form used in the examples | Intended operation |
| --- | --- |
| `from item in items` | Introduce the input collection and an item name |
| `keep where condition` | Retain matching occurrences |
| `transform each expression` | Produce one result per retained occurrence |
| `take N` | Retain at most the first N occurrences |
| `sort ascending` | Put the current values in ascending order |

These forms are implemented for eager integer lists. Their words are contextual,
preserving their earlier use as binding names. This is not a complete query system;
the extension contract defines the supported grammar and stage combinations.

```text
let adjusted = from score in [72, 91, 84]
    keep where score >= 80
    transform each score + 5
end
```

The intended result bound to `adjusted` is `[96, 89]`. Filtering and transformation
preserve the retained occurrences' input order and duplicates. This example
produces a new list without changing its input values.

An all-false filter produces an empty list. Transformation produces one output per
retained occurrence, including when multiple outputs have the same value. These
operations do not implicitly remove duplicates.

Operations apply in their written order. For example:

```text
let first_two_sorted = from number in [3, 1, 2]
    take 2
    sort ascending
end

let smallest_two = from number in [3, 1, 2]
    sort ascending
    take 2
end
```

The intended results are `[1, 3]` for `first_two_sorted` and `[1, 2]` for
`smallest_two`. An optimizer must preserve the defined result when changing an
execution plan. No automatic indexing, fusion, or performance benefit is established
by these words.

The item name denotes the current stage's integer value, including after a
transformation. Negative take counts are runtime errors; zero gives empty and large
counts retain the available items. Sorting is stable and ascending. Each stage
completes before the next, including observable errors. Query item scope and the
remaining restrictions are defined in the extension contract.

Key sorting, laziness, callbacks, first-match lookup, grouping, deduplication, and
ranking still need their own contracts before becoming language features.

The [list-access contract](list-access.md) defines list length and one-based
indexed reads, including out-of-range errors.

The [sentence form](numbers-and-collections.md#sentence-syntax) expresses filtering
and addition in a `From names:` block with `Keep`, `Add`, and `Save as`
sentences, closed by `End.` See the [runnable example](../../examples/sentence-pipeline.ngbl).

## Dictionaries

The [dictionary contract](dictionaries.md) defines insertion order, duplicate
checks, key and value types, and snapshot iteration. Both inline and multiline
literals support bare `end` and checked `end dictionary` labels.

```text
var scores = dictionary "Ana" to 91, "Ben" to 78 end
set scores to scores adding "Cai" as 85
show lookup "Cai" in scores otherwise 0
```

This prints `85`. A missing key uses the fallback. Use `scores has key "Cai"`
to distinguish absence from an entry equal to the fallback.

## Selected block boundaries

Explicit `end` closes a block. Indentation communicates nesting to readers; it does
not determine scope. In the collection examples, the closing `end` finishes the
collection expression. `function`, `if`, `while`, `repeat`, and `for each` blocks
follow the same rule, and `end` may carry a checked label such as `end if`.

Each nested block needs its own closing `end`. Missing or unmatched closings
produce a source-level syntax error. The [sentence forms](functions-and-control-flow.md#sentence-syntax)
of functions, conditionals, and loops open with a colon and close with `End.`.

## Intended acceptance cases

| Case | Expected outcome |
| --- | --- |
| Declare `let pass_mark = 80` and `var passed = 0`, then `set passed to passed + 1` | Bindings contain `80` and `1` |
| `let pass_mark = 80`, then `set pass_mark to 85` | Reject reassignment of a `let` binding |
| `set missing to 1` with no declaration of `missing` | Reject an unknown update target; do not create a binding |
| `var passed = 0`, then bare `passed = passed + 1` | Reject the update statement; require `set` |
| Filter `[72, 91, 84]` at `>= 80`, then add `5` to each retained value | `[96, 89]` |
| Filter `[72, 79]` at `>= 80` | `[]` |
| Filter `[84, 84, 72]` at `>= 80`, then add `5` to each retained value | `[89, 89]` |
| Take two from `[3, 1, 2]`, then sort ascending | `[1, 3]` |
| Sort `[3, 1, 2]` ascending, then take two | `[1, 2]` |
| Remove a required `end` or add an unmatched `end` | Reject with a source-level syntax error |
| Change indentation without changing tokens or statement boundaries | Preserve block structure |

The numbers/collections acceptance suite and checked-in examples exercise these
binding, ordering, empty-result, duplicate, and boundary rules. They do not establish
that nontechnical users can understand or safely edit the language.

## Remaining decisions

- Grammar beyond the implemented subset, comments, and further
  statement-continuation forms.
- Additional numeric types, binding annotations, non-integer equality, and missing values.
- Resources inside collections or records, stored references, and effects beyond the
  function and [ownership](ownership.md#out-of-scope) contracts.
- Functions without a result, output functions, top-level constant capture,
  `break`, and `continue`.
- `show` formatting for future value types.
- The remaining collection contracts identified above.
- Platform support beyond the verified Windows x64 compiler target.

Rust implementation and Rust code generation are selected and implemented for the
first milestone. Rust-comparable runtime performance remains a target requiring
measured evidence. This implementation does not establish it.
