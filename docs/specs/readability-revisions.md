# Readability revisions

Status: approved contract, 2026-12-14. The creator approved R1 and R2. Both
change implemented contracts, so existing tests changed with them. Per project
rules, the test change was a separate specification step made before
implementation, not a relaxation to make an implementation pass.
`tests/readability_revisions.rs` encodes the acceptance cases below.

These revisions address two risks found when reviewing the current syntax against
novice-programming research. Each section states the current rule, the proposed
rule, and the migration.

## R1. Integer division

### Current rule

The [numbers and collections contract](numbers-and-collections.md) defines `/` on
integers as division truncated toward zero and `%` as the remainder with the
dividend's sign. `7 / 2` produces `3` without any warning.

### Problem

Readers without programming experience expect `7 / 2` to be `3.5`. A truncated
result is a silently wrong answer, not an error. Python 3 replaced truncating
integer `/` for this reason (PEP 238). Novice misconception studies identify
mathematical prior knowledge as a recurring source of errors.

### Rule

- `/` and `%` on integers become check errors. The diagnostic names the
  replacement, for example
  `error: '/' on Integer values would drop the fraction; use quotient(a, b) or remainder(a, b)`.
- Built-in functions `quotient(a, b)` and `remainder(a, b)` provide the current
  behavior: quotient truncated toward zero, and remainder with the dividend's sign.
  Division by zero and `quotient(MIN, -1)` remain source-positioned runtime errors.
- `quotient` and `remainder` are reserved: bindings and functions cannot use those
  names.
- `/` stays reserved for exact division when a decimal or fraction type is
  specified. This proposal does not add that type.

Named functions need no new grammar, and they state the operation in words that
match how the result is explained.

### Alternatives

- **Keep `/` and document it.** No migration, but the silent surprise remains.
- **Word operators** such as `7 divided by 2`. These read naturally but add
  multi-word operators and leave the question of what the result type should be.

### Migration

Tests, examples, and documentation that use `/` or `%` on integers change to
`quotient` and `remainder`. Affected sources include `tests/numbers_collections.rs`,
`tests/functions_control_flow.rs`, and `examples/numbers.ngbl`. Tests asserting the old operators gain check-error
expectations. The runtime-error tests keep their positions on the new calls.

## R2. Boolean grouping

### Current rule

The [functions and control-flow contract](functions-and-control-flow.md) gives
comparisons higher precedence than `not`, `not` higher than `and`, and `and`
higher than `or`. `not score >= 80` means `not (score >= 80)`, and
`a or b and c` means `a or (b and c)`.

### Problem

Studies of non-programmers found that they read `AND` inconsistently, sometimes
as `OR`, and that they place `NOT` inconsistently. The researchers advise
languages not to rely on implicit Boolean precedence. A reader cannot recover
Langible's precedence table from English.

### Rule

1. Mixing `and` and `or` in one expression without parentheses is a check error.
   `a and b and c` and `a or b or c` remain valid. `a or b and c` must be written
   `a or (b and c)` or `(a or b) and c`.
2. `not` applied directly to a comparison requires parentheses:
   `not (score > 100)`. `not passed` and `not (a and b)` are unchanged.
3. The precedence table is unchanged. These rules only reject forms whose meaning
   depends on it.

The diagnostics state the grouping the current precedence chooses, for example
`this reads as '... or (... and ...)'`, so adding the suggested parentheses never
changes a program's meaning.

### Migration

Affected sources include `tests/functions_control_flow.rs`, which uses
`not n > 95`, `not 2 >= 3`, and `true or false and false`, and
`examples/functions.ngbl`, which uses `not score > 100`. Those tests change to
expect check errors, with parenthesized equivalents added as passing cases.
Short-circuit behavior and its tests are unchanged.

## Intended acceptance cases

| Case | Expected outcome |
| --- | --- |
| `show 7 / 2` | Check error naming `quotient(a, b)` and `remainder(a, b)` |
| `show 7 % 2` | Check error naming `remainder(a, b)` |
| `quotient(1)`, `quotient(true, 1)`, bare `quotient` | Check errors: arity, type, missing `(` |
| `show quotient(7, 2)` and `show remainder(-7, 2)` | `3` and `-1` |
| `quotient(1, 0)` | Source-positioned runtime error |
| `let quotient = 1` | Check error: reserved name |
| `true or false and false` | Check error: reads as `... or (... and ...)` |
| `true and false or true` | Check error: reads as `(... and ...) or ...` |
| `true or (false and false)` | `true` |
| `a and b and c`, `a or b or c` | Accepted |
| `not score >= 80` | Check error: write `not (...)` |
| `not (score >= 80)`, `not passed` | Accepted |

## Further candidates

These are not proposed here. Each needs its own decision. The
[plain wording contract](plain-wording.md) has since adopted `is` and `is not`
and `repeat N times`, and kept `while` pending a reader session.

- **`is` and `is not` for equality.** In one writing task, almost no novices used
  `==` correctly, and non-programmers preferred `is`. `set ... to` already removes
  the clash with assignment.
- **`repeat N times` and `repeat until`.** Non-programmers rated `repeat` the most
  intuitive loop word and `for`, `while`, and `foreach` the least, in both the
  original study and a non-native-English replication.
- **Indentation check or formatter.** Readers took far longer on unindented code.
  Indentation does not define scope in Langible, so a check that it matches the
  `end` structure would keep what readers see consistent with what runs.
- **Translatable diagnostics and a keyword glossary** for readers whose first
  language is not English. Localizing keywords alone is insufficient.
- **A comprehension study with target readers** before claiming readability. Expert
  ratings of intuitiveness track experience with familiar languages.

## References

- PEP 238, Changing the Division Operator.
- Qian and Lehman, "Students' Misconceptions and Other Difficulties in Introductory
  Programming", ACM TOCE 18(1), 2017.
- Pane, Ratanamahatana, and Myers, "Studying the language and structure in
  non-programmers' solutions to programming problems", IJHCS 54, 2001; Pane and
  Myers, PPIG 2000.
- Stefik and Siebert, "An Empirical Investigation into Programming Language
  Syntax", ACM TOCE 13(4), 2013; Lappi, Tirronen, and Itkonen, Software Quality
  Journal 31, 2023.
- Morzeck, Hanenberg, Werger, and Gruhn, indentation RCT, ICSOFT 2023.
- Swidan and Hermans, "A Framework for the Localization of Programming Languages",
  SPLASH-E 2023; Guo, CHI 2018.
