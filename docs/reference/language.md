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
  `first`, `item`, `record`, `of`, `try`, `fail`, `use`, `change`, `give`, `look`,
  `release`, `resource`, `List`, and `empty` are available as names. The parser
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
| A record name, such as `Student` | [Records](#records) made from that declaration |
| `List of Student` | Ordered sequences of one record type |

Dictionary keys are `Text` or `Integer`. Dictionary values can have any scalar,
list, or record type in the table. Nested dictionaries, nested lists, Boolean lists,
and null values are unsupported. There are no implicit conversions or truthy
values. Function parameters, results, and `read` declarations require explicit
types. `let` and `var` infer their types from their initializers.

[Functions and control flow](../specs/functions-and-control-flow.md#type-spelling-and-annotations),
[dictionaries](../specs/dictionaries.md#type-spelling),
[text lists](../specs/text-lists.md#rules), and
[records](../specs/records.md#values-and-types).

## Bindings and `set`

| Compact form | Sentence form | Effect |
| --- | --- | --- |
| `let name = expression` | `Let name be expression.` | Declare a fixed binding |
| `var name = expression` | `Let name start at expression.` | Declare a changeable binding |
| `read name from source as Type` | `Read name from source as Type.` | Declare a fixed binding from an external input at top level |
| `set name to expression` | `Set name to expression.` | Replace the value of an existing changeable binding |
| `set field of name to expression` | `Set field of name to expression.` | Replace one field of a record in an existing changeable binding |

An initializer is evaluated before its binding is available. `set` evaluates the
new value using the current bindings and must preserve the target's type. A bare
assignment such as `name = expression` is a check error.

A name can be declared once per scope and cannot shadow a visible binding or
any function or record name. Function bodies, loop bodies, and individual branches have
lexical scopes. Sibling blocks can reuse a name. Local bindings are recreated
each time a loop body runs and go out of scope when the body ends. Parameters
and loop names are fixed, except a parameter marked with
[`change`](#changing-a-callers-value). A block can update an enclosing `var` it can
see.

Lists, dictionaries, and records have value semantics. Binding one, passing it
to a function, or returning it preserves the value at that point. Updating one
binding does not change a separate binding initialized from that value. Only a call
that is given [`change name`](#changing-a-callers-value) can change a caller's value.
[Resource records](#resource-records) are not copied.

[Selected declarations and updates](../specs/language-syntax.md#selected-declarations-and-updates)
and [scopes and values](../specs/functions-and-control-flow.md#scopes-and-values).

## Reading arguments and files

`read` is allowed only outside blocks and functions. To change a value after
reading it, initialize a `var` with a copy.

```ngbl
Read roster_file from argument 1 as Text.
Read passing_score from argument 2 as Integer.
read scores from file roster_file as Dictionary of Text to Integer
for each name, score in scores
    if score >= passing_score
        show name
    end if
end for
```

`argument N` takes a positive integer literal. Position 1 is the first argument
after the program name. The highest position determines the exact number of
arguments required, or zero when there are no argument reads. `Text` preserves
spaces and accepts empty text. `Integer` allows an optional minus sign followed
by ASCII digits in the signed 64-bit range. Surrounding spaces and tabs are
ignored. A plus sign, fractions, and thousands separators are errors.

`file path` takes any `Text` expression. Relative paths start in the program's
working directory. The result is a `Dictionary of Text to Integer` in file order.
Use a UTF-8 file with an optional initial BOM, LF or CRLF endings, and one
entry such as `Ana, 72` per line. Blank lines are skipped. Spaces and tabs
around each field are ignored. Names must be nonempty and unique, with case
preserved. The number follows the same rules as an integer argument. Include
exactly one comma per entry and omit headers and double quotes.

See [external inputs](../specs/external-inputs.md) and the
[score report from a file](../../examples/score-report-from-file.ngbl).

## Expressions and precedence

Parentheses group expressions. Ordinary binary operators at the same level
associate left to right. The levels below run from strongest to weakest.

| Level | Forms |
| --- | --- |
| Primary | Literals, names, calls, parenthesized expressions, list reads, field reads, records, dictionary lookup, `try` with a fallback, pipelines |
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
| `try call as name`, `otherwise as name` | `Try call as name:`, `Otherwise as name:` | Run the first block with the result, or the second block with the [failure](#recoverable-errors) |

Each block header is followed by a newline. Compact blocks close with bare
`end` or their matching label, such as `end if`, `end while`, `end repeat`,
`end for`, `end function`, `end from`, `end dictionary`, `end record`, or `end try`. Sentence blocks
close with `End.`. Each closing closes the innermost block and follows its
opener's style. `else if` is on one line and shares a closing with the opening
`if`. An `if` on the line after `else` opens a separate nested block. Blocks
and the nested parts of expressions share a budget of 128 levels. A separate
limit caps the depth of each expression at 128, regardless of enclosing blocks.
[Nesting limits](../specs/functions-and-control-flow.md#nesting-limits).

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
`else` when all branches return. A [`fail`](#recoverable-errors) closes a path as a
`return` does, and so does a `try` block when both branches close it. A return found only inside a loop does not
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
Use `empty List of Text` to create an empty text list, and
`empty List of Student` for a list of `Student` records.

| Form | Meaning |
| --- | --- |
| `length of list` | Return the number of items as an `Integer` |
| `item at position index in list` | Return the item at a one-based integer position |
| `first item in list`, `last item in list` | Return the item at the named end |
| `list adding value` | Return a list with a matching-type item appended |
| `list removing first item`, `list removing last item` | Return a list without the named end item |

The read forms take a list name, list literal, parenthesized list expression, or
a [record field](#records) that holds a list, as in `length of marks of ana`.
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

## Records

A record groups named values. Declare it at top level with `record Name`, one
`field: Type` per line, and `end record` or `end`. The sentence header is
`Record Name:`, closed by `End.`. Field lines have no period in either form.
The declaration can come after code that uses the record.

A record name starts with a capital letter. It cannot be a built-in type name or
match another record, a function, or a binding. A record has at least one field,
and its field names are distinct. A field can share its name with a binding or
with a field of another record. A field holds an `Integer`, `Text`, `Boolean`,
`List of Integer`, or `List of Text`.

| Form | Meaning |
| --- | --- |
| `Name(field: value, field: value)` | Make a record |
| `field of record` | Read a field |
| `set field of name to value` | Change a field of a record held in a changeable binding |

Making a record gives every field exactly one labelled value. Fields can be
written in any order, and values evaluate in the order written. Line breaks are
allowed after `(`, after each comma, and before `)`.

After `of`, write a record name, a list read such as `first item in students`, or
a parenthesized expression. Parenthesize a call or a dictionary lookup. A field
read groups like `length of`, so `score of ana + 5` adds five to the score. When
its operand is a record, `length of` reads a field named `length`.

A field update evaluates the new value with the current values, then replaces
the field. The value must have the field's type. Only a field of a named binding
can be changed. To change a record in a list or dictionary, copy it into a `var`
first. Loop names and parameters without [`change`](#changing-a-callers-value) stay
fixed.

Two records have the same type only when they come from the same declaration.
`is` and `is not` do not compare records, and pipelines do not take lists of
records. A record cannot hold another record. [Record contract](../specs/records.md).

```ngbl
record Student
    name: Text
    score: Integer
end record

function raised(student: Student, amount: Integer) returns Student
    var copy = student
    set score of copy to score of student + amount
    return copy
end function

let ana = Student(name: "Ana", score: 91)
let students = [ana, Student(score: 72, name: "Ben")]
show raised(ana, 4)
show score of ana
for each student in students
    show name of student
end for
show score of last item in students
let roster = dictionary "Ana" to ana end
show name of (lookup "Zed" in roster otherwise ana)
```

```text
Student(name: "Ana", score: 95)
91
Ana
Ben
72
Ana
```

```ngbl fails
record Student
    name: Text
    score: Integer
end record
show Student(name: "Ana")
```

## Recoverable errors

A function that can fail names one record after its result type:
`returns Type or fails with Record`. `fail with expression` or
`Fail with expression.` evaluates a value of that record type and leaves the
function at once, including from inside loops and blocks.

Every call to such a function is written after `try`, which covers only that call.
A call that can fail inside its arguments needs its own `try`. `try` before a call
that cannot fail is a check error.

| Form | Meaning |
| --- | --- |
| `try call otherwise fallback` | Use the result, or evaluate the fallback if the call fails |
| `try call otherwise fail` | Use the result, or leave the current function with the same failure |
| `try call as value` ... `otherwise as problem` ... `end try` | Run the first block on success and the second on failure |

The first two forms are expressions. The fallback has the function's result type and
groups as in `lookup`, so parenthesize a compound fallback. With `otherwise fail`, the
current function must declare the same record. Write `otherwise (fail)` to use a
binding named `fail`.

A statement that starts with `try` is a block. `as value` names the result in the
first block only, and `as problem` names the failure in the second block only. Both
names are fixed. `otherwise` is required, and its `as problem` is optional. The
sentence form is `Try call as value:`, `Otherwise as problem:`, and `End.`. A failure
raised inside either block leaves the enclosing function.

At top level, `fail with` and `otherwise fail` accept any record and stop the program
with an [`unhandled failure`](#runtime-errors). `try` does not handle runtime errors,
such as an overflow, or a failed `read`.
[Recoverable errors contract](../specs/recoverable-errors.md).

```ngbl
record TooLow
    score: Integer
end record

function checked(score: Integer) returns Integer or fails with TooLow
    if score < 0
        fail with TooLow(score: score)
    end if
    return score
end function

function total(first_score: Integer, second_score: Integer) returns Integer or fails with TooLow
    let first_checked = try checked(first_score) otherwise fail
    let second_checked = try checked(second_score) otherwise fail
    return first_checked + second_checked
end function

show try total(72, 19) otherwise 0
show try total(72, -5) otherwise 0
try total(72, -5) as sum
    show sum
otherwise as problem
    show score of problem
end try
```

```text
91
0
-5
```

```ngbl fails
record TooLow
    score: Integer
end record
function checked(score: Integer) returns Integer or fails with TooLow
    return score
end function
show checked(5)
```

## Changing a caller's value

A parameter without a mark only looks at its argument. Write `change` before the
parameter name to let the function update the caller's value, and write it again in
each call.

| Form | Meaning |
| --- | --- |
| `change name: Type` in a signature | The function can `set` this parameter, and the caller's value changes with it |
| `f(change name)` | Lend `name` to a `change` parameter |

`change` works on lists, dictionaries, records, and [resource records](#resource-records).
The argument is the name of a `var`, or of a `change` parameter. Integers, text, and
Booleans are returned as new values instead. The marks on the parameter and the
argument must match.

In one expression, a name written with `change` cannot appear a second time. Store
what the expression needs with `let` first. Collection stages cannot use `change`. A
`for each` loop keeps its snapshot when its body changes the source this way.

A failure undoes nothing. When a function changes a value and then
[fails](#recoverable-errors), the caller's value keeps the change.
[Ownership contract](../specs/ownership.md#look-and-change).

```ngbl
function add_visitor(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end function

var visitors = ["Ana"]
let copy = visitors
show add_visitor(change visitors, "Ben")
show visitors
show copy
```

```text
2
["Ana", "Ben"]
["Ana"]
```

```ngbl fails
function add_visitor(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end function
var visitors = ["Ana"]
show add_visitor(visitors, "Ben")
```

## Resource records

A resource has one owner at a time and is never copied. Write `resource` before a
[record](#records) declaration to make its values resources. The sentence header is
`Resource record Name:`. Making one, reading and changing its fields, and showing it
work as for other records.

| Form | Meaning |
| --- | --- |
| `f(name)` | Let the function look at the resource |
| `f(change name)` | Let the function change the resource |
| `give name: Type` in a signature | The function becomes the owner |
| `f(give name)` | Hand the resource over to the function |
| `let other = give name`, `set other to give name` | Hand the resource over to another name |
| `let seen = look name` | Declare a view, which only reads the resource |
| `release name`, `Release name.` | Release the resource now |

A new resource, a function result, and `return name` need no `give`. A resource
cannot be a list item, a dictionary value, or a record field, and a function cannot
fail with one.

After `give name` or `release name`, the name cannot be used. A `var` can be `set` to a
new resource and used again. The compiler does not evaluate conditions, so a name that
is given away on any path to a line cannot be used there. A loop body cannot give away
a resource from outside the loop unless it sets a new one before the round ends.

A view can be read, passed to a parameter without a mark, and viewed again. It cannot
be given away, changed, returned, or declared with `var`. While a later line still
uses the view, its owner cannot be changed, replaced, given away, or released.

A resource is released when the block that owns it ends, in reverse order of
declaration. `return`, a failure, and a runtime error also release what the blocks
they leave still own. A `set` releases the old resource after the new value is ready.
Releasing a resource record has no visible effect in this version.
[Ownership contract](../specs/ownership.md).

```ngbl
resource record Ticket
    owner: Text
end record

function label(ticket: Ticket) returns Text
    return owner of ticket
end function

function rename(change ticket: Ticket, name: Text) returns Boolean
    set owner of ticket to name
    return true
end function

function redeem(give ticket: Ticket) returns Text
    return owner of ticket
end function

var ticket = Ticket(owner: "Ana")
let seen = look ticket
show label(seen)
show rename(change ticket, "Ben")
show redeem(give ticket)
set ticket to Ticket(owner: "Cai")
let kept = give ticket
show kept
release kept
```

```text
Ana
true
Ben
Ticket(owner: "Cai")
```

```ngbl fails
resource record Ticket
    owner: Text
end record
function redeem(give ticket: Ticket) returns Text
    return owner of ticket
end function
let ticket = Ticket(owner: "Ana")
show redeem(give ticket)
show ticket
```

```ngbl fails
resource record Ticket
    owner: Text
end record
let ticket = Ticket(owner: "Ana")
let copy = ticket
```

## Using other files

A `use` line makes records and functions from another file available:
`use Name, name from "file.ngbl"` or `Use Name, name from "file.ngbl".`. The file
given to `langible` is the start file, and a file named by a `use` line is a used
file.

`marks.ngbl`:

```ngbl file marks.ngbl
record Mark
    name: Text
    score: Integer
end record

function pass_mark() returns Integer
    return 80
end function

function has_passed(mark: Mark) returns Boolean
    return score of mark >= pass_mark()
end function
```

The start file, in the same folder:

```ngbl start
use Mark, has_passed from "marks.ngbl"

for each mark in [Mark(name: "Ana", score: 72), Mark(name: "Ben", score: 91)]
    if has_passed(mark)
        show mark
    end if
end for
```

```text
Mark(name: "Ben", score: 91)
```

- `use` lines come before every other statement. Each lists the names it needs from
  one file, on one line. A listed name acts as if it were declared in the current
  file, so it cannot match another name there.
- The path is relative to the folder of the file that contains the `use` line. It
  separates folders with `/`, can use `..` for the parent folder, and ends in
  `.ngbl`. Absolute paths and `\` are check errors.
- Every top-level record and function can be used by other files. Names that a file
  itself brought in with `use` are not passed on.
- A used file contains only `use` lines, records, and functions. Its functions can
  still reach everything declared in their own file.
- Paths that reach the same file on disk name one file, with one type for each
  record. Records with the same name from different files are different types.
- Files cannot use each other, directly or through other files.

[Module contract](../specs/modules.md) and
[two-file roster example](../../examples/roster/report.ngbl).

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
| Record | The form that makes it, such as `Student(name: "Ana", score: 91)`, with fields in declaration order |

Text inside a list, dictionary, or record uses double quotes and the five literal
escapes. Lists and records inside another value keep their own format.
[Output syntax](../specs/language-syntax.md#selected-output),
[dictionary display](../specs/dictionaries.md#order-iteration-and-display),
[text-list display](../specs/text-lists.md#d4-display), and
[record display](../specs/records.md#d9-display).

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
| Failure that nothing handles | `unhandled failure: {record}` | `try` that passed it on, or `fail` |
| Output write failure | `could not write output` | Displayed expression |

An error at a position in a [used file](#using-other-files) names that file, as a
path from the start file's folder:
`runtime error in people.ngbl at <line>:<column>: <message>`. An error in the start
file names no file.

An unhandled failure shows its record as `show` does. Dictionary error messages
format keys as in dictionary output, including quotes and escapes for text keys.

The argument count is checked before any output. A missing argument points to
the first read of the lowest missing position used by the program. An extra
argument has no source position, for example
`runtime error: this program needs 1 argument, but was given 2`. Other
[input failures](../specs/external-inputs.md#failure-messages) occur at the
`read` statement. Invalid entries identify the file and physical line number,
including skipped lines in the count.

## CLI commands

| Command | Behavior |
| --- | --- |
| `langible check source.ngbl` | Check the program without invoking `rustc` or executing it. Success is silent. |
| `langible check source.ngbl --message-format json` | Check the program and print one line of JSON on standard output, with an empty `diagnostics` array on success. |
| `langible format source.ngbl` | Rewrite the file in the canonical layout. Only spaces, tabs, line breaks, and a leading byte order mark change. Success is silent. |
| `langible format source.ngbl --check` | Print the path and exit 1 if the file would change. Write nothing to the file. |
| `langible build source.ngbl [-o output]` | Compile a native executable without running it. The default output replaces `.ngbl` with the platform's executable extension, or removes it if the platform has none. Existing paths are protected from overwrite. |
| `langible run source.ngbl [arguments...]` | Compile in temporary storage, forward every argument after the source path (including `--`), and propagate the program's exit status. |
| `langible --help` | Print command usage. |
| `langible --version` | Print `langible 0.1.0`. |

`build` and `run` require `rustc` on `PATH` and a native linker. `build`
publishes using a hard link on the output filesystem. The generated executable
can run without the source file, compiler, or installed Rust toolchain.

Successful commands exit 0. Source, I/O, toolchain, and cleanup errors exit 1.
Invalid compiler usage exits 2. Program argument errors exit 1.
`check` and `build` accept no program arguments and open no program input files.
Source diagnostics have the format
`<path>:<line>:<column>: error: <message>`, where the path is that of the start file
or [used file](#using-other-files) that holds the error. `check`, `build`, and `run`
take the start file and find the others through its `use` lines. `format` changes only
the file it is given. With `--message-format json`, a source
diagnostic goes to standard output and other errors stay on standard error.
`format` needs a file that parses, and leaves the file unchanged on any error.
[CLI contract](../specs/first-compiler.md#commands) and
[formatter and editor diagnostics](../specs/formatter-and-editor-diagnostics.md).

## Known discrepancies

- **Open question: is `has key` a comparison for the no-chaining rule?** The
  plain-wording contract says a comparison cannot be the direct operand of
  another comparison. The dictionary contract says only that membership groups
  like an integer comparison. Neither says whether the no-chaining rule covers
  `has key`, and the compiler treats its two sides differently:
  - `d has key k is true` reports that comparisons cannot be chained.
  - `1 < 2 has key 3` and `d has key 1 has key 2` read the first result as the
    dictionary and report `expected dictionary, found boolean`.

  Every such program is a check error today, so the answer affects only the
  message. It needs a decision before either contract or the compiler changes.
  [Plain wording](../specs/plain-wording.md#rules),
  [dictionary expression rules](../specs/dictionaries.md#expression-and-name-rules).
