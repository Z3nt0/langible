# Langible language reference

Version **0.1.0** · 2026-12-27

This reference describes the language accepted by the 0.1.0 compiler. The
[selected syntax direction](../specs/language-syntax.md) records the design
baseline and remaining proposals.

## Lexical structure

- Use the lowercase `.ngbl` extension and UTF-8. Use LF line endings in source
  files. The compiler also accepts CRLF, one leading UTF-8 BOM, and a final line
  without a newline. A carriage return outside a literal must be followed by LF.
- Statements end at a newline or at the end of the file. Blank lines are
  allowed. Spaces and tabs outside literals separate tokens or indent lines.
  Indentation has no effect on scope. A list literal, call, parenthesized
  expression, or expression block can span lines where its syntax permits.
  There is no general line continuation or comment syntax.
- Names match `[A-Za-z_][A-Za-z0-9_]*` and are case-sensitive. Keywords and type
  names are also case-sensitive. Compact statements use lowercase keywords.
  Sentence forms use the exact capitalization shown below.
- The reserved names are `let`, `var`, `set`, `to`, `show`, `end`, `true`,
  `false`, `not`, `and`, `or`, `quotient`, and `remainder`. Other words are
  contextual. For example, `is`, `repeat`, `times`, `from`, `take`, `lookup`,
  `first`, `item`, `List`, and `empty` are available as names. The parser
  recognizes their special meanings in the corresponding forms.
- A text literal is double-quoted Unicode text. Escape a quote with `\"`, a
  backslash with `\\`, LF with `\n`, CR with `\r`, and a tab with `\t`. Raw
  CR, LF, and control characters are rejected inside literals. These are the
  five supported escapes.
- Integer literals use ASCII decimal digits. Leading zeros are allowed. Unary
  `-` supplies a negative sign, including the minimum value when followed by
  the digits `9223372036854775808`. The signed range is `-9223372036854775808`
  through `9223372036854775807`. Out-of-range literals, fractions, exponents,
  and other bases are check errors.

[First compiler](../specs/first-compiler.md),
[numbers and collections](../specs/numbers-and-collections.md),
[functions and control flow](../specs/functions-and-control-flow.md), and
[readability revisions](../specs/readability-revisions.md).

## Types

| Type spelling | Values |
| --- | --- |
| `Integer` | Checked signed 64-bit integers |
| `Text` | Immutable Unicode text |
| `Boolean` | `true` and `false` |
| `List of Integer`, `List of Text` | Ordered sequences of one element type |
| `Dictionary of K to V` | Ordered entries with one key type `K` and one value type `V` |

Dictionary keys are `Text` or `Integer`. Dictionary values can have any scalar
or list type in the table. Nested dictionaries, nested lists, Boolean lists,
and null values are unsupported. There are no implicit conversions or truthy
values. Function parameters and results require explicit types. Bindings infer
their types from their initializers.

