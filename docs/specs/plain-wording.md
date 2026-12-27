# Plain wording

Status: implemented language contract, 2026-12-26. The creator approved the
recommended option of each decision, D1 to D8, before the draft was written.
`tests/plain_wording.rs` encodes the acceptance cases below.

This contract extends the [readability revisions](readability-revisions.md). It
acts on two of that contract's further candidates, `is` for equality and
`repeat N times`, using a new literature review of how people without
programming experience read and write program wording. It also records which
current wordings the evidence does not justify changing yet, and turns them into
questions for the [reader session](../development/reader-session.md).

## Evidence

The review covered keyword studies, English-like languages, tools that
nontechnical people already use, collection wording, function wording, and error
messages. Each finding below was checked against its source.

- **Equality.** In a code-writing task, 1 of 48 novices used `==` correctly,
  against 67% for a single `=`. Non-programmers rated `x is y` above `x == y`, and
  rated `unequal` and `not=` above `!=`. Apple Shortcuts writes conditions as
  `is` and `is not`. Students writing SQL reached for `IS NOT` because `is`
  states equality in English. (Stefik and Siebert 2013; Miedema et al. 2021.)
- **Loops.** Non-programmers rated `repeat` the most intuitive loop word, and
  `while`, `for`, and `foreach` among the least, in a US study and a Finnish
  replication. Novices used Quorum's `repeat N times` correctly far more often
  than Ruby's `for`. Apple Shortcuts calls its counted loop `Repeat N Times`.
  (Stefik and Siebert 2013; Lappi et al. 2023.)
- **`while` misreading.** Novices can read `while` as a watcher that reacts the
  moment its condition changes. Bonar (1982) reports 31% of one introductory
  course held this view. No study shows that another word fixes it.
- **Kept wordings.** `if`, `return`, `returns`, `function`, `Text`, and `Integer`
  were rated about as intuitive as the alternatives for non-programmers. One-based
  positions and `first item` or `last item` match MIT App Inventor and Apple
  Shortcuts. A fallback written at the lookup matches App Inventor and Excel's
  `XLOOKUP`.
- **Messages.** Students rated messages with less jargon and complete sentences
  as easier to understand, and some misread `expected X but found Y` messages by
  tying the expected part to code on screen. Gains in repair from rewritten
  messages have been weak unless the whole message format changes.
  (Denny et al. 2021; Marceau et al. 2011; Santos and Becker 2024.)

These are mostly ratings and writing tasks with students, not reading tests with
Langible's readers. The reader session checks the changes below.

## Proposal

```text
let target = "Mill"
for each place in ["Harbor", "Mill"]
    if place is target
        show "found"
    else if place is not "Harbor"
        show "other"
    end if
end for

var lines = 0
repeat 3 times
    set lines to lines + 1
end repeat
show lines
```

This prints `found`, then `3`.

| Form | Meaning |
| --- | --- |
| `a is b` | `true` when `a` and `b` are equal |
| `a is not b` | `true` when `a` and `b` differ |
| `a is equal to b`, `a is not equal to b` | Same as `is` and `is not` |
| `a is less than b`, `a is at most b` | Same as `<` and `<=` |
| `a is greater than b`, `a is at least b` | Same as `>` and `>=` |
| `repeat count times` ... `end repeat` | Run the body `count` times |
| `Repeat count times:` ... `End.` | Sentence form of the same loop |

## Rules

- `is` and `is not` compare two integers, two text values, or two Booleans. Both
  sides must have the same type. Comparing different types, or comparing lists
  or dictionaries, is a check error that names both types.
- Text compares by its exact characters. `"Ana" is "ana"` is `false`.
- `==` and `!=` are check errors whose messages name `is` and `is not`.
- `<`, `<=`, `>`, `>=`, and their word forms still compare integers only.
- All comparisons share one precedence, below arithmetic. A comparison cannot
  be the direct operand of another comparison: `a is b is c` and `1 < 2 is true`
  are check errors that ask for parentheses. `(a is b) is c` is accepted.
- The existing grouping rule applies: `not a is b` needs parentheses.
- `is`, `equal`, `greater`, `than`, `least`, `repeat`, and `times` stay
  contextual. A word after a complete operand is read as a comparison only when
  it is `is`. Bindings and functions with these names keep working.
