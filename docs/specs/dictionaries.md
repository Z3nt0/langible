# Dictionaries

Status: implemented language contract, 2026-12-14. All seven design decisions
are settled.

This contract extends the implemented
[functions and control-flow contract](functions-and-control-flow.md). It adds a
key-to-value collection that preserves Langible's existing commitments: no null
value, value semantics, explicit updates through `set`, static types inferred for
bindings, and labelled `end` blocks.

## Evidence basis

No controlled study compares how novices understand dictionary names, lookup
syntax, or missing-key behavior. The choices below follow precedent from other
languages and the known hazards listed in [references](#references). They are
hypotheses to evaluate with target readers, not established readability results.

- Silent absent values on lookup are a documented beginner trap (Lua's `nil`).
  Langible has no null and should not introduce one through dictionaries.
- Two lookup forms with different failure behavior (Python's `d[k]` and `d.get(k)`)
  give readers two meanings to remember for one operation.
- Unspecified iteration order (Rust's `HashMap`, Go maps) makes output vary between
  runs. Langible programs display values with `show`, so order must be defined.
- Silently keeping the last duplicate key (Python, Kotlin, Gleam) hides a lost entry
  after an edit. Swift and Clojure reject duplicates.
- Pyret, Elm, Gleam, and Clojure return a new dictionary on update, matching
  Langible's list snapshots.

## Type spelling

```text
Dictionary of Text to Integer
```

`Dictionary of K to V` names a dictionary whose keys have type `K` and whose values
have type `V`. In this slice, `K` is `Text` or `Integer`, and `V` is `Integer`,
`Text`, `Boolean`, or `List of Integer`. The [text lists contract](text-lists.md)
adds `List of Text` as a value type, and the [record contract](records.md) adds
records and lists of records. Nested dictionaries, dictionary keys, and
Boolean or list keys are out of scope. The name "record" is not used because it
conventionally means a fixed set of named fields.

Function parameters and results may use dictionary types under the existing
annotation rules. Bindings continue to infer their types.

## Literals

```text
let scores = dictionary
    "Ana" to 91
    "Ben" to 78
end dictionary
```

`dictionary ... end dictionary` is an expression block. Write one `key to value` per line,
or separate entries with commas on one line, as in
`dictionary "Ana" to 91, "Ben" to 78 end`. Keys and values are expressions, evaluated top to bottom,
key before value. Bare `end` also closes the block, consistent with other blocks.
All keys must have one type and all values one type.

An empty dictionary has no entries to infer from, so it is written with its type:

```text
var attendance = empty Dictionary of Text to Integer
```

Duplicate keys are errors. The checker reports equal literal keys at the second
key and identifies the first, including for signed integers and equivalent
spellings. Computed keys that turn out equal are a runtime
error at the duplicate entry. Neither case silently keeps one value.

## Lookup and membership

```text
let ana = lookup "Ana" in scores otherwise 0
let has_cai = scores has key "Cai"
```

- `lookup key in dictionary otherwise fallback` is the only lookup form. It returns
  the stored value when the key is present, otherwise the fallback. The fallback
  must have the value type. It is evaluated only when the key is absent, so a
  fallback that would fail cannot fail when the key is present. It must still pass
  name and type checking.
- `dictionary has key key` produces a Boolean.
- No lookup form returns an absent value or fails on a missing key. A program that
  must treat absence as an error checks `has key` and handles it explicitly.

## Updates

Dictionaries are values. Updates produce a new dictionary, which `set` binds to a
`var`. Within one function or at top level, `set` is the only way to change a binding.
The [ownership contract](ownership.md#look-and-change) supersedes the original rule
that `set` is the only way anywhere: a call marked with `change` can also change it.

```text
var roster = scores
set roster to roster adding "Cai" as 85
set roster to roster changing "Ana" to 95
set roster to roster removing "Ben"
```

| Form | Requires | Result |
| --- | --- | --- |
| `d adding key as value` | key absent | New dictionary with the entry appended |
| `d changing key to value` | key present | New dictionary with the value replaced in place |
| `d removing key` | key present | New dictionary without the entry |

Violating a requirement is a runtime error at the update expression. Adding and
changing are separate operations so an accidental overwrite or accidental insert is
visible in review. After the example, `scores` is unchanged.

## Order, iteration, and display

Entries keep insertion order. `changing` keeps an entry's position. `removing`
then `adding` the same key places it last.

```text
for each name, score in roster
    show name
    show score
end for
```

`for each key_name, value_name in dictionary` visits entries in insertion order,
over a snapshot taken before the loop, under the existing loop rules. Both names
behave as `let`. Collection pipelines over dictionaries are out of scope.

For example, `show roster` prints `{"Ana" to 95, "Cai" to 85}`. Braces distinguish
dictionaries from lists. Text keys and values use quotes and source escapes.
An empty dictionary displays as `{}`.

## Equality

Equality is currently limited to integers. Dictionary equality is deferred. When it
is added, it should compare entries regardless of order, as Python does.

## Errors

Runtime errors use the existing source-positioned format and exit one:

- duplicate key in a dictionary literal;
- `adding` a key that is already present;
- `changing` or `removing` a key that is absent.

Messages name the key, for example `key "Ana" is already in the dictionary`.

## Acceptance cases

| Case | Expected outcome |
| --- | --- |
| Build the `scores` literal and `show` it | `{"Ana" to 91, "Ben" to 78}` |
| `lookup "Ana" in scores otherwise 0` | `91` |
| `lookup "Zed" in scores otherwise 0` | `0` |
| Fallback that divides by zero, key present | No error; stored value |
| `scores has key "Ben"`, then `"Zed"` | `true`, then `false` |
| Literal with `"Ana"` twice | Check error at the second key |
| Computed keys that collide | Runtime error at the duplicate entry |
| `adding` an existing key; `changing` or `removing` a missing key | Runtime error naming the key |
| Update a copy, then `show` the original | Original unchanged |
| `changing` an entry, then iterate | Entry keeps its position |
| `removing` then `adding` a key, then iterate | Entry is last |
| Iterate while updating the source `var` | Loop sees the snapshot |
| `show empty Dictionary of Text to Integer` | `{}` |
| Mixed key or value types; unsupported key type | Check error |
| Wrong fallback type | Check error |
| `set` on a `let` dictionary | Check error |
| Inline entries separated by commas | Same result as the block form |
| Dictionary parameter and return, update in a copy | Caller keeps its snapshot |
| Use dictionary words as bindings and function names | Existing programs still work |
| Mismatched labels, missing delimiters, extra loop names, excessive nesting | Check error |

## Expression and name rules

All new words are contextual. `dictionary`, `empty`, `lookup`, `otherwise`, `has`,
`key`, `adding`, `changing`, `removing`, and `as` remain available as names.
The existing reserved word `to` stays reserved. Use the typed empty form for
zero entries. If a key could also read as an update, group the key. For example,
`dictionary changing -1 to 2` changes key `-1` on a binding named `dictionary`.
Write `dictionary (changing - 1) to 2 end` to use subtraction in a literal.

Membership groups like an integer comparison. Dictionary updates group after
Boolean and arithmetic operators and apply left to right. Lookup evaluates the
key, then the dictionary, then the fallback only on a miss. Parenthesize a
compound fallback, as in `lookup key in scores otherwise (base + bonus)`.
The expression `lookup key in scores otherwise 0 + 1` adds one to the result.
The existing expression nesting limit applies throughout.

## Out of scope

Pipelines over dictionaries, `keys of` and `values of` (they need text lists),
dictionary equality, nested dictionaries, sorted dictionaries, default-value
dictionaries, mutable references, and performance claims.

## References

- Python Standard Library, Mapping Types — `dict` (missing keys, insertion order,
  equality).
- Ierusalimschy, *Programming in Lua*, §2.5 Tables (`a.x` versus `a[x]`, `nil`).
- Rust standard library, `std::collections::HashMap` (arbitrary iteration order).
- Go 1 Release Notes, "Iterating in maps" (order defined to be unpredictable).
- Swift standard library `Dictionary` and Clojure design notes (duplicate keys).
- elm/core `Dict`, Gleam `gleam/dict`, Pyret `string-dict` (immutable updates,
  explicit absence).
- Microsoft, `XLOOKUP` function; MIT App Inventor Dictionary Blocks (lookup with a
  not-found value).
- Stansbury, "Students' (Mis)Understanding of Dictionaries", SIGCSE 2015 poster;
  Karpierz and Wolfman, SIGCSE 2014 (limited dictionary-misconception evidence).
