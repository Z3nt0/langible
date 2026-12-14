# Language syntax

Status: selected syntax direction; incomplete language specification.

The creator selected compact declarations, explicit `set` updates, descriptive
collection operations, and explicit `end` blocks on 2026-12-14. These conventions
replace the earlier alternatives discussed in chat. The creator subsequently
selected Rust + Cargo, Rust source generation, native compilation through `rustc`,
and `show` output. The [first compiler contract](first-compiler.md) defines the
implemented text-only subset.

Langible source files use `.ngbl`, UTF-8 text, and LF line endings. The examples
below specify intended results for the broader language. Numeric, collection, and
block examples are not implemented by the first compiler.

## Goal

Nontechnical people and AI-assisted programmers should be able to understand,
review, safely edit, and maintain programs. Vocabulary should communicate changes
to state and differences between collection operations. Readability and safe-editing
benefits remain hypotheses until evaluated with representative users.

## Selected output

`show expression` writes the value's text representation and an LF to standard
output. The first milestone accepts only text values. Output formatting for
future numeric and collection types remains draft.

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

The distinction concerns bindings. Mutation of values held by a binding, sharing,
copying, shadowing, and changes of type require further decisions. A `let` binding
does not by itself define deep immutability for every future value type.

## Selected collection direction

Use descriptive operations whose meanings remain distinct:

| Form used in the examples | Intended operation |
| --- | --- |
| `from item in items` | Introduce the input collection and an item name |
| `keep where condition` | Retain matching occurrences |
| `transform each expression` | Produce one result per retained occurrence |
| `take N` | Retain at most the first N occurrences |
| `sort ascending` | Put the current values in ascending order |

These forms establish the direction and the examples below, rather than a complete
query grammar. They do not reserve every word globally or define all combinations
of operations.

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

The scope and meaning of the item name after transformation, sorting by a key,
tie-breaking, lazy execution, callback effects, and invalid counts remain draft.
First-match lookup, grouping, deduplication, and ranking also need their own
contracts before they become language features.

## Selected block boundaries

Explicit `end` closes a block. Indentation communicates nesting to readers; it does
not determine scope. In the collection examples, the closing `end` finishes the
collection expression.

Each nested block needs its own closing `end`. Missing or unmatched `end` must be
reported as a source-level syntax error. The complete set of block-opening
constructs, line-continuation rules, and exact grammar remain draft.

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

These numeric and collection examples remain specifications for future tests.
The first milestone tests analogous binding rules using text values, as specified
in its own contract. It does not implement the numeric or block grammar above.

## Remaining decisions

- Full grammar, identifier rules, comments, operators, precedence, and statement
  continuation.
- Types, annotations, numeric width and overflow, equality, and missing values.
- Lexical scopes, shadowing, ownership, copying, value mutation, and effects.
- Function declarations, parameter and return syntax, and control-flow keywords.
- `show` formatting for value types beyond text.
- The remaining collection contracts identified above.
- Platform support beyond the verified Windows x64 compiler target.

Rust implementation and Rust code generation are selected and implemented for the
first milestone. Rust-comparable runtime performance remains a target requiring
measured evidence. This implementation does not establish it.