- `not` stays reserved, as the
  [functions contract](functions-and-control-flow.md#boolean-expressions)
  requires. It cannot name a binding or function.
- `repeat count times` evaluates `count` once, before the first round. `count`
  must be an `Integer`. Zero runs no rounds. A negative count is a
  source-positioned runtime error at the count, matching `take`.
- `repeat` has no loop counter. The body follows the existing block rules for
  scope, `set`, `return`, and nesting, and closes with `end repeat`, bare `end`,
  or, in the sentence form, `End.`.

Specification correction, 2026-12-27: these rules first listed `not` among the
contextual words. The functions contract had already reserved it, and the
compiler rejects it as a name, so only this text was wrong. No program changes
meaning.

## Decisions

Each decision lists the approved option first, in bold. The other options are
kept as the alternatives considered.

### D1. Equality wording

1. **`is` and `is not` replace `==` and `!=`, which become check errors naming
   the replacement.** One spelling per meaning, as with `quotient` and
   `remainder` in the readability revisions.
2. Accept both spellings. No migration, but two spellings for one meaning, which
   AppleScript's designer reported confused more than it helped.
3. Keep `==` and `!=`.

### D2. What `is` compares

1. **Integers, text, and Booleans, with both sides of one type.** Readers will
   write `place is "Mill"` and `passed is true`, and text keys already compare
   by value inside dictionaries.
2. Integers only, as today.

### D3. Word comparisons

1. **Complete the set with `is greater than`, `is at least`, and
   `is not equal to`.** `is equal to`, `is less than`, and `is at most` already
   exist, so a reader who learns one form can predict the others.
2. Leave the set as it is.

### D4. Counted loop

1. **`repeat count times`, where a negative count is a runtime error.** This
   matches `take` and catches a count computed wrongly.
2. A negative count runs no rounds, as in Scratch. This hides a wrong count.
3. No counted loop. Counting stays a `while` loop with a counter binding.

### D5. `while`

1. **Keep `while`, and test the watcher misreading in the reader session.**
   The evidence shows the misreading but not a wording that avoids it, and
   renaming would change every loop in the examples.
2. Replace `while` with `repeat while`.

### D6. Sort wording

1. **Keep `sort ascending`.** Excel's `SORT` uses "ascending". Non-programmers
   rarely wrote the word, but that measures writing, not reading. The reader
   session asks what it means.
2. Replace it with `sort from lowest to highest`.

### D7. Error messages

1. **Rewrite messages in their own contract, after the reader session.** The
   evidence favors complete sentences and a source excerpt, and warns that small
   wording changes alone rarely help. That needs a format decision, not word
   swaps.
2. Rewrite the type mismatch and position messages now.

### D8. List update word order

1. **Keep `queue adding 4` and `queue removing first item`.** Scratch and Hedy put
   the verb first (`add 4 to queue`), but statement forms that change a binding
   without `set` were deferred by the [list updates contract](list-updates.md#d5-sentence-forms).
   The reader session asks how people read the current form.
2. Add verb-first statements now.

## Migration

Every `==` becomes `is` and every `!=` becomes `is not` in the tests, examples,
and documentation. Tests that asserted `==` behavior keep their cases in the new
spelling and gain check-error cases for the symbols. The functions test that
rejected `true is equal to false` is superseded by D2, because Booleans now
compare. It changes to reject comparing a Boolean with an integer. The numbers
test that rejected `1 < 2 < 3` still rejects it, but now expects the message
that asks for parentheses instead of a type error. These are specification
changes, not relaxations to hide an implementation failure.

## Implementation

The parser reads `is` after a complete operand as a comparison, trying the
word phrases first, then `is not`, then bare `is`. It rejects `==` and `!=`
where it would have read them, and rejects a comparison whose left operand is
an ungrouped comparison. The checker compares types for `is` and `is not`
without the integer requirement of the ordering comparisons. Generated Rust
uses `==` and `!=` on the underlying values, and `repeat` becomes a loop over a
range fixed before the first round.

## Acceptance cases

| Case | Expected outcome |
| --- | --- |
| `show 3 is 3`, `show 3 is not 3` | `true`, `false` |
| `show "Ana" is "Ana"`, `show "Ana" is "ana"` | `true`, `false` |
| `show true is not false` | `true` |
| `show 2 is equal to 2`, `show 2 is not equal to 3` | `true`, `true` |
| `show 5 is greater than 4`, `show 4 is at least 4`, `show 3 is at least 4` | `true`, `true`, `false` |
| `if place is target` with text bindings | Branch taken when equal |
| `show 3 == 3`, `show 3 != 3` | Check error naming `is` or `is not` |
| `show 1 is "one"`, `show true is 1` | Check error naming both types |
| `show [1] is [1]` | Check error |
| `show "a" is less than "b"` | Check error |
| `show 1 is 1 is true`, `show 1 < 2 is true` | Check error asking for parentheses |
| `show (1 is 1) is true` | `true` |
| `show not 1 is 2` | Check error asking for parentheses |
| `repeat 3 times` adding one to a counter | `3` |
| `repeat 0 times` | Body never runs |
| `repeat count times` where the body changes `count` | Rounds fixed by the first value |
| `repeat -1 times` | Runtime error at the count |
| `repeat "3" times` | Check error at the count |
| Nested `repeat` blocks | Rounds multiply |
| `Repeat 2 times:` ... `End.` | Sentence form runs twice |
| `return` inside `repeat` in a function | Returns from the function |
| `repeat 2 times` closed by `end while` | Check error naming the mismatch |
| Bindings named `is`, `repeat`, `times`, and `equal` | Existing programs still work |

## Out of scope

Comparing lists or dictionaries, ordering text, case-insensitive text matching,
`repeat until`, a loop counter for `repeat`, renaming `while`, `for each`, or
`sort ascending`, rewriting diagnostics, verb-first list statements, and
keyword localization.

## References

- Stefik and Siebert, "An Empirical Investigation into Programming Language
  Syntax", ACM TOCE 13(4), 2013.
- Lappi, Tirronen, and Itkonen, "A replication study on the intuitiveness of
  programming language syntax", Software Quality Journal 31, 2023.
- Bonar, "Natural Problem Solving Strategies and Programming Language
  Constructs", Proceedings of the Cognitive Science Society, 1982.
- Miedema, Aivaloglou, and Fletcher, "Identifying SQL Misconceptions of
  Novices", ICER 2021.
- Pane, Ratanamahatana, and Myers, "Studying the language and structure in
  non-programmers' solutions to programming problems", IJHCS 54, 2001.
- Cook, "AppleScript", HOPL III, 2007.
- Denny et al., "On Designing Programming Error Messages for Novices", CHI 2021.
- Marceau, Fisler, and Krishnamurthi, "Mind Your Language", Onward! 2011.
- Santos and Becker, "Not the Silver Bullet", UKICER 2024.
- Apple Shortcuts User Guide; MIT App Inventor block reference; Microsoft Excel
  function reference.
