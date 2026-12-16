# List length and indexed access

Status: implemented language contract. It extends the
[implemented integer-list contract](numbers-and-collections.md#integer-lists).

## Expressions

```text
let scores = [72, 91, 84]
show length of scores
show item at position 2 in scores
```

The output is `3` followed by `91`, on separate lines.

- `length of list` returns an `Integer`. The length of an empty list is zero.
- `item at position index in list` reads an `Integer` from a `List of Integer`.
  Positions start at one. The last position equals the list's length.
- An index below one or above the length reports a source-positioned runtime
  error at `item`, even when the index is a literal. The diagnostic includes
  the requested position and the actual list length. For example,
  `position 4 is out of range for a list of length 3`.
- Both forms take a list name, a list literal, or a parenthesized expression
  that produces a list. An operator after the list operand applies to the
  resulting integer. The index takes an integer expression up to the delimiting
  `in`. An access evaluates the index once, then the list once. Type checking
  rejects operands of the wrong type.
- Both forms read the list as a value. Their opening phrases use contextual
  words, so existing bindings and function names remain valid.

The first slice covers length and reads from integer lists. List element writes
and additional list types need separate contracts.

## Acceptance cases

| Expression or case | Expected result |
| --- | --- |
| `length of []` | `0` |
| `length of [72, 91, 91]` | `3` |
| `item at position 1 in [72, 91]` | `72` |
| `item at position (1 + 1) in [72, 91]` | `91` |
| Positions `-1`, `0`, and `3` in `[72, 91]` | Runtime error naming the position and length |
| `item at position 1 in []` | Runtime error naming position `1` and length `0` |
| `length of "scores"` or `item at position true in [72]` | Check error at the invalid operand |
| `length of (scores)` and `item at position 1 in (scores)` | Same results as using the name directly |
| Bindings named `length`, `of`, `item`, `at`, and `position` used as ordinary names | Existing behavior preserved |

## Binary search

The [runnable example](../../examples/binary-search.ngbl) takes an integer list
sorted in ascending order and returns whether the target is present. It starts
with the first and last positions, then narrows the interval after comparing
the midpoint with the target. The tests exercise empty and single-item lists,
targets at both ends, repeated values, and missing targets. Length and indexed
reads borrow named lists in generated Rust, including inside the search loop.
