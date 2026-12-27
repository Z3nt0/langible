# Formatter and editor diagnostics

Status: implemented tooling contract, 2026-12-27.

This contract covers the tooling named in [roadmap](../roadmap.md) milestone 9,
"a formatter and editor diagnostics":

- `langible format`, which rewrites a source file in one canonical layout.
- A machine-readable diagnostic output for `langible check`.

It adds no language syntax and changes no program's meaning. It does not change
diagnostic wording. [Plain wording D7](plain-wording.md#d7-error-messages)
defers that to a separate contract after the
[reader session](../development/reader-session.md).

## Evidence

The rules follow from the current compiler and from established tool behavior.
No reader has tested this layout.

- Indentation does not define scope, so a reader can be misled by indentation
  that disagrees with the `end` structure. The
  [readability revisions](readability-revisions.md#further-candidates) name a
  formatter or an indentation check as a candidate for this reason.
- Every checked-in example and benchmark program indents by four spaces, uses
  spaces rather than tabs, and has no trailing spaces or repeated blank lines.
  Two benchmark programs packed 20 list items on each line. They were rewritten
  with one item per line, as [D4](#d4-line-breaks-inside-brackets) requires.
- The lexer has no comment token. `#` is an unsupported character, and `//`
  reads as two division symbols.
- Capitalization selects syntax. A statement that starts with a capital letter
  uses the sentence form, which needs `:` after a block header, `.` after a
  statement, and `End.` as the closing line.
- Line breaks are significant. A newline ends a statement, a newline right after
  `dictionary` selects the multiline form, and most places inside brackets
  reject a newline.
- `gofmt` and `rustfmt` both offer a mode that reports unformatted files without
  rewriting them.
- The Language Server Protocol counts positions from zero, in UTF-16 code units
  unless the client and server negotiate another encoding.

## Commands

```text
langible format <source.ngbl>
langible format <source.ngbl> --check
langible check <source.ngbl> --message-format json
```

`check`, `build`, and `run` without the new option behave as they do today,
including their human-readable diagnostics.

### `format`

`format` reads one `.ngbl` file, applies the layout rules, and replaces the file
with the result. It writes nothing to standard output or standard error. A file
that is already canonical is not rewritten.

`format` needs the file to parse. It does not need the program to pass type and
name checks, and it does not need a native toolchain. A file that does not parse
is left unchanged and reported with the same message and position that `check`
prints.

The new contents are written to a temporary file beside the source, which then
replaces the source. A failure leaves the original file intact. The file keeps
its permissions, and a symbolic link stays a link to the rewritten target. On
Windows, a read-only file is reported as a write error, and other access rules
come from the directory.

With `--check`, `format` writes no file. A file that would change has its path
printed on standard output, followed by LF.

| Outcome | Standard output | Standard error | Exit |
| --- | --- | --- | --- |
| Formatted, or already canonical | empty | empty | 0 |
| `--check`, already canonical | empty | empty | 0 |
| `--check`, would change | path | empty | 1 |
| Parse, read, write, extension, or internal formatter error | empty | message | 1 |
| Invalid arguments | empty | usage | 2 |

## Layout rules

### What never changes

The formatter changes only spaces, tabs, line breaks, the line ending style, and
a leading byte order mark. Every word, number, text literal, and symbol stays,
in the same order and with the same spelling. In particular it keeps:

- the capitalization of every word, and so each statement's compact or sentence
  form;
- bare `end` or a labelled `end if`, as written;
- `is equal to` or `is`, as written;
- every pair of parentheses, including redundant ones;
- a trailing comma in a list, present or absent;
- leading zeros in numbers, and escapes inside text.

### File

- UTF-8 without a byte order mark. LF line endings; CRLF becomes LF.
- No space or tab at the end of a line.
- A file with code ends with exactly one LF. A file with no code is empty.

### Indentation

One level is four spaces. Tabs are not used. A line's level is the number of
constructs that contain it:

| Construct | Contains the lines after | and before |
| --- | --- | --- |
| `function`, `record`, `if`, `while`, `repeat`, `for each`, `try`, in each form it has | the header | the closing `end` or `End.` |
| `from item in source` | the header | its `end` |
| `From names:` | the header | its `End.` |
| Multiline `dictionary` | the `dictionary` line | its `end` |
| Expanded `(` or `[` | the opening line | the closing bracket |

So a closing line starts at the same level as the line that opened its
construct. `else`, `Else`, `else if`, and `Else if` lines sit at the level of
their `if`, and `otherwise` and `Otherwise` lines of a `try` block sit at the level of
their `try`. A block header that continues over several lines inside brackets is
not part of the block's body; only its expanded brackets indent it.

### Line breaks inside brackets

A `(` or `[` is **expanded** when the author put a line break immediately after
it. Otherwise it is **inline**. This applies to lists, call arguments, the values
of a new record, and grouping parentheses, each pair on its own.

- Expanded: the opening bracket ends its line, each item, argument, or labelled
  value starts a new line with its comma after it, and the closing bracket starts a new line.
  Text that follows the closing bracket stays on that line.
- Inline: no line break after the opening bracket, around its commas, or before
  its closing bracket.
- An empty pair is always `[]` or `()`.

The formatter applies no maximum line width. It never splits an inline bracket.
Each bracket controls the breaks at its own delimiters and separators. A nested
expanded bracket or a construct with required line breaks keeps those breaks
even when it appears inside an inline bracket.

A dictionary keeps the form the parser already sees. `dictionary` followed by a
line break is multiline: one entry per line, no commas, and `end` on its own
line. Otherwise the dictionary's entries are separated by `,` without a line
break at the separators. Expressions inside entries keep their own layout.

Each collection stage and each sentence inside `From names:` has its own line, as
the grammar requires.

### Blank lines

- Blank lines the author wrote are kept, but two or more in a row become one.
- No blank line starts or ends the file.
- No blank line follows the opening line of a construct, precedes its closing
  line, or sits next to an `else` line or the `otherwise` line of a `try` block.
- The formatter never adds a blank line.

### Spaces

Tokens on one line are separated by one space, with these exceptions:

| Position | Rule | Example |
| --- | --- | --- |
| After `(` or `[` | no space | `(10 + 2)` |
| Before `)`, `]`, `,`, `:`, or `.` | no space | `[1, 2]`, `End.` |
| Between a function name and `(`, in a declaration or call | no space | `grade(score)` |
| Between a record name and `(`, when making a record | no space | `Student(name: "Ana")` |
| Between `quotient` or `remainder` and `(` | no space | `quotient(7, 2)` |
| After a `-` that negates one value | no space | `-7`, `a - -1` |

Every other `(` is a grouping parenthesis. It has a space before it unless a rule
above removes it, as in `show (10 + 2) * 3`, `not (score > 100)`, and
`-(total)`. The parser decides which role a `(`
has, because a name such as `if` can also name a function.

So `+`, binary `-`, `*`, `<`, `<=`, `>`, `>=`, `=`, `to`, `as`, `is`, and every
other word operator have one space on each side. Nothing is padded to align
columns, including `to` in dictionaries.

### Records and read statements

[Records](records.md) and [read statements](external-inputs.md) follow the rules
above. This section states how.

- In a `record` declaration, each field is on its own line, one level in, in both
  the compact and the sentence form. The field lines follow the rules for blank
  lines, and their types are not aligned.
- `Name(field: value, field: value)` is one bracket pair. A line break right after
  `(` selects the expanded layout, with one labelled value on each line. Otherwise
  the pair is inline and its line breaks are removed. The formatter keeps the
  order of the fields.
- A label's `:` has no space before it and one space after it, as in a parameter.
- `score of ana`, `set score of ana to 95`, and types such as `List of Student` have
  one space between words. A `(` after `of` is a grouping parenthesis, as in
  `score of (best(students))`.
- A `read` statement stays on one line, except where its file path holds an expanded
  bracket or a multiline construct. The sentence form ends with `.` directly after
  the type.

`record`, `Record`, `read`, `Read`, `of`, `argument`, and `file` can also be names.
The parser decides, so a function named `Record` is laid out as a call, and a field
named `End` does not close its record.

### Recoverable errors

[Recoverable errors](recoverable-errors.md) follow the rules above. This section
states how.

- `or fails with Record` stays on the function's header line, with one space between
  words. In the sentence form, `:` follows the record name directly.
- `fail with expression` is laid out like `return expression`. The sentence form ends
  with `.` directly after the expression.
- `try call otherwise fallback` and `try call otherwise fail` stay on one line, except
  where an argument or the fallback holds an expanded bracket or a multiline
  construct. The call after `try` has no space before its `(`. A `(` after
  `otherwise` is a grouping parenthesis.
- A `try` block has two bodies, each one level in: one after the `try` line and one
  after the `otherwise` line. The rules for blank lines treat the `otherwise` line as
  they treat `else`.

`try`, `fail`, `fails`, and `otherwise` can also be names. The parser decides, so a
function named `try` or `fail` is laid out as a call, and the `otherwise` of a lookup
or a `try` expression never changes the indentation.

### Use lines

[`use` lines](modules.md#use-lines) follow the rules above. This section states how.

- `use Student, find_student from "people.ngbl"` stays on one line, with no space
  before a comma and one space after it. The sentence form ends with `.` directly
  after the path.
- The order of the lines and names, and the text of each path, never change. The
  formatter does not join two lines that use the same file.
- Blank lines between `use` lines, and after the last one, follow the rules for blank
  lines. The formatter does not add one.
- `format` reads and rewrites only the file named on the command line. It does not
  open used files, so a missing used file does not stop it. A path that a `use` line
  can never accept, such as one without the `.ngbl` extension, is a parse error.
- `check` reads each used file before the rest of the file that uses it. When both
  have errors, `check` can report the used file while `format` reports its own file.

`use`, `Use`, and `from` can also be names. The parser decides, so a function named
`use` is laid out as a call.

### Ownership marks

[Ownership marks](ownership.md) follow the rules above. This section states how.

- `change` has one space between it and the name it marks, in a parameter and in an
  argument, as in `change visitors: List of Text` and `add_visitor(change visitors, "Ben")`.
- A marked argument is one argument. In an expanded bracket it takes one line, with its
  comma after it.

- `give` and `look` follow the same rule, also as a whole declaration or `set` value,
  as in `let other = give ticket` and `Let seen be look ticket.`
- `resource record` is laid out as a `record` declaration, with one space between the
  two words. It closes with `end record`, or with `End.` in the sentence form.
- `release name` is one line. In the sentence form, `.` follows the name directly.

`change`, `give`, `look`, `release`, and `resource` can also be names. The parser
decides, so a function named `change` is laid out as a call.

### Before and after

In each pair, the first block is accepted input and the second is its canonical
form. The first two pairs are excerpts of checked-in examples, deformatted and
then restored.

From [`collections.ngbl`](../../examples/collections.ngbl):

```text
let scores=[ 72,91 , 84 ]
let adjusted = from score in scores
keep where score>=80
        transform each score+5

  end
show   adjusted
```

```text
let scores = [72, 91, 84]
let adjusted = from score in scores
    keep where score >= 80
    transform each score + 5
end
show adjusted
```

From [`score-report.ngbl`](../../examples/score-report.ngbl), with a shorter
roster, where a sentence `If` sits inside a compact `for each`:

```text
Let scores be dictionary
  "Ana"   to 72
  "Ben" to 91
  end dictionary .
for each name , score in scores
If score>=passing_score :

Set qualifying_scores to qualifying_scores adding name as score .
  Set qualified_count to qualified_count+1.
End .
end for
```

```text
Let scores be dictionary
    "Ana" to 72
    "Ben" to 91
end dictionary.
for each name, score in scores
    If score >= passing_score:
        Set qualifying_scores to qualifying_scores adding name as score.
        Set qualified_count to qualified_count + 1.
    End.
end for
```

An inline bracket is joined, and an expanded one gets one item per line:

```text
let queue = [1,
    2]
let roads = [
  "Harbor", "Mill",
      "Quarry" ]
```

```text
let queue = [1, 2]
let roads = [
    "Harbor",
    "Mill",
    "Quarry"
]
```

Records and `read` statements, with an inline and an expanded record:

```text
record Student
name :Text


marks: List of  Integer
  end record
Read title from argument 1 as Text .
let ana=Student (name : title,
  marks: [91])
var ben = Student(
name:"Ben", marks: [
72 ])
set name  of ben to name of(ana)
```

```text
record Student
    name: Text

    marks: List of Integer
end record
Read title from argument 1 as Text.
let ana = Student(name: title, marks: [91])
var ben = Student(
    name: "Ben",
    marks: [
        72
    ]
)
set name of ben to name of (ana)
```

Recoverable errors, in both forms of the `try` block:

```text
function half(n:Integer) returns Integer or  fails with Odd
if remainder (n,2) is 1

fail   with Odd(value : n)
end
return quotient (n,2)
end
show try half (7) otherwise(0-1)
try half (
7) as result

show result

otherwise   as problem

show problem
end try
Try half(8) as result :
Show result .
Otherwise :
Show 0 .
End .
```

```text
function half(n: Integer) returns Integer or fails with Odd
    if remainder(n, 2) is 1
        fail with Odd(value: n)
    end
    return quotient(n, 2)
end
show try half(7) otherwise (0 - 1)
try half(
    7
) as result
    show result
otherwise as problem
    show problem
end try
Try half(8) as result:
    Show result.
Otherwise:
    Show 0.
End.
```

`use` lines, in both forms:

```text
use   Student ,find_student  from "people.ngbl"



Use total from "../shared/totals.ngbl" .
show total (1)
```

```text
use Student, find_student from "people.ngbl"

Use total from "../shared/totals.ngbl".
show total(1)
```

Marked parameters and arguments:

```text
function add (change  visitors:List of Text,name :Text) returns Integer
set visitors to visitors adding name
return length of visitors
end
var visitors=["Ana"]
show add (
change   visitors
,"Ben")
```

```text
function add(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end
var visitors = ["Ana"]
show add(
    change visitors,
    "Ben"
)
```

## Meaning preservation

For every file `x` that parses, with `y = format(x)`:

1. **Same tokens.** `x` and `y` have the same sequence of tokens once line break
   tokens are removed, compared by kind and exact source spelling.
2. **Same program.** `y` parses. Validating and generating code for `x` and for
   `y`, with every source position replaced by one fixed value, gives identical
   generated Rust, or the same diagnostic. Positions are replaced because
   generated programs report them in runtime errors, and formatting moves code.
3. **Fixed point.** `format(y)` equals `y` byte for byte, and `format --check`
   on `y` exits 0.

Before replacing a file, `format` checks property 1 and that `y` parses. If
either fails, it keeps the original, reports an internal formatter error, and
exits 1. Properties 2 and 3 are tested over every example, every benchmark
program, the accepted programs in the tests, and copies of them with altered
spaces and line breaks.

After formatting, `check` can report a different line and column for the same
error, and runtime errors can name different positions. That is the only
intended difference.

## Editor diagnostics

`check <source.ngbl> --message-format json` runs the same checks as `check`. It
writes one JSON value (RFC 8259) on one line of standard output, followed by LF,
and nothing on standard error.

A program with no errors:

```json
{"version":1,"diagnostics":[]}
```

The line `show 1 == 1` in `report.ngbl`, wrapped here for reading:

```json
{"version":1,"diagnostics":[{"file":"report.ngbl","line":1,"column":8,
"severity":"error","message":"'==' is not used for equality; write 'a is b'",
"fix":{"line":1,"column":8,"endLine":1,"endColumn":10,"replacement":"is"}}]}
```

### Schema

| Field | Type | Meaning |
| --- | --- | --- |
| `version` | integer | Schema version, `1` |
| `diagnostics` | array | Errors found. Empty on success |
| `diagnostics[].file` | string | The source path as given on the command line, or the path of a [used file](modules.md#diagnostics) that holds the error |
| `diagnostics[].line` | integer | Line, counted from 1 |
| `diagnostics[].column` | integer | Column, counted from 1 |
| `diagnostics[].severity` | string | `"error"` |
| `diagnostics[].message` | string | The text that human output prints after `error: ` |
| `diagnostics[].fix` | object or null | One suggested edit |
| `fix.line`, `fix.column` | integer | First character to replace |
| `fix.endLine`, `fix.endColumn` | integer | Position after the last character to replace |
| `fix.replacement` | string | Text to insert |

All listed fields are always present, in the order shown. A later compiler may
add fields without changing `version`, so consumers ignore fields they do not
know. Removing a field or changing its meaning changes `version`.

Errors in records and `read` statements use the same schema, with `"fix":null`. A
failed read happens when the program runs, so `check` does not report it.

The compiler stops at the first error, so `diagnostics` holds at most one item
today. It is an array so that reporting more errors does not change the schema.

### Positions

Columns count Unicode scalar values, not bytes and not UTF-16 code units. `é`
written as one code point is one column, and so is `𝔸`. A tab is one column.
A CRLF pair counts as one line break. A leading byte order mark is not counted. These are the positions the human output already
uses.

An editor that speaks the Language Server Protocol subtracts 1 from each number.
With the `utf-32` position encoding that is the whole conversion. With the
default `utf-16`, it also converts the column using the line's text.

`message` is for people. Its wording can change in any release, so tools must
not parse it.

### Fixes

Version 1 suggests a fix only where replacing the reported token is certain to
give the intended spelling:

| Reported token | Replacement |
| --- | --- |
| `==` | `is` |
| `!=` | `is not` |

The replacement includes a space on each side where the source has another
character directly beside the operator, so `a==b` becomes `a is b`. It adds no
space at the end of a line. Every other diagnostic has `"fix":null`. A fixed file
can still have other errors.

### Exit codes

| Outcome | Standard output | Standard error | Exit |
| --- | --- | --- | --- |
| No errors | JSON with no diagnostics | empty | 0 |
| Source error | JSON with the diagnostic | empty | 1 |
| Wrong extension, unreadable file, invalid UTF-8, or other tool failure | empty | human message | 1 |
| Invalid arguments | empty | usage | 2 |

An editor tells a source error from a tool failure by whether standard output
holds JSON.

## Decisions

Decisions D1–D16 are approved as recommended. The approved options appear first, in bold.

### D1. What the formatter may change

1. **Only spaces and line breaks.** Meaning preservation is checked by comparing
   tokens, and a formatted file shows no wording changes in review. Two
   spellings of the same list or block ending both remain.
2. Also normalize trailing commas, as `rustfmt` does. Smaller later diffs, but
   the token comparison needs exceptions, and calls reject trailing commas.
3. Also add `end` labels and shorten `is equal to` to `is`. More uniform, but
   the formatter would rewrite the author's wording.

### D2. Compact and sentence forms

1. **Keep each statement's form.** The two forms can be mixed, and the checked-in
   score report does so.
2. Convert a file to one form. `for each` and collection stages have no sentence
   form, so conversion needs new syntax first.

### D3. Indentation unit

1. **Four spaces.** Every checked-in program already uses it.
2. Two spaces. Shorter lines, but every existing program changes.
3. Tabs. Readers choose the width, but the display then varies between tools.

### D4. Line breaks inside brackets

1. **A line break right after the opening bracket selects the expanded layout.**
   There is one layout for each choice, and the author keeps control of long
   lines.
2. Keep every line break and only re-indent. Simplest, but uneven layouts such
   as two items on one line and one on the next survive.
3. Wrap at a maximum width, such as 100 columns. Fully canonical, but it needs
   break rules for every construct, and line breaks are significant in the
   grammar.

### D5. Blank lines

1. **Keep at most one, and remove them at the edges of constructs.** `rustfmt`
   also allows at most one by default.
2. Also require a blank line around each function. More uniform, but the
   formatter would add lines the author did not write.
3. Keep blank lines exactly as written.

### D6. Alignment

1. **No column alignment.** Editing one dictionary entry changes one line.
2. Align `to` across dictionary entries. Easier to scan, but a longer key
   rewrites its neighbors.

### D7. What `format` requires

1. **The file parses.** A file with a type error can still be laid out while it
   is being fixed.
2. The file passes `check`. Fewer cases to support, but formatting stops while
   there is any error.

### D8. Where `format` writes

1. **Rewrite the file.** This matches `cargo fmt`, which this repository uses.
2. Print to standard output and add a `--write` flag, as `gofmt` does. Safer by
   default, but the common use needs an extra flag.

### D9. `--check` report

1. **Print the path and exit 1, the same code as other errors.** It matches the
   existing exit codes, and an error is told apart by standard error.
2. Print a diff. More useful for review, but needs a diff implementation.
3. Use exit code 3 for "would change". Scripts can tell the cases apart, at the
   cost of a new code.

### D10. Name of the diagnostic option

1. **`--message-format json`.** Cargo uses this name, and it cannot be confused
   with the `format` command.
2. `--format json`. Shorter, but `check --format` reads as formatting the file.
3. `--json`. Shortest, with no room for another format.

### D11. Output shape

1. **One object holding a version and an array.** An empty array states success
   explicitly, and a consumer parses one value.
2. One JSON object per line, as Cargo does. It suits streaming, which a
   single-file check does not need.

### D12. Column unit

1. **Unicode scalar values, as today.** JSON and human output agree.
2. Add a UTF-16 column. Simpler for some editors, but two columns for one place.
3. Byte offsets. Easy to slice, but not what an editor shows a reader.

### D13. Fix suggestions

1. **Only `==` and `!=`.** Both are certain, and they let an editor integration
   prove the `fix` field.
2. No `fix` field until the wording contract. Less to build now, but a later
   schema addition.
3. Also suggest `set`, `quotient`, and `end` labels. These need a guess about
   intent or wider edits.

### D14. Tool failures in JSON mode

1. **Keep them as human messages on standard error.** Every JSON diagnostic then
   has a real position in a source file.
2. Report them as diagnostics with a null line and column. One output channel,
   but consumers must handle positions that are absent.

### D15. Self-check at run time

1. **Compare tokens and parse the result before writing.** A formatter defect
   cannot silently change a user's program.
2. Rely on tests. Less work per run, but a defect reaches the user's file.

### D16. Editor integration

1. **Command-line output only.** An editor runs `check` and `format` on saved
   files.
2. Also read unsaved text from standard input. Diagnostics while typing, at the
   cost of naming rules for paths and output.
3. Ship a language server. Best editor support, but a much larger contract.

## Implementation

- The formatter is a new frontend module that lays out the original tokens. It
  cannot print from the syntax tree, which drops `end` labels, stores only
  decoded text values, and lowers sentence pipelines and word comparisons.
- The lexer keeps each token's source span. The parser reports the roles the
  layout needs: construct boundaries, bracket kinds, and unary `-`.
- `main` gains the two options, writes the replacement file, and writes JSON
  with its own string escaping, since the compiler has no dependencies.
- `Diagnostic` gains a variant for the rejected `==` and `!=`. The JSON writer
  derives the fix from it and the source line, so no other diagnostic carries
  a fix.
- The usage text, [command reference](../development/commands.md),
  [compiler architecture](../architecture/compiler.md), and `AGENTS.md` links
  are updated with the implementation.

Parser recursion is already bounded, and new per-level work must respect the
stack notes in the [compiler architecture](../architecture/compiler.md).

## Acceptance cases

| Case | Expected outcome |
| --- | --- |
| `format --check` on every example and benchmark program | Exit 0, no output |
| Each example with indentation removed or changed to tabs, then formatted | The original bytes |
| Formatting a formatted file | No change and no write |
| CRLF file with a byte order mark and no final newline | LF, no mark, one final LF |
| File holding only blank lines | Empty file |
| Three blank lines between statements; blank line after a header | One; none |
| `show(10+2)*3`, `grade (score)`, `show a - - 1` | `show (10 + 2) * 3`, `grade(score)`, `show a - -1` |
| `[1,` then `2]` on two lines | `[1, 2]` |
| Line break after `[` | One item per line, closing `]` on its own line |
| `[1, 2,]` inline | Trailing comma kept |
| Multiline and inline dictionaries | Each stays in its form |
| Nested `from`, `dictionary`, and blocks of both forms | Levels follow the indentation table |
| `record` in both forms with its fields unindented | Fields one level in; `end record` and `End.` at the record's level |
| `Student (name:"Ana" ,score : 91)` | `Student(name: "Ana", score: 91)` |
| Record values split over lines, with and without a line break after `(` | One labelled value per line; one line |
| `score of(best (students))`, `set score  of ana to 95` | `score of (best(students))`, `set score of ana to 95` |
| `read` from an argument and from a file, in both forms | One line; `.` directly after the type in the sentence form |
| `or  fails with Odd`, `fail   with Odd(value : n)` | `or fails with Odd`, `fail with Odd(value: n)` |
| `try half (7) otherwise(0-1)` | `try half(7) otherwise (0 - 1)` |
| `try` blocks in both forms, unindented, with blank lines around `otherwise` | Both bodies one level in; `otherwise` at the level of `try`; no blank line beside it |
| Functions named `try` and `fail`, bindings named `otherwise` and `fail` | Same tokens and program |
| `use  Student ,find_student from "people.ngbl"`, and the sentence form with a space before `.` | `use Student, find_student from "people.ngbl"`; `.` directly after the path |
| `format` on a file whose used file is missing or not canonical | The named file is formatted; no other file changes |
| Functions named `use` and `from`, and those names listed in a `use` line | Same tokens and program |
| `use` line split after a comma, or with a path to a `.txt` file | Unchanged; exit 1; same report as `check` |
| `resource  record` in both forms, `give  ticket`, `look  ticket`, `Release ticket .` | Laid out as a record; one space after each mark; `.` directly after the name |
| Functions named `give` and `look`, bindings named `release` and `resource` | Same tokens and program |
| Function named `Record`, field named `End`, binding named `read` | Same tokens and program |
| Unknown record, missing field, or `argument 0` in JSON mode | The human message and position; `"fix":null`; exit 1 |
| Binding or function named `if`, `from`, or `dictionary` | Same tokens and program |
| File with a type error | Formatted; `check` reports the same message |
| File with a parse error, including `# note` | Unchanged; exit 1; same report as `check` |
| `format --check` on an unformatted file | Path on standard output; exit 1; file unchanged |
| `check --message-format json` on a valid file | Empty `diagnostics`; exit 0 |
| Unknown name after `é` on a CRLF line | Line and column match human output |
| `show 1==1` | `fix` replaces columns 7 to 9 with ` is ` |
| Path holding `"` or `\`, message holding a quoted character | Valid JSON |
| Missing file in JSON mode | Empty standard output; message on standard error; exit 1 |
| `--message-format xml`, `format` with no path | Usage; exit 2 |
| `run` with `--message-format json` after the source path | Both words reach the program as arguments, under the [external inputs contract](external-inputs.md#running-and-building) |
| `check` without the option | Output identical to today |

## Out of scope

Diagnostic wording, error codes, source excerpts, and translation; reporting
more than one error; an end position for diagnostics; JSON output for `build`,
`run`, and runtime errors; comments; a line width limit; converting between
forms; formatting several files or a directory; configuration options; a
language server.

Comments have no syntax today. A contract that adds them must also define their
layout and how the formatter preserves them before comments ship.

## References

- Langible [plain wording](plain-wording.md),
  [readability revisions](readability-revisions.md), and
  [first compiler](first-compiler.md) contracts.
- [`gofmt` command documentation](https://pkg.go.dev/cmd/gofmt).
- [`rustfmt` README](https://github.com/rust-lang/rustfmt#readme) and
  [configuration reference](https://github.com/rust-lang/rustfmt/blob/main/Configurations.md).
- [Cargo, external tools: JSON messages](https://doc.rust-lang.org/cargo/reference/external-tools.html).
- [Language Server Protocol 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/).
- [RFC 8259, The JSON Data Interchange Format](https://www.rfc-editor.org/rfc/rfc8259).