[Functions and control flow](../specs/functions-and-control-flow.md#type-spelling-and-annotations),
[dictionaries](../specs/dictionaries.md#type-spelling), and
[text lists](../specs/text-lists.md#rules).

## Bindings and `set`

| Compact form | Sentence form | Effect |
| --- | --- | --- |
| `let name = expression` | `Let name be expression.` | Declare a fixed binding |
| `var name = expression` | `Let name start at expression.` | Declare a changeable binding |
| `set name to expression` | `Set name to expression.` | Replace the value of an existing changeable binding |

An initializer is evaluated before its binding is available. `set` evaluates the
new value using the current bindings and must preserve the target's type. A bare
assignment such as `name = expression` is a check error.

A name can be declared once per scope and cannot shadow a visible binding or
any function name. Function bodies, loop bodies, and individual branches have
lexical scopes. Sibling blocks can reuse a name. Local bindings are recreated
each time a loop body runs and go out of scope when the body ends. Parameters
and loop names are fixed. A block can update an enclosing `var` it can see.

Lists and dictionaries have value semantics. Binding a collection, passing it
to a function, or returning it preserves the value at that point. Updating one
binding does not change a separate binding initialized from that value.

[Selected declarations and updates](../specs/language-syntax.md#selected-declarations-and-updates)
and [scopes and values](../specs/functions-and-control-flow.md#scopes-and-values).

## Expressions and precedence

Parentheses group expressions. Ordinary binary operators at the same level
associate left to right. The levels below run from strongest to weakest.

| Level | Forms |
| --- | --- |
| Primary | Literals, names, calls, parenthesized expressions, list reads, dictionary lookup, pipelines |
| Unary arithmetic | `-` |
| Multiplication | `*` |
| Addition and subtraction | `+`, `-` |
| Comparison and membership | `is`, `is not`, their longer forms, `<`, `<=`, `>`, `>=`, `has key` |
| Boolean negation | `not` |
| Boolean conjunction | `and` |
| Boolean disjunction | `or` |
| Collection updates | `adding`, `changing`, `removing` |

Arithmetic takes integers and evaluates operands left to right. Use
`quotient(a, b)` for division rounded toward zero and `remainder(a, b)` for the
remainder, whose sign follows `a` when nonzero. Each takes exactly two integer
arguments. `/` and `%` are check errors. Integer arithmetic is checked,
including negation of the minimum integer and `quotient` or `remainder` with
that value and `-1`. [Readability revisions](../specs/readability-revisions.md#r1-integer-division).

| Comparison | Equivalent spelling |
| --- | --- |
| `a is b` | `a is equal to b` |
| `a is not b` | `a is not equal to b` |
| `a < b` | `a is less than b` |
| `a <= b` | `a is at most b` |
| `a > b` | `a is greater than b` |
| `a >= b` | `a is at least b` |

All comparisons produce a Boolean. Equality and inequality take two values of
the same scalar type. Text compares by exact characters, including case.
Ordering takes integers only. `==` and `!=` are check errors. Comparisons
cannot chain without grouping. For example, `(1 < 2) is true` compares two
Booleans. [Plain wording](../specs/plain-wording.md#rules).

```ngbl fails
show 1 < 2 is true
```

`not`, `and`, and `or` take Boolean operands. Use parentheses when mixing
`and` with `or` and when applying `not` directly to a comparison or membership
test. `and` evaluates its right operand only when the left is true. `or`
evaluates its right operand only when the left is false. Skipped operands still
undergo name and type checking. [Boolean grouping](../specs/readability-revisions.md#r2-boolean-grouping).

## Statements and blocks

| Compact header | Sentence header | Behavior |
| --- | --- | --- |
| `if condition`, `else if condition`, `else` | `If condition:`, `Else if condition:`, `Else:` | Test Boolean conditions in written order and run the first true branch, or the final `else` if present |
| `while condition` | `While condition:` | Test the Boolean condition before each round, with zero rounds if it starts false |
| `repeat count times` | `Repeat count times:` | Evaluate the integer count once and run that many rounds |
| `for each item in list` | | Evaluate the list once and visit its snapshot in order, including duplicates |
| `for each key, value in dictionary` | | Evaluate the dictionary once and visit its snapshot in insertion order |

Each block header is followed by a newline. Compact blocks close with bare
`end` or their matching label, such as `end if`, `end while`, `end repeat`,
`end for`, `end function`, `end from`, or `end dictionary`. Sentence blocks
close with `End.`. Each closing closes the innermost block and follows its
opener's style. `else if` is on one line and shares a closing with the opening
`if`. An `if` on the line after `else` opens a separate nested block. The
parser caps block nesting and expression nesting at 128 levels. Enclosing
blocks consume part of the parser's expression recursion budget.

Branches after the first matching condition are skipped. Changes to a loop's
source binding leave its `for each` snapshot intact. An empty collection causes
zero iterations. `repeat 0 times` also runs no rounds. A negative count is a
runtime error. `repeat` introduces no counter, and `while` has no iteration
limit. There are no `break` or `continue` statements.

[Functions and control flow](../specs/functions-and-control-flow.md) and
[counted loops](../specs/plain-wording.md#d4-counted-loop).

## Functions and recursion

Declare functions at top level with `function name(parameters) returns Type`
and close with `end function` or `end`. The sentence header is
`Function name(parameters) returns Type:`, closed by `End.`. Each parameter
uses `name: Type`. A signature can take zero parameters or a comma-separated
list. Call with `name(arguments)` in an expression and supply exactly the
declared number and types of arguments. Arguments evaluate left to right.

A function can read its parameters and local bindings, update local `var`
bindings, and call other functions. It cannot capture top-level bindings,
print with `show`, or declare another function. Each function name has one
signature, which is available throughout the program, including before the
declaration.

`return expression` or `Return expression.` exits the whole function and
must supply its declared result type. Every path needs a result. For the
coverage check, a `return` closes a path, and so does an `if` with a final
`else` when all branches return. A return found only inside a loop does not
establish coverage. Unreachable source is still checked. Top-level `return`
and stand-alone function calls are check errors.

Direct and mutual recursion are supported. Up to 128 Langible calls may be
active at once. A deeper call fails at the attempted call after evaluating its
arguments. Returning releases a call level. [Value functions](../specs/functions-and-control-flow.md#value-functions).

```ngbl
Function total(rounds: Integer) returns Integer:
    Let count start at 0.
    Repeat rounds times:
        Set count to count + 1.
    End.
    If count is 0:
        Return 0.
    Else if count is at least 3:
        Return count + 1.
    Else:
        Return count.
    End.
End.
Show total(3).
```

```text
4
```

## Lists

Use a bracketed, comma-separated list of expressions to create a list. Items
are evaluated in order. A nonempty list takes its element type from its first
item. Every item must have that same type. Multiline lists and trailing commas
are allowed. `[]` and `empty List of Integer` create empty integer lists.
Use `empty List of Text` to create an empty text list.

| Form | Meaning |
| --- | --- |
| `length of list` | Return the number of items as an `Integer` |
| `item at position index in list` | Return the item at a one-based integer position |
| `first item in list`, `last item in list` | Return the item at the named end |
| `list adding value` | Return a list with a matching-type item appended |
| `list removing first item`, `list removing last item` | Return a list without the named end item |

The read forms take a list name, list literal, or parenthesized list expression.
Parenthesize a function call used as the list operand. Indexed reads evaluate
the index once, then the list once. An index outside `1` through the list's
length is a runtime error. A first or last read or removal on an empty list
also fails at runtime. Updates evaluate the source before the item to append.
Updates apply left to right after arithmetic and Boolean operators. Use `set`
to store the result in a changeable binding.

[List access](../specs/list-access.md), [list updates](../specs/list-updates.md),
and [text lists](../specs/text-lists.md).

```ngbl
var queue = empty List of Text
set queue to queue adding "Ana" adding "Ben"
let next = item at position 2 in queue
set queue to queue removing first item
show next
show length of queue
```

## Dictionaries

Use `dictionary key to value, key to value end` for inline entries, or place
one `key to value` per line after a line containing the opening `dictionary`.
`end dictionary` is also accepted in either form. Use
`empty Dictionary of K to V` for an empty dictionary. Entries evaluate in
written order, key before value. All keys share one supported key type and all
values share one supported value type. Repeated literal keys are check errors,
including equivalent spellings such as `1` and `01`. Computed collisions fail
at runtime at the duplicate key.

`lookup key in dictionary otherwise fallback` evaluates the key, then the
dictionary. It returns the stored value when present and evaluates the fallback
only on a miss. The fallback must typecheck as the dictionary's value type.
Group a compound fallback, as in `lookup key in scores otherwise (base + bonus)`.
In `lookup key in scores otherwise 0 + 1`, `+ 1` applies to the lookup result.
`dictionary has key key` evaluates the dictionary, then the key, and returns
a Boolean. Both forms require a key of the dictionary's key type.

| Update | Requirement | Result |
| --- | --- | --- |
| `d adding key as value` | Key absent | Append the new entry |
| `d changing key to value` | Key present | Replace the value at the same position |
| `d removing key` | Key present | Remove the entry and keep the remaining order |

Updates return a dictionary of the same type. They evaluate the source before
the key and any new value. The key and value must match the dictionary's
types. A violated presence requirement fails at runtime. Removing a key
and adding it again places it last. Parenthesize a dictionary literal's key
if it could be parsed as an update, such as
`dictionary (changing - 1) to 2 end`. [Dictionary contract](../specs/dictionaries.md).

```ngbl
let routes = dictionary
    "Harbor" to ["Market", "Mill"]
    "Mill" to empty List of Text
end dictionary
var labels = dictionary 1 to "first", 2 to "last" end
set labels to labels changing 1 to "start" removing 2 adding 3 as "end"
for each stop, neighbors in routes
    show stop
    show neighbors
end for
show lookup 3 in labels otherwise "unknown"
```

## Pipelines

`from item in expression` opens a pipeline expression over a `List of Integer`.
The source is evaluated once. Begin each stage on its own line and finish with
`end` or `end from`. A compact pipeline with zero stages produces a snapshot of
its input. Every stage completes eagerly before the next one starts.

| Stage | Effect |
| --- | --- |
| `keep where condition` | Check a Boolean for each current item and retain the matches in order |
| `transform each expression` | Produce one integer result per current item in order |
| `take count` | Evaluate the integer count once, even for empty input, and retain up to that many leading items |
| `sort ascending` | Sort the current integers in ascending order with a stable sort |

Stages preserve duplicate occurrences. Each `keep` or `transform` expression
can use the current item and outer bindings. A later stage sees any transformed
value. The item name cannot shadow an outer name and is unavailable in the
source expression, inside `take`, or after the pipeline. Stages take expressions,
so they cannot contain output, binding updates, or returns. `take 0` retains
nothing and still runs after any earlier stages. A negative count is a runtime
error. The result is a new integer list.

```ngbl
let adjusted = from score in [72, 91, 84, 84]
    keep where score >= 80
    transform each score + 5
    sort ascending
    take 2
end from
show adjusted
```

The sentence form `From names:` reads an existing integer list. Its name must
have at least one character before a final lowercase `s`. It takes one or more
`Keep names of at least threshold.` or `Add amount to each name.` stages.
`Keep` uses the source spelling. `Add` uses that spelling without its final
`s`. Thresholds and amounts evaluate for each current item. These spellings
introduce no visible item name. `Save as result.` followed by `End.` declares
a fixed binding for the result in the enclosing scope.
[Sentence pipelines](../specs/numbers-and-collections.md#sentence-syntax).

```ngbl
Let scores be [72, 91, 84].
From scores:
    Keep scores of at least 80.
    Add 5 to each score.
    Save as adjusted.
End.
Show adjusted.
```

```text
[96, 89]
```

## `show` output

`show expression` and `Show expression.` write the value followed by LF to
standard output. These statements are available at top level and in its
control-flow blocks. Each display uses the following format.

| Value | Format |
| --- | --- |
| Text | The text itself, including any characters represented by escapes |
| Integer | Decimal digits with a minus sign for negative values |
| Boolean | `true` or `false` |
| List | Brackets with comma-space separators, or `[]` when empty |
| Dictionary | Braces with comma-space separators and `key to value` entries in insertion order, or `{}` when empty |

Text items in lists and text fields in dictionaries use double quotes and
the five literal escapes. Dictionary values that are lists use the list format.
[Output syntax](../specs/language-syntax.md#selected-output),
[dictionary display](../specs/dictionaries.md#order-iteration-and-display), and
[text-list display](../specs/text-lists.md#d4-display).

```ngbl
show "Hello, 世界!"
show -7
show 1 is 1
show dictionary "names" to ["say \"hi\"", "a\tb"] end
show empty Dictionary of Integer to Boolean
```

```text
Hello, 世界!
-7
true
{"names" to ["say \"hi\"", "a\tb"]}
{}
```

## Runtime errors

A language runtime error stops execution, writes
`runtime error at <line>:<column>: <message>` to standard error, and exits with
status 1. Line and character column numbers start at 1. Earlier output may
already have been written. In the table, braces mark substituted values.

| Error condition | Exact message or template | Source position |
| --- | --- | --- |
| Integer overflow | `integer overflow` | Arithmetic operator or built-in name |
| Zero divisor in `quotient` or `remainder` | `division by zero` | Built-in name |
| Indexed read outside a list | `position {position} is out of range for a list of length {length}` | `item` |
| First read on an empty list | `cannot read the first item of an empty list` | `first` |
| Last read on an empty list | `cannot read the last item of an empty list` | `last` |
| First removal on an empty list | `cannot remove the first item of an empty list` | `removing` |
| Last removal on an empty list | `cannot remove the last item of an empty list` | `removing` |
| Duplicate computed dictionary key or add of a present key | `key {key} is already in the dictionary` | Duplicate key expression or `adding` |
| Change or removal of an absent dictionary key | `key {key} is not in the dictionary` | `changing` or `removing` |
| Negative pipeline count | `take count must not be negative` | `take` |
| Negative repeat count | `repeat count must not be negative` | Count expression |
| More than 128 active function calls | `function call depth exceeds 128` | Called function name |
| Output write failure | `could not write output` | Displayed expression |

Dictionary error messages format keys as in dictionary output, including
quotes and escapes for text keys.

## CLI commands

| Command | Behavior |
| --- | --- |
| `langible check source.ngbl` | Check the program without invoking `rustc` or executing it. Success is silent. |
| `langible build source.ngbl [-o output]` | Compile a native executable without running it. The default output replaces `.ngbl` with the platform's executable extension, or removes it if the platform has none. Existing paths are protected from overwrite. |
| `langible run source.ngbl` | Compile in temporary storage, execute, and propagate the program's exit status. |
| `langible --help` | Print command usage. |
| `langible --version` | Print `langible 0.1.0`. |

`build` and `run` require `rustc` on `PATH` and a native linker. `build`
publishes using a hard link on the output filesystem. The generated executable
can run without the source file, compiler, or installed Rust toolchain.

Successful commands exit 0. Source, I/O, toolchain, and cleanup errors exit 1.
Invalid arguments exit 2. Source diagnostics have the format
`<path>:<line>:<column>: error: <message>`.
[CLI contract](../specs/first-compiler.md#commands).

## Known discrepancies

- The plain-wording contract lists `not` as contextual. The parser reserves it
  under the Boolean rules and rejects it as a binding or function name.
  [Plain wording](../specs/plain-wording.md#rules),
  [Boolean expressions](../specs/functions-and-control-flow.md#boolean-expressions).
- The plain-wording contract calls for a parentheses diagnostic when
  comparisons chain, and the dictionary contract puts `has key` at comparison
  precedence. The parser gives that diagnostic for `d has key k is true`.
  For `1 is 1 has key k`, it checks the Boolean as a dictionary and reports
  `expected dictionary, found boolean` instead.
  [Plain wording](../specs/plain-wording.md#rules),
  [dictionary expression rules](../specs/dictionaries.md#expression-and-name-rules).
- The functions contract describes one shared 128-level nesting budget.
  The parser shares its recursion budget with enclosing blocks, and checks
  expression tree depth separately. For example, 120 nested `if` blocks around
  a flat sum of 20 terms pass `check`. Eight nested parentheses around one
  literal in the same position exceed the parser's recursion budget.
  [Nesting limits](../specs/functions-and-control-flow.md#nesting-limits).
