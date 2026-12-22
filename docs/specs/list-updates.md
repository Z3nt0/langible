# Adding and removing list items

Status: implemented language contract, 2026-12-22. The creator approved the
recommended option of each decision, D1 to D5, on 2026-12-20.
`tests/list_updates.rs` encodes the acceptance cases below.

This contract extends the [list-access contract](list-access.md). It lets a program
add an item to the end of an integer list and remove the first or last item.
These three operations are enough for a queue and a stack.

## Problem

Before this contract, lists could not change length. The
[breadth-first](../../examples/breadth-first-search.ngbl) and
[depth-first](../../examples/depth-first-search.ngbl) search examples kept
waiting places in a `Dictionary of Integer to Integer` keyed by position, and
tracked the front, back, or height in separate bindings. Most of each loop was that
bookkeeping, not the search itself.

## Proposal

```text
var queue = [1]
set queue to queue adding 4
set queue to queue adding 9
show first item in queue
set queue to queue removing first item
show queue
```

This prints `1`, then `[4, 9]`.

```text
var stack = [1]
set stack to stack adding 7
show last item in stack
set stack to stack removing last item
show stack
```

This prints `7`, then `[1]`.

| Form | Requires | Result |
| --- | --- | --- |
| `list adding value` | `value` is an `Integer` | New list with `value` at the end |
| `list removing first item` | list is not empty | New list without its first item |
| `list removing last item` | list is not empty | New list without its last item |
| `first item in list` | list is not empty | The first item |
| `last item in list` | list is not empty | The last item |

## Rules

- Lists stay values, as dictionaries do. Each update produces a new list, and
  `set` binds it to a `var`. The original list is unchanged, and a `for each`
  loop keeps iterating over its snapshot.
- Updates group like dictionary updates: after arithmetic and Boolean operators,
  left to right. `queue adding place + 1` adds `place + 1`.
  `queue adding 4 removing first item` adds, then removes.
- `adding` evaluates the list, then the value.
- `first item in` and `last item in` take the same operands as `length of`: a
  list name, a list literal, or a parenthesized expression.
- `first`, `last`, and `item` stay contextual. Existing bindings with those names
  keep working. `scores removing first` on a dictionary still removes the key
  held in a binding named `first`. Only `first item` or `last item` immediately
  after `removing` is the list form.
- The checker chooses the operation from the source type. On a list,
  `adding ... as ...` is a check error. On a dictionary, `adding` without `as`,
  and `removing first item` or `removing last item`, are check errors.
- Removing from or reading an empty list is a source-positioned runtime error at
  the operation, with exit code one, under D3.

## Decisions

Each decision lists the approved option first, in bold. The other options
are kept as the alternatives considered.

### D1. Wording for adding

1. **`list adding value`.** Reuses the dictionary word, which already adds at
   the end of insertion order. One word keeps one meaning: put something new at
   the end.
2. `list with value at end`. States the position, but adds a second phrase for
   a similar operation.

### D2. Wording for removing

1. **`list removing first item` and `list removing last item`.** Parallel to
   dictionary `removing`, and `item` matches `item at position`.
2. `list without first item`. Distinct from dictionary removal, which needs a
   present key, but introduces another word.

### D3. Empty lists

1. **Runtime error.** Matches dictionary `removing` on a missing key and
   out-of-range `item at position` reads. Messages name the operation:
   `cannot remove the first item of an empty list` and
   `cannot read the last item of an empty list`.
2. Removing from an empty list returns an empty list. This avoids an error but
   hides the bug of popping more often than pushing, and gives no answer for a
   read.

A program that must handle an empty list checks `length of list > 0` first.

### D4. First and last reads

1. **Add `first item in list` and `last item in list`.** Without them, reading
   a stack's top is `item at position length of stack in stack`.
2. Leave reads to `item at position`. Smaller change, but the queue and stack
   examples stay hard to read.

### D5. Sentence forms

1. **Defer.** Statements such as `Add place to the end of queue.` would be the
   first statement that changes a binding without `Set`. That needs its own
   rule for which bindings a statement may change.
2. Add sentence statements now, alongside the expression forms.

## Effect on the examples

The breadth-first search loop now reads:

```text
var queue = [start]
while length of queue > 0
    let place = first item in queue
    set queue to queue removing first item
    let next_step = (lookup place in steps otherwise 0) + 1
    for each neighbor in lookup place in roads otherwise []
        if not (steps has key neighbor)
            set steps to steps adding neighbor as next_step
            set queue to queue adding neighbor
        end if
    end for
end while
```

The `front` and `back` bindings and the queue dictionary are gone. The
[depth-first example](../../examples/depth-first-search.ngbl) changed the same
way, using `last item in` and `removing last item`. Both print the same output
as before.

## Acceptance cases

| Case | Expected outcome |
| --- | --- |
| `show [1, 2] adding 3` | `[1, 2, 3]` |
| `show [] adding 3` | `[3]` |
| `show [1, 2, 3] removing first item` | `[2, 3]` |
| `show [1, 2, 3] removing last item` | `[1, 2]` |
| `show [5] removing first item` | `[]` |
| `show first item in [4, 9]`, then `last item in [4, 9]` | `4`, then `9` |
| Removing the first or last item of `[]` | Runtime error naming the operation |
| `first item in []` or `last item in []` | Runtime error naming the operation |
| Update a copy, then `show` the original | Original unchanged |
| Update the source `var` inside `for each` over it | Loop sees the snapshot |
| `[1] adding 2 + 3` | `[1, 5]` |
| `[1] adding 2 removing first item` | `[2]` |
| `[1] adding "two"` or `[1] adding true` | Check error at the value |
| `[1] adding 2 as 3` | Check error |
| `"text" removing first item` | Check error at the source |
| `first item in 5` | Check error at the operand |
| Dictionary `adding key` without `as`, or `removing first item` | Check error |
| Dictionary `removing first` where `first` is a binding | Removes that key, as today |
| Bindings named `first`, `last`, and `item` | Existing programs still work |
| Breadth-first and depth-first examples rewritten with these forms | Same output as today |

## Implementation

The parser's update rule treats `adding value` without `as` as an append, and
`first item` or `last item` after `removing` as a list removal. The checker
then requires a list source, and reports a dictionary source as missing `as`
or as the wrong type. `first item in` and `last item in` join `length of` among the
primary expressions. Code generation adds checked helpers for the empty-list
errors. `set queue to queue adding ...` and `removing ...` change the stored
list directly, as dictionary updates do.

Removing the first item moves the remaining items in the current list
representation. No performance claim is made. A different representation can
come later without changing these rules.

## Out of scope

Adding at the start or at a position, replacing an item, removing by value,
reading and removing in one step, lists of text or other types, and sentence
statement forms.
