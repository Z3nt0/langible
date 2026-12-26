# Numbers and collections

Status: implemented compiler contract, approved number/list model on 2026-12-14.

The creator approved signed 64-bit integers with checked arithmetic and eager
integer lists. This extends the [first compiler contract](first-compiler.md),
preserving existing text programs, binding rules, and CLI behavior.

## Integers and expressions

- ASCII decimal integer literals range from `-9223372036854775808` to
  `9223372036854775807`. Leading zeros do not change the base. Out-of-range
  literals are source errors. Decimal fractions, exponents, and other bases remain
  unsupported.
- Expressions support parentheses, unary minus, `*`, `+`, and `-`. Unary minus
  binds first, then multiplication, then addition/subtraction. Integer division
  and remainder use `quotient(a, b)` and `remainder(a, b)`; `/` and `%` are check
  errors under the [readability revisions](readability-revisions.md). Binary arithmetic is left-associative. Operands are
  evaluated left to right.
- Every arithmetic operation is checked in optimized and unoptimized programs.
  Overflow, division by zero, and remainder by zero produce a source-positioned
  runtime error and exit one, without a Rust panic or stack trace.
- `quotient` truncates toward zero. `remainder` has the dividend's sign.
  `quotient(MIN, -1)`, `remainder(MIN, -1)`, and negation of `MIN` report overflow.
- Integer comparisons `==`, `!=`, `<`, `<=`, `>`, and `>=` produce Boolean values.
  Comparisons have lower precedence than arithmetic. Both operands must be integers;
  chained comparisons are rejected by type checking. Boolean literals and logical
  operators remain outside this slice. The [plain wording contract](plain-wording.md)
  later replaced `==` and `!=` with `is` and `is not`, extended equality to text
  and Booleans, and made chained comparisons a check error that asks for
  parentheses.
- A declaration infers one type: text, integer, Boolean, or integer list. `set`
  preserves the declared type; there are no implicit conversions.
- `show` displays integers in decimal, Booleans as `true` or `false`, and lists
  as `[1, 2]`, with comma-space separators. Empty lists display as `[]`. Existing
  text display is unchanged. Every `show` adds LF.

## Integer lists

```text
let scores = [72, 91, 84]
let adjusted = from score in scores
    keep where score >= 80
    transform each score + 5
end
show adjusted
```

Expected output is `[96, 89]` followed by LF.

Lists contain integers only, including the empty literal `[]`. Multiline list
literals and trailing commas are allowed. List expressions are value-like:
assigning a list or evaluating a pipeline cannot change another binding's list.
This prototype copies referenced lists when an owned value is required. List
copying, stage buffers, and sorting have costs; no zero-allocation claim is made.

The [list-access contract](list-access.md) defines `length of list` and
`item at position index in list`, with checked one-based positions.

## Pipeline contract

`from item in expression` opens an expression block ending with `end`. Its source
must be an integer list. Each stage is on its own line. Stages execute in written
order, eagerly and to completion before the next stage starts. The input is
evaluated once, and the result is a new materialized list.

| Stage | Contract |
| --- | --- |
| `keep where condition` | Evaluate a Boolean condition once per current item, retaining matching occurrences in order |
| `transform each expression` | Evaluate an integer expression once per current item, producing one output per occurrence in order |
| `take count` | Evaluate an integer count once for the stage, then keep up to that many leading items; zero gives empty, a negative count is a runtime error |
| `sort ascending` | Stable ascending integer sort, retaining every occurrence |

The item name refers to the current stage's item. A filter after transformation
sees the transformed values. It is scoped to per-item stage expressions and is
unavailable after `end` or inside `take`'s count expression. Outer bindings are
readable. Item names cannot shadow an existing binding or enclosing item name in
this milestone. Overlapping item scopes require distinct names; an outer item is
not in scope while its own source expression is being evaluated.

`from`, `in`, `keep`, `where`, `transform`, `each`, `take`, `sort`, and `ascending`
are contextual words, preserving their earlier use as binding names. A query
starts with the full `from name in` pattern. Existing `end` reservation remains.
Neither `true` nor `false` becomes a reserved word in this slice.

Only expressions are allowed in stages: no `show`, `set`, or other side effects.
Errors still count as observable behavior. A transformation that divides by zero
must fail even if a later stage is `take 0`; placing `take 0` first prevents that
transformation from visiting any items. A count expression is evaluated even for
an empty input. An optimizer may not change these outcomes.

Expressions and nested blocks are limited to 128 expression levels so malformed
or deeply nested input produces a diagnostic rather than exhausting the stack.

## Sentence syntax

```text
Let scores be [72, 91, 84].

From scores:
    Keep scores of at least 80.
    Add 5 to each score.
    Save as adjusted.
End.

Show adjusted.
```

This prints `[96, 89]`. `Let name be expression.` declares an immutable
binding. `Show expression.` follows the limits of `show`, including the rule
that functions cannot print. The capitalized statement words and punctuation
are required in these forms.

- `From names:` reads an existing integer list. Its name must end in a
  lowercase `s` with at least one character before it.
- Write one or more `Keep names of at least threshold.` or
  `Add amount to each name.` stages. The name after `Keep` must match the
  source. The name after `each` is the source name with its final `s` removed.
  These spellings identify the stage input and do not declare a binding.
- Thresholds and amounts are integer expressions evaluated for each current
  item. The filter includes values equal to the threshold, and addition is
  checked. Each stage completes in written order and preserves the order and
  duplicates of the occurrences it produces. The source list stays unchanged.
- `Save as result.` followed by `End.` closes the pipeline and declares the
  result in the enclosing scope, with the same binding rules as `let`.

The existing lowercase statements and collection expressions are also
supported. The [sentence forms for functions and control flow](functions-and-control-flow.md#sentence-syntax)
cover further statement patterns. Irregular plurals remain outside the sentence
pipeline contract.

## Acceptance cases

- Display and update integers; preserve text behavior and enforce binding types.
- Respect arithmetic precedence, parentheses, signs, signed bounds, and comparisons.
- Reject fractional and out-of-range literals before invoking the native backend.
- Report arithmetic failures with source line/column and no internal stack trace.
- Filter `[72, 91, 84]` at `>= 80`, then add five: `[96, 89]`.
- Preserve repeated occurrences; produce `[]` for no matches and empty inputs.
- Take two then sort `[3, 1, 2]`: `[1, 3]`; sort then take two: `[1, 2]`.
- Apply filters to transformed values and preserve the original input/snapshots.
- Support outer constants, nested sources, multiline lists, and large valid counts.
- Reject non-Boolean filters, non-integer transformations/counts, non-list sources,
  mixed/nested list elements, scope leaks, shadowing, and missing/unmatched `end`.
- Preserve stage error timing and reject excess expression nesting safely.

The former first-milestone test rejecting `show 42` is superseded by this approved
feature. Replace that rejection with a fractional-number rejection and add positive
integer coverage before implementation. This is a specification change, not a
relaxation to hide an implementation failure.

Fractions, money types, arbitrary-precision numbers, mutable list items,
descending/key sorting, general control flow, functions, logical operators, grouping,
and a query optimizer remain out of scope. Performance and human readability are
not established by passing these tests.
