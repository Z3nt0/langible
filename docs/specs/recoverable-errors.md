# Recoverable errors

Status: implemented language contract, 2026-12-27. The creator approved the
recommended option of each decision, D1 to D10, before implementation.
`tests/recoverable_errors.rs` encodes the acceptance cases below. The cases for
`change` parameters are in `tests/ownership.rs`, with the
[ownership contract](ownership.md).

This contract extends the [functions and control-flow contract](functions-and-control-flow.md)
and depends on [named records](records.md). It is the second of three contracts for
[roadmap milestone 4](../roadmap.md#4-model-larger-programs-and-typed-errors). The
[worked example](modules.md#worked-example) handles a failure raised in another
file, and the [missing student example](../../examples/missing-student.ngbl) is its
single-file version.

## Problem

A Langible function must return a value of its result type or stop the program.
A search that finds nothing has to return a stand-in, such as position zero in the
[linear search example](../../examples/linear-search.ngbl), and each caller has to
know what the stand-in means. A caller that forgets carries on with a wrong value.

Langible already separates two outcomes for its own operations:

- Broken arithmetic, list positions, and dictionary updates stop the program with
  a line and column.
- `lookup key in scores otherwise 0` makes the program say what happens when a key
  is missing.

Functions written in Langible can do the first but not the second. This contract
adds the second.

## Evidence

No study compares error-handling wordings with Langible's readers, so the wording
below is a hypothesis for a later [reader session](../development/reader-session.md).

- `otherwise` already introduces what to use when a lookup finds nothing.
- Rust separates recoverable errors, such as a missing file, from unrecoverable
  ones, such as reading past the end of a list, and stops for the second kind.
  Langible's runtime errors already match the second kind.
- Swift marks each call that can fail with `try`, so the places where a function
  can stop early are visible in its text.

## Proposal

```text
record MissingName
    name: Text
end record

function score_for(name: Text, scores: Dictionary of Text to Integer) returns Integer or fails with MissingName
    if not (scores has key name)
        fail with MissingName(name: name)
    end if
    return lookup name in scores otherwise 0
end function

function total_of(first_name: Text, second_name: Text, scores: Dictionary of Text to Integer) returns Integer or fails with MissingName
    let first_score = try score_for(first_name, scores) otherwise fail
    let second_score = try score_for(second_name, scores) otherwise fail
    return first_score + second_score
end function

let scores = dictionary "Ana" to 91, "Ben" to 78 end

show try score_for("Zed", scores) otherwise 0

try total_of("Ana", "Zed", scores) as total
    show total
otherwise as problem
    show "No score for this name"
    show name of problem
end try
```

This prints `0`, `No score for this name`, and `Zed` on separate lines.

| Form | Meaning |
| --- | --- |
| `returns Type or fails with Record` | This function returns a `Type`, or fails and describes why |
| `fail with expression` | Leave the function with a failure |
| `try call otherwise fallback` | Use the result, or the fallback if the call fails |
| `try call otherwise fail` | Use the result, or pass the same failure to the caller |
| `try call as value` ... `otherwise as problem` ... `end try` | Run one block on success and the other on failure |

The sentence forms are `Fail with expression.` and this block:

```text
Try score_for("Zed", scores) as score:
    Show score.
Otherwise as problem:
    Show name of problem.
End.
```

## Rules

### Declaring and failing

- `or fails with` follows the result type and names one record. A function without
  it cannot fail.
- `fail with expression` evaluates a value of the declared record type, then leaves
  the function at once, including from inside loops and nested blocks.
- `fail` ends a path as `return` does, so a function can finish with either one.
  When a function that declares a failure may finish without either, the message
  names both: `every path must end with 'return' or 'fail with'`. Functions
  without `or fails with` keep the message that names only `return`.
- A function can declare a failure it never raises.

### Calling

- Every call to a function that can fail is written after `try`, under D4. Each
  `try` covers the one call that follows it. A call that can fail inside that
  call's arguments needs its own `try`.
- `try` before a call that cannot fail is a check error.
- `try` calls a function by name. It does not accept other expressions, including
  the making of a record.
- A `try` expression and its call use one level of the
  [nesting limits](functions-and-control-flow.md#nesting-limits) together. The
  arguments and the fallback are one level deeper.

### `try` in an expression

- `otherwise` is required. A fallback has the function's result type and is
  evaluated only on failure.
- The fallback groups as in `lookup`: put a compound fallback in parentheses.
  `try f(1) otherwise 0 + 1` adds one to the result.
- `otherwise fail` ends the current function with the same failure. Both functions
  must declare the same record. To fail with a different record, use a `try` block
  and `fail with`.
- A `try` expression can be used wherever an expression can, including pipeline
  stages.

### `try` blocks

- A statement that starts with `try` is a block. The call is evaluated once, then
  exactly one branch runs.
- `as score` names the result in the first branch only. `as problem` names the
  failure in the second branch only. Both behave as `let`, and the usual scope and
  shadowing rules apply.
- `otherwise` is required. Write it without `as problem` when the details are not
  needed.
- `otherwise` handles only the call in the `try` line. A failure raised inside
  either branch leaves the enclosing function, as it would outside the block.
- A `try` block closes with `end try` or bare `end`, or with `End.` in the sentence
  form. It uses one level of the
  [nesting budget](functions-and-control-flow.md#nesting-limits). A path ends when
  both branches end it.

### At top level

- Top-level statements can use `fail with` and `otherwise fail`, with any record.
  Either one stops the program, under D8.
- The program writes a line such as this to standard error, exits with code one,
  and keeps output already shown:

```text
runtime error at 14:6: unhandled failure: MissingName(name: "Zed")
```

- The position is the `try` whose failure was passed on, or the `fail`. The
  failure is written as `show` would display it.

### Runtime errors stay separate

- Integer overflow, division by zero, list positions out of range, empty-list
  reads and removals, dictionary update errors, negative counts, and the 128-call
  limit still stop the program. `try` does not handle them, under D9.
- That holds inside a function that declares a failure, and while evaluating the
  arguments of a `try` call.
- A failed `read` under the [external inputs contract](external-inputs.md) also
  stops the program. See [future input failures](#future-input-failures).
- A program that needs to recover checks first, then fails explicitly, as
  `score_for` does with `has key`.

### Values changed before a failure

The [ownership contract](ownership.md#look-and-change) lets a function change its
caller's value through a `change` parameter. Without one, a function that fails
cannot have changed anything its caller can see.

- A failure undoes nothing. The caller's value keeps every change made through
  `change` before the failure. This holds for a fallback, `otherwise fail`, and a
  `try` block.
- `set total to try ... otherwise fail` does not replace `total` when the call
  fails. Changes the call made through `change` stay.
- A function that must leave a value alone when it fails checks first, and changes
  the value only after the last point where it can fail.

```text
record TooMany
    limit: Integer
end record

function admit(change visitors: List of Text, name: Text) returns Integer or fails with TooMany
    set visitors to visitors adding name
    if length of visitors > 2
        fail with TooMany(limit: 2)
    end if
    return length of visitors
end function

var visitors = ["Ana", "Ben"]
try admit(change visitors, "Cai") as total
    show total
otherwise
    show visitors
end try
```

This prints `["Ana", "Ben", "Cai"]`.

### Names

`try`, `fail`, `fails`, `with`, `as`, and `otherwise` stay contextual. In an
expression, `try` starts this form only when a call follows it. A function named
`try` still works as `try(1)`. Words that can already follow a value, such as `is`,
`in`, `as`, `of`, and `adding`, keep today's meaning, so `try is (3)` still compares
a binding named `try`, and `try of (entry)` still reads a field with that name. At
the start of a statement, `try` always starts a block. After `otherwise` in a `try` expression, `fail` passes the
failure on unless `(` follows it. Write `(fail)` for a binding with that name.

## Decisions

Each decision lists the approved option first, in bold. The other options are
kept as the alternatives considered.

### D1. What a failure carries

1. **A record.** Its name says what went wrong and its fields carry the details.
   Langible cannot join text yet, so a message alone could not name the missing
   student.
2. Text only: `fail with "no such student"`. Needs no records, but a caller can
   only show it, and details are lost.
3. Text or a record. Convenient in small programs, but callers meet two kinds of
   `problem`.

### D2. Declaring that a function can fail

1. **`returns Student or fails with MissingStudent`.** The signature states both
   outcomes, as it already states every input.
2. Infer it from the body. Less to write, but a reader must read the body, and an
   edit deep inside a function can change what callers must handle.
3. `returns Student or MissingStudent`, one result that holds either. This needs
   general variants, and does not say which outcome is the failure.

### D3. Raising a failure

1. **`fail with MissingStudent(name: wanted)`.** Uses the same words as the
   signature.
2. `return MissingStudent(name: wanted)`. No new statement, but a failure then
   looks like an ordinary result.

### D4. Marking calls that can fail

1. **Require `try` on every such call.** A reader can see each place where a
   function might stop early. A forgotten failure is a check error.
2. Let unmarked calls pass the failure on. Shorter, but the early exit is
   invisible.
3. Let unmarked calls stop the program on failure. Simple to write, but it hides
   the case this contract is meant to show.

### D5. Handling a failure

1. **Both `try call otherwise fallback` and a `try` block.** The first repeats the
   `lookup` pattern. The second is needed to read the failure's fields.
2. Only the block. One form to learn, but supplying a default takes five lines and
   a `var`.
3. Reuse `if`: `if score_for("Zed", scores) succeeds as score`. Adds no block, but
   `else if` would then mix conditions with failures.

The functions contract rejected `otherwise` as a spelling of `else`. Here it keeps
its `lookup` meaning, which is what to do when there is no value.

### D6. Passing a failure on

1. **`otherwise fail`.** Reads as a sentence, and the word `fail` marks every early
   exit.
2. A bare `try call`. Shorter, but nothing says that a failure leaves the function.
3. Only a `try` block with `fail with problem`. Adds no form, but passing on is
   common and would take five lines each time.

### D7. Failure types per function

1. **One record.** Every handler knows which fields `problem` has. A function that
   calls others with different failures converts them to its own record.
2. Several: `or fails with MissingStudent or BadScore`. Avoids converting, but a
   handler then needs a way to tell them apart, which is a general variant.

A record with a `reason: Text` field covers functions that fail in several ways.

### D8. Failures nobody handles

1. **Allow `fail with` and `otherwise fail` at top level, and stop the program with
   the existing runtime error format.** A small program can stop clearly without
   handling every case.
2. Require every failure to be handled at top level. No unhandled failures exist,
   but short programs need handlers that only show a message, and they would still
   exit with code zero.

The reported position is where the failure left the program, not where it was
raised. Reporting both could be added later.

### D9. Runtime errors

1. **Keep them unrecoverable.** They mean the program broke a rule it could have
   checked. Existing output, positions, and exit codes stay the same.
2. Let `try` handle them too. Then any expression could fail, `try` would no longer
   mark specific calls, and a handler could hide a mistake in the program.

### D10. General variants

1. **Out of scope.** One record per function covers the worked example and the
   failure descriptions that input errors will need. General variants also need a
   way to test which one a value is, and a check that every case is covered.
   Draft them when a program needs one value that can take several shapes.
2. Add variants now and build failures on them. More general, but it would be the
   largest addition so far, with no example that needs it.

### Clarification: values changed before a failure

This is a clarification, not a new decision. The first draft did not say what
happens to values changed through `change` when a function fails. The
[ownership contract](ownership.md#clarification-values-changed-before-a-failure)
already assumed that the changes stay, and the
[rule above](#values-changed-before-a-failure) now says so.

## Acceptance cases

Cases in this section follow these declarations, and start at line 10:

```text
record TooLow
    score: Integer
end record
function checked(score: Integer) returns Integer or fails with TooLow
    if score < 0
        fail with TooLow(score: score)
    end if
    return score
end function
```

Diagnostics omit the leading file path. A `/` separates lines of a program or
its output.

### Accepted programs

| Program | Expected output |
| --- | --- |
| `show try checked(5) otherwise 0` | `5` |
| `show try checked(-5) otherwise 0` | `0` |
| `show try checked(-5) otherwise 0 + 1` | `1` |
| `show try checked(5) otherwise quotient(1, 0)` | `5` |
| `show try checked(try checked(-1) otherwise 7) otherwise 0` | `7` |
| `try checked(5) as value` / `show value` / `otherwise` / `show "low"` / `end try` | `5` |
| `try checked(-5) as value` / `show value` / `otherwise as problem` / `show score of problem` / `end` | `-5` |
| `Try checked(-5) as value:` / `Show value.` / `Otherwise as problem:` / `Show problem.` / `End.` | `TooLow(score: -5)` |
| `show from n in [3, -4]` / `transform each try checked(n) otherwise 0` / `end` | `[3, 0]` |

These programs also run as described:

- `otherwise fail` in a function that declares `TooLow` passes the failure to a
  caller, whose `problem` has the original fields.
- A function whose last statement is `fail`, or a `try` block in which both
  branches return, needs no further `return`.
- `fail` inside `while`, `repeat`, and `for each` leaves the function.
- A `fail` in the first branch of a `try` block in a function is not handled by
  that block's `otherwise`.
- Bindings named `fail`, `fails`, `with`, `otherwise`, and `try`, a function named
  `try`, `show try is (3)` with a binding named `try`, and every existing example
  keep their behavior.

### Runtime errors

| Program | Expected standard error, with exit code one |
| --- | --- |
| `show try checked(-5) otherwise fail` | `runtime error at 10:6: unhandled failure: TooLow(score: -5)` |
| `fail with TooLow(score: 1)` | `runtime error at 10:1: unhandled failure: TooLow(score: 1)` |
| `show try checked(quotient(1, 0)) otherwise 0` | `runtime error at 10:18: division by zero` |
| `show try checked(-5) otherwise quotient(1, 0)` | `runtime error at 10:32: division by zero` |

### Check errors

| Program | Expected diagnostic |
| --- | --- |
| `show checked(5)` | `10:6: error: 'checked' can fail; write 'try checked(...) otherwise ...' or use a 'try' block` |
| `show try checked(5)` | `10:20: error: expected 'otherwise' after the 'try' call; give a fallback or write 'otherwise fail'` |
| `show try checked(5) otherwise "none"` | `10:31: error: expected integer, found text` |
| `show try quotient(1, 0) otherwise 0` | `10:6: error: 'quotient' does not declare 'or fails with', so 'try' has nothing to handle` |
| `try checked(5)` / `show 1` / `end try` | `10:15: error: expected 'as' and a name after the 'try' call` |
| `try checked(5) as value` / `show value` / `end try` | `12:1: error: expected 'otherwise' before 'end'; a 'try' block must say what happens on failure` |
| `try checked(5) as value` / `show value` / `otherwise` / `show value` / `end try` | `13:6: error: unknown name 'value'` |
| `fail with 5` | `10:11: error: expected a record, found integer` |
| `function f() returns Integer` / `fail with TooLow(score: 1)` / `end function` | `11:1: error: 'f' does not declare a failure; add 'or fails with TooLow' after its result type` |
| `function f() returns Integer` / `return try checked(1) otherwise fail` / `end function` | `11:33: error: 'f' does not declare a failure; add 'or fails with TooLow' after its result type` |
| `function f() returns Integer or fails with Text` / `return 1` / `end function` | `10:44: error: expected a record name after 'fails with'` |
| `function f() returns Integer or TooLow` / `return 1` / `end function` | `10:33: error: expected 'fails with' and a record name after 'or'` |
| `fail TooLow(score: 1)` | `10:6: error: expected 'with' and a record after 'fail'` |
| `function f() returns Integer or fails with TooLow` / `while true` / `fail with TooLow(score: 1)` / `end while` / `end function` | `10:10: error: function 'f' may finish without returning a value; every path must end with 'return' or 'fail with'` |
| `try 5 as value` | `10:5: error: expected a function call after 'try'` |
| `show try TooLow(score: 1) otherwise 0` | `10:10: error: expected a function call after 'try'` |
| `try checked(5) as value` / `otherwise 0` / `end try` | `11:11: error: expected 'as' and a name, or a newline, after 'otherwise'` |
| `Try checked(5) as value:` / `Show value.` / `End.` | `12:1: error: expected 'Otherwise' before 'End'; a 'Try' block must say what happens on failure` |
| `otherwise` | `10:1: error: unexpected 'otherwise'; it must follow the first part of a 'try' block` |
| `Otherwise:` | `10:1: error: unexpected 'Otherwise'; it must follow the first part of a 'Try' block` |
| `try checked(5) as value` / `show value` / `otherwise` / `end if` | `13:1: error: this 'end if' closes a 'try' opened at 10:1` |

These two cases replace the shared declarations with a complete program:

```text
record TooLow
    score: Integer
end record
record Refused
    reason: Text
end record
function low() returns Integer or fails with TooLow
    fail with Refused(reason: "closed")
end function
```

This reports `8:15: error: expected TooLow, found Refused`. Changing line 8 to
`fail with TooLow(score: 1)` and adding these lines:

```text
function report() returns Integer or fails with Refused
    return try low() otherwise fail
end function
```

reports `11:32: error: 'low' fails with TooLow, but 'report' fails with Refused; use a 'try' block to change the failure`.

## Migration

No existing program changes meaning, because each new form is a syntax error
today. The error for a line that starts with no known statement lists `try` and
`fail` with the other statements. Runtime errors keep their text. The examples can keep their current
stand-in results; changing one to a recoverable error is a separate edit.

## Implementation notes

- **Parser.** Adds the signature clause, the `fail` statement, the `try` block, and
  the `try` expression. The block parser already returns early on `else`, and needs
  a similar stop for `otherwise`.
- **Checker.** Records each signature's failure type, knows whether a call sits
  directly under `try`, and tracks whether the current function can fail. Return
  coverage counts `fail` as an ending, and a `try` block as a two-way branch.
- **Code generation.** Generated functions already return either a value or an
  error that carries a position. A function that can fail has a third outcome, and
  the two unsuccessful ones must stay distinct so that `try` cannot handle a
  runtime error. The analysis that finds updated bindings must look inside both
  branches of a `try` block.
- **Stack frames.** The parser's `statement`, `block`, `primary`, and `atom`, and
  the checker's and generator's recursive functions, run once per nesting level and
  must not grow. Put each new form in its own function, box large contents of new
  syntax-tree variants, and add `try` blocks to the 128-level nesting tests.

No performance claim is made. Measure the function-call workload in the
[performance baseline](../development/performance.md) before and after.

## Future: input failures

This note is not part of the approved rules. Under
[external inputs D7](external-inputs.md#d7-what-a-failure-does), a failed `read`
stops the program, and `try` does not handle it. A later contract could let a
program handle a failed `read` in these terms:

- The failure is one record, as [D7](#d7-failure-types-per-function) requires. Its
  fields could hold the reason, the path or argument position, the line number,
  and the rejected text.
- Handling is something a program asks for. A `read` without a handler keeps its
  current messages, not the `unhandled failure` form of
  [D8](#d8-failures-nobody-handles), so existing programs behave the same.
- The argument count is checked before the first statement, so no handler can
  cover it.

`read` is a statement, not a call, and `try` accepts only calls. That contract
would therefore need to choose the handler's wording, where the name being read is
visible, and the record's name and fields. The external inputs contract
[plans for this](external-inputs.md#later-migration) without choosing a syntax.

## Out of scope

General variants, several failure types per function, handling runtime errors,
cleanup that runs on both outcomes, retrying, listing the calls that led to a
failure, functions without a result, and failures as values stored in lists or
bindings before they are raised. A record used as a failure is still an ordinary
record.

## References

- *The Rust Programming Language*, chapter 9, "Error Handling": recoverable and
  unrecoverable errors. <https://doc.rust-lang.org/book/ch09-00-error-handling.html>
- *The Swift Programming Language*, "Error Handling": marking calls with `try`.
  <https://docs.swift.org/swift-book/documentation/the-swift-programming-language/errorhandling/>
