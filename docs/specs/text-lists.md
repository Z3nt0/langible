# Lists of text

Status: implemented language contract, 2026-12-26. The creator approved the
recommended option of each decision, D1 to D5, on 2026-12-24.
`tests/text_lists.rs` encodes the acceptance cases below.

This contract extends the [integer-list contract](numbers-and-collections.md#integer-lists),
the [list-access contract](list-access.md), and the
[list updates contract](list-updates.md). It lets a list hold text, so programs
can name the things they track instead of numbering them.

## Problem

Before this contract, lists held integers only. A graph or tree whose nodes had
names had to number them, because each node's neighbors were a
`List of Integer`. The
[breadth-first search example](../../examples/breadth-first-search.ngbl) uses
places `1` to `6`, and a reader must keep a separate key to know which is which.
The same limit blocks `keys of` and `values of` on text-keyed dictionaries,
which the [dictionary contract](dictionaries.md#out-of-scope) defers.

## Proposal

```text
var visitors = ["Ana", "Ben"]
set visitors to visitors adding "Cai"
show first item in visitors
show length of visitors
for each name in visitors
    show name
end for
show visitors
```

This prints `Ana`, `3`, then `Ana`, `Ben`, and `Cai` on separate lines, then
`["Ana", "Ben", "Cai"]`.

```text
let roads = dictionary
    "Harbor" to ["Market", "Mill"]
    "Market" to ["Harbor"]
    "Mill" to empty List of Text
end dictionary
show lookup "Quarry" in roads otherwise empty List of Text
```

This prints `[]`.

| Form | Text lists | Result |
| --- | --- | --- |
| `["Ana", "Ben"]` | Every item is `Text` | A `List of Text` |
| `empty List of Text` | Always | An empty `List of Text` |
| `length of list` | Yes | `Integer` |
| `item at position index in list` | Yes | `Text` |
| `first item in list`, `last item in list` | Yes | `Text` |
| `list adding value` | `value` is `Text` | `List of Text` |
| `list removing first item`, `removing last item` | Yes | `List of Text` |
| `for each name in list` | Yes | `name` is `Text` |
| `show list` | Yes | `["Ana", "Ben"]` |
| `from item in list` pipelines | No, under D3 | Check error |

## Rules

- A list has one element type, `Integer` or `Text`. A literal takes the type of
  its first item. Every later item must have the same type, and a mismatch is a
  check error at that item.
- `List of Text` joins `List of Integer` wherever a type is written: function
  parameters, function results, and dictionary values. Bindings still infer
  their types.
- A `List of Text` and a `List of Integer` are different types. `set`, function
  arguments, `lookup` fallbacks, and `adding` all require the exact type, with
  no conversion.
- Lists of text are values, under the same snapshot rules as integer lists.
- Every runtime error keeps its current text. Position errors still name the
  position and length, and empty-list errors still name the operation.
- `empty List of Integer` and `empty List of Text` count as list literals, so
  `length of`, `item at position ... in`, `first item in`, and `last item in`
  take them directly.
- `List` and `empty` stay contextual, as they are today.

## Decisions

Each decision lists the approved option first, in bold. The other options
are kept as the alternatives considered.

### D1. Element types

1. **Add `Text` only.** Named nodes and dictionary keys are the use cases
   waiting on this. One new element type keeps the change small and the
   checker's list rules easy to state.
2. Add `Text` and `Boolean`. No example needs a list of Booleans yet.
3. Allow any value type, including nested lists and dictionaries. That needs
   nested display rules and nested empty forms, with no program asking for them.

### D2. The empty list

`[]` has no item to infer a type from. Today it is a `List of Integer`.

1. **Keep `[]` as `List of Integer` and add `empty List of Text`.** This
   matches `empty Dictionary of Text to Integer`, keeps every existing program
   valid, and needs no new checking pattern. `empty List of Integer` is also
   accepted, for symmetry. When `[]` meets a `List of Text`, the check error
   suggests `empty List of Text`.
2. Give `[]` its type from where it is used: the `set` target, the parameter, the
   `lookup` value type, or the declared result. This reads well but adds
   expected-type checking, a pattern the checker does not have yet.
3. Require a type for every empty list. Clear, but it breaks existing programs
   that write `[]`.

### D3. Pipelines

1. **Keep pipelines integer-only for now.** `sort ascending` would need an
   ordering rule for text, and `transform each` would need rules for changing
   the element type. A pipeline over a `List of Text` is a check error that
   says pipelines need a `List of Integer`.
2. Allow `keep where` and `take` on text lists now, and defer `transform each`
   and `sort ascending`. Workable, but it splits one feature across two
   contracts with no example asking for it.

### D4. Display

1. **Quote text items, as dictionaries do.** `show ["Ana", "Ben"]` prints
   `["Ana", "Ben"]`, with source escapes, so `["a, b"]` and `["a", "b"]` look
   different.
2. Print items bare, as `[Ana, Ben]`. Shorter, but an item containing a comma
   or a space can't be told apart from two items.

### D5. Examples

1. **Add a new example of named places, and leave the integer examples as they
   are.** `examples/named-routes.ngbl` would find the fewest steps between
   named places with a `List of Text` queue. The existing search examples and
   their tests keep covering integer lists.
2. Rewrite the breadth-first search example with names. Fewer files, but it
   changes an example that `tests/traversal.rs` extends, and it leaves
   integer-list queues covered only by the depth-first example.

## Acceptance cases

| Case | Expected outcome |
| --- | --- |
| `show ["Ana", "Ben"]` | `["Ana", "Ben"]` |
| `show ["say \"hi\""]` | Item shown with its source escape |
| `show empty List of Text` | `[]` |
| `show length of ["Ana", "Ben"]` | `2` |
| `show item at position 2 in ["Ana", "Ben"]` | `Ben` |
| `show first item in ["Ana", "Ben"]`, then `last item in` | `Ana`, then `Ben` |
| `show ["Ana"] adding "Ben"` | `["Ana", "Ben"]` |
| `show ["Ana", "Ben"] removing first item` | `["Ben"]` |
| `for each` over a text list | Each item in order |
| Position `3` in a two-item text list | Runtime error naming position and length |
| `first item in empty List of Text` | Runtime error naming the operation |
| `removing last item` on `empty List of Text` | Runtime error naming the operation |
| Update a copy, then `show` the original | Original unchanged |
| `["Ana", 1]` or `[1, "Ana"]` | Check error at the second item |
| `["Ana"] adding 1`, or `[1] adding "Ana"` | Check error at the value |
| `set` a `List of Text` binding to `[]` | Check error that suggests `empty List of Text` |
| `set` a `List of Text` binding to `empty List of Text` | Accepted |
| `show empty List of Integer` | `[]` |
| `List of Text` parameter and result; update in a callee | Caller keeps its snapshot |
| `Dictionary of Text to List of Text` with `lookup ... otherwise empty List of Text` | Stored list, or `[]` on a miss |
| Wrong list type as an argument, result, or fallback | Check error |
| Pipeline over a text list | Check error naming `List of Integer` |
| `List of Boolean` or `List of List of Text` in a signature | Check error naming the supported types |
| Bindings named `List`, `empty`, and `Text` | Existing programs still work |
| Existing integer-list programs and examples | Same output as today |

## Implementation

The checker's single integer-list type becomes a list type with an element
type. Each list operation checks the source is a list, then uses its element
type for reads, appends, and loop names. The parser accepts `List of Text` in
type positions and `empty List of Text` and `empty List of Integer` as
expressions. Text values are static string slices in generated Rust, so a text
list is a `Vec<&'static str>` and reads copy items as integer lists do. The
generated list helpers are generic over the item type, and showing a list
quotes text items with the dictionary display rules.

New list expressions keep to their own checker and generator functions, as the
[compiler architecture](../architecture/compiler.md) requires for recursive
stages.

No performance claim is made for text lists.

`tests/functions_control_flow.rs` previously rejected `List of Text` in a
signature. This approved feature supersedes that case, which now rejects
`List of Boolean`, a list type that stays unsupported. This is a specification
change, not a relaxation to hide an implementation failure.

## Out of scope

`keys of` and `values of`, lists of Booleans, nested lists, lists of
dictionaries, pipelines over text lists, text equality and ordering, membership
tests such as `list contains value`, joining or splitting text, and sentence
forms over text lists.
