# External inputs

Status: approved language contract, 2026-12-27. The creator approved the
recommended option for every decision, D1 to D13, listed first below.
`read` joins `let` and `var` as a declaration. The cutoff argument is required,
names containing commas are rejected, `run` forwards words after the source
path, and the statement uses the word `argument`.

This contract extends the [first compiler contract](first-compiler.md) and the
[dictionary contract](dictionaries.md). It lets a program read command-line
arguments and one kind of text file, and defines how a failed read is reported.

## Problem

The [score report](score-report.md) holds its roster and its cutoff in the
source file. That has three costs:

- Whoever keeps the roster must edit a program to change a score.
- An executable made by `langible build` always prints the same report.
- A roster kept in another program must be retyped as dictionary entries.

The report needs exactly two inputs. The cutoff is one integer. The roster is an
ordered set of names, each with an integer score.

## Basis

The [plain wording](plain-wording.md) literature review did not cover input wording.
The choices below follow from existing contracts:

- Dictionaries have no silent missing value and no silent duplicate key. Inputs
  should not add either.
- Runtime failures stop the program, name the values involved, and exit one.
- Values never convert between types implicitly. A read therefore states its type.
- The [reader session](../development/reader-session.md) invites people who keep
  lists or tables, often in a spreadsheet. A roster file should be easy to
  type by hand and easy to export.

The wording is a hypothesis to test with readers, like the rest of the language.

## Proposal

```text
Read roster_file from argument 1 as Text.
Read passing_score from argument 2 as Integer.
Read scores from file roster_file as Dictionary of Text to Integer.
```

The rest of the score report stays the same. The roster is a plain text file,
`scores.txt`:

```text
Ana, 72
Ben, 91
Cai, 84
Dee, 80
```

Run it with the file and the cutoff:

```sh
langible run score-report-from-file.ngbl scores.txt 80
```

The output matches the [sample output](score-report.md#sample-output).

| Form | Result |
| --- | --- |
| `read name from argument N as Text` | The argument, exactly as given |
| `read name from argument N as Integer` | The argument, converted to an integer |
| `read name from file path as Dictionary of Text to Integer` | One entry per line, in file order |
| `Read name from ... as ... .` | Sentence form of the same statements, ending with a period |

## Rules

### The statement

- `read` declares a fixed binding, as `let` does. The existing rules for duplicate
  names, scope, and `set` apply. To change the value later, copy it into a `var`.
- `read` is a statement, not an expression. It appears only at top level, outside
  every block and function. Each `read` therefore runs at most once.
- `read` statements run in order with the other statements. Output shown before
  a failed read stays visible.
- `check` and `build` do not open input files or ask for arguments.
- `read`, `Read`, `argument`, and `file` are contextual. `read` has this meaning
  only at the start of a statement. Bindings and functions with these names keep
  working.

### Arguments

- `N` is an integer literal of 1 or more. Argument 1 is the first value after
  the program. The program's own name is not an argument.
- A program needs as many arguments as the highest position it reads. A program
  with no argument reads needs none.
- The number of arguments is checked before the first statement runs. Too few or
  too many arguments stop the program with no output.
- `as Text` keeps every character, including spaces. An empty argument is empty
  text, not a missing argument.
- An argument that is not valid Unicode is a runtime error at its `read`.

### Text to integer

- One conversion serves arguments and files. It accepts an optional `-` followed by
  ASCII digits, within the signed 64-bit range. Leading zeros do not change
  the base. Spaces and tabs around the number are ignored.
- Everything else is an error: no digits, `+72`, `- 5`, `72.5`, `1,000`, `72%`,
  and digits from other scripts. Nothing is rounded, cut short, or replaced by
  zero.

### Files

- `path` is any `Text` expression. A relative path starts from the folder the
  program runs in, not the folder of the source file or executable.
- The whole file is read when the statement runs. The result is a value, so later
  changes to the file do not affect it.
- The file must be UTF-8. One UTF-8 byte order mark at the start is ignored.
- Lines end with LF or CRLF, and a file may mix them. A line ending after the
  last line is optional and does not add a line. A carriage return that is not
  followed by LF is an ordinary character.
- Lines holding only spaces and tabs are skipped, but still count in line
  numbers. An empty file, or one with only blank lines, gives an empty dictionary.
- Every other line is text, one comma, then an integer. Spaces and tabs around each
  part are ignored. The text must not be empty.
- A line with no comma, or more than one, is an error. So is any double quote, so
  that quoted spreadsheet cells are never read with the quotes as part of a name.
- Names compare by their exact characters. A repeated name is an error.
- There is no header line. A first line such as `Name, Score` fails because
  `Score` is not a whole number.
- Lines are checked from top to bottom, and the first problem is reported. Within
  a line, the order is double quotes, layout, integer, then repeated name.

### Running and building

- `langible run source.ngbl [arguments...]` passes everything after the source
  path to the program unchanged. This includes values that start with `-`, and
  `--` itself. No shell interprets them again.
- `run` keeps the current folder, so relative paths mean the same thing for
  `run` and for a built executable started in that folder.
- `build` produces the same kind of executable as today. It takes its arguments
  directly: `.\score-report-from-file.exe scores.txt 80`. The text file is not
  included in the executable.
- `check` and `build` accept no program arguments.

## Failure messages

Every failure stops the program, writes one line to standard error, and exits
one. Messages keep the `runtime error at line:column:` prefix, positioned at
`read`. Argument messages also give the binding name, because that is the only
description of the argument a reader has.

In this table, `scores.txt` and `passing_score` stand for the path and name in
the program.

| Failure | Message after the prefix |
| --- | --- |
| Too few arguments | `argument 2 for 'passing_score' is missing; this program needs 2 arguments, but was given 1` |
| Invalid Unicode in an argument | `argument 1 for 'roster_file' is not valid Unicode text` |
| Argument is not an integer | `argument 2 for 'passing_score' must be a whole number, but it is "eighty"` |
| Argument is out of range | `argument 2 for 'passing_score' is outside the signed 64-bit range: "9223372036854775808"` |
| File not found | `could not find the file 'scores.txt'; check the name and the folder the program runs in` |
| File cannot be read | `could not read the file 'scores.txt': ` followed by the operating system's reason |
| File is not UTF-8 | `the file 'scores.txt' is not UTF-8 text; save it as UTF-8 and try again` |
| Double quote in a line | `line 2 of 'scores.txt' has a double quote, which is not supported` |
| Wrong line layout | `line 2 of 'scores.txt' must have text, one comma, then a whole number` |
| Value is not an integer | `line 2 of 'scores.txt' must have a whole number after the comma, but it has "eighty"` |
| Value is out of range | `line 2 of 'scores.txt' has a number outside the signed 64-bit range: "9223372036854775808"` |
| Repeated name | `line 4 of 'scores.txt' repeats "Ana" from line 1` |

When several arguments are missing, the message names the lowest-numbered one that
the program reads. If more than one statement reads that position, the message
names the first in source order. Each statement converts its own input when it runs.
Quoted values use the display rules for text in lists, after surrounding spaces
and tabs are removed. To keep diagnostics on one line, display carriage returns
and line feeds in file paths as `\r` and `\n`. Open the original path unchanged.

Too many arguments are not the fault of any source line, so that message has no
position: `runtime error: this program needs 2 arguments, but was given 3`. Counts
read `no arguments` and `1 argument` where they apply. The message for too few
arguments ends with `but was given none` when there are none.

## Decisions

### D1. Which inputs

1. **Command-line arguments and one text file (recommended).** The cutoff is one
   value, which suits an argument. The roster is a table, which suits a file.
   Taking the file's path as an argument lets one executable report on several
   classes.
2. A text file only, with its path in the source. Smaller, but the cutoff still
   needs a source edit, and a built executable is tied to one path.
3. Arguments only. A roster of thirty students does not fit a command line.
4. Ask the user to type values while the program runs. Friendlier when an
   executable is opened with a double-click, but it needs prompts and retry
   rules, and makes repeated runs slow. It can be added later as another source.

### D2. Wording

1. **A statement: `read passing_score from argument 2 as Integer`
   (recommended).** It reads as an instruction in both spellings. A reviewer can
   find every input by looking for lines that start with `read`. The cost
   is a new way to declare a name, as `Save as` already is.
2. An expression: `let passing_score = read Integer from argument 2`. Names are
   still introduced by `let`, but the sentence form becomes
   `Let passing_score be read Integer from argument 2.`, which is hard to read.
   It also needs grouping rules.
3. Functions: `let passing_score = integer(argument(2))`. Familiar to
   programmers, but it nests operations from the inside out and hides that the
   program depends on something outside it.

`argument` is a technical word, but it is the usual term in command-line help and
Langible's own messages already use it. Whether `input 2` reads better is a
question for the reader session.

### D3. Where a read may appear

1. **Top level only, outside every block (recommended).** Every input is visible
   without tracing branches, and the number of needed arguments is known when
   the program is compiled. It also keeps functions free of outside effects, as
   the [functions contract](functions-and-control-flow.md#selected-dependencies-and-effects)
   requires. Relaxing this later keeps existing programs valid.
2. Top-level blocks too, matching `show`. This allows an optional file, but a
   read in a loop could see a file change between rounds, and the argument count
   would no longer describe what a run needs.
3. Anywhere, including functions. This breaks the current rule that a function
   depends only on its parameters.

### D4. Types

1. **`Text` and `Integer` from arguments, and `Dictionary of Text to Integer`
   from files (recommended).** These are the three types the score report uses.
2. Also `List of Text` and `List of Integer` from files, one item per line. Useful
   for simple lists, but no current example needs them. A `List of Text` must
   also decide whether blank lines and surrounding spaces are data.
3. Read a file as lines of `Text`, and add operations that split text. More
   general, but every program would then repeat the line rules, and a bad score
   would no longer know which file line it came from.

### D5. Converting text to an integer

1. **Convert as part of the read (recommended).** The message can name the
   argument, or the file and line. The accepted digits match integer literals.
2. Add a separate conversion, such as `integer from text`. It would also work on
   text already in the program, but it cannot name the file line, and the score
   report does not need it. It can be added later with the same digit rules.

### D6. File layout

1. **`Ana, 72`, with quotes and extra commas rejected (recommended).** It is easy
   to type, and matches a two-column CSV export with simple names. Rejecting
   quotes keeps room to support them later without changing the meaning of any
   accepted file. The cost is that `Santos, Ana` cannot be a name yet.
2. Full CSV quoting. Accepts names with commas, but adds escape rules and line
   breaks inside a value.
3. `"Ana" to 72`, as in source. Consistent with dictionary literals, but no
   spreadsheet writes it, and it makes a roster keeper learn source syntax.
4. Option 1, but with blank lines as errors. Stricter, but a blank line holds no
   data to lose, and extra blank lines at the end of a file are common.

### D7. What a failure does

1. **Stop the program with a runtime error (recommended).** This matches
   arithmetic, list, and dictionary failures today, and does not depend on
   recoverable errors. See [later migration](#later-migration).
2. Add a fallback now, as in `read passing_score from argument 2 as Integer
   otherwise 80`. Convenient, but it must first settle whether the fallback
   also covers a malformed value. That belongs with recoverable errors.
3. Wait for recoverable errors before reading anything. This blocks the score
   report on roadmap milestone 4.

### D8. Message position

1. **Keep the source position, and name the file line in the message
   (recommended).** All positioned runtime errors keep one format, and the text
   names the place to fix.
2. Put the file first, as in `scores.txt:2: error: ...`. More direct for a person
   fixing the roster, but it drops the program position and adds a second format.
   The error message contract deferred by the
   [plain wording contract](plain-wording.md#d7-error-messages) can revisit this
   for all messages together.

### D9. Number of arguments

1. **Require the exact number, and check it before the first statement
   (recommended).** A forgotten argument produces no partial report. An extra
   one is often a path with spaces that was not quoted, and is reported as a
   count instead of being ignored. The cost is one message with no source
   position.
2. Ignore extra arguments, and report a missing one when its `read` runs. This
   needs no new message format, but hides extra values and can leave a partial
   report on screen.

### D10. Passing arguments through `run`

1. **Everything after the source path belongs to the program (recommended).** The
   command matches the way a built executable is started. Any future option for
   `run` itself must come before the source path.
2. Require `--` first, as this project's `cargo run` commands do. This separates the two sets of options
   more clearly, but `run` has no options of its own, and the marker is one more
   thing to forget.

### D11. File encoding

1. **UTF-8 only, with an optional byte order mark (recommended).** This matches
   source files. A file in another encoding fails with advice.
2. Try the Windows code page when UTF-8 fails. More files would open, but the same
   file could give different names on two machines, with no warning.

### D12. Relative paths

1. **Start from the folder the program runs in (recommended).** This is how
   `langible` treats its own paths, and what people expect when they type a path
   on a command line.
2. Start from the source file's folder. Convenient for `run`, but a built executable
   can be moved, and has no source folder to use.

### D13. Examples

1. **Add a new example with its own roster file, and leave
   `examples/score-report.ngbl` as it is (recommended).** The reader session's
   tasks edit the cutoff and roster in that file.
2. Change the existing example. One file fewer, but it would invalidate
   the session tasks before anyone has tried them.

## Acceptance cases

The first three rows define files used by later rows. In each program, lines are
numbered from 1.

| Name | Content |
| --- | --- |
| `report.ngbl` | The three `Read` statements from the proposal, then the rest of the score report from `Let qualifying_scores` onward |
| `scores.txt` | The four lines from the proposal |
| `roster.ngbl` | `read scores from file "roster.txt" as Dictionary of Text to Integer`, then `show scores` |

### Successful programs

| Program and input | Expected output |
| --- | --- |
| `run report.ngbl scores.txt 80` | The score report's sample output |
| `run report.ngbl scores.txt 85` | Cutoff `85`, `{"Ben" to 91}`, total `1` |
| `run report.ngbl scores.txt 92` | Cutoff `92`, `{}`, total `0` |
| `build report.ngbl -o report.exe`, then `report.exe scores.txt 80` | Same as `run` |
| `check report.ngbl` with no `scores.txt` present | Succeeds with no output |
| `read x from argument 1 as Text`, `show x`, given `"two words"` | `two words` |
| The same program, given an empty argument | An empty line |
| The same program, given `--help`, then given `--` | `--help`, then `--` |
| `read x from argument 1 as Integer`, `show x`, given `-5`, `007`, and `" 72 "` in turn | `-5`, `7`, `72` |
| The same program, given `-9223372036854775808` | `-9223372036854775808` |
| `roster.ngbl` with an empty file, or only blank lines | `{}` |
| `roster.ngbl` with `Ana, 72` and `Ben,91`, using LF, CRLF, or both | `{"Ana" to 72, "Ben" to 91}` |
| The same file with and without a final line ending | Same output |
| The same file with a UTF-8 byte order mark | Same output |
| The same file with a blank line between entries | Same output |
| `roster.ngbl` with `Niño, 88` | `{"Niño" to 88}` |
| A file path with spaces and non-ASCII characters | File is read |
| Existing programs with bindings and functions named `read`, `file`, and `argument` | Same output as today |

### Runtime errors

Each case writes the message to standard error and exits one.

| Program and input | Exact diagnostic |
| --- | --- |
| `run report.ngbl` | `runtime error at 1:1: argument 1 for 'roster_file' is missing; this program needs 2 arguments, but was given none` |
| `run report.ngbl scores.txt` | `runtime error at 2:1: argument 2 for 'passing_score' is missing; this program needs 2 arguments, but was given 1` |
| `run report.ngbl scores.txt 80 85` | `runtime error: this program needs 2 arguments, but was given 3` |
| `run examples/hello.ngbl extra` | `runtime error: this program needs no arguments, but was given 1` |
| `run report.ngbl scores.txt eighty` | `runtime error at 2:1: argument 2 for 'passing_score' must be a whole number, but it is "eighty"` |
| `run report.ngbl scores.txt 72.5`, and likewise `+72` or `1,000` | The same message, quoting that value |
| `run report.ngbl scores.txt ""` | `runtime error at 2:1: argument 2 for 'passing_score' must be a whole number, but it is ""` |
| `run report.ngbl scores.txt 9223372036854775808` | `runtime error at 2:1: argument 2 for 'passing_score' is outside the signed 64-bit range: "9223372036854775808"` |
| `read x from argument 1 as Text`, given an argument with an unpaired UTF-16 surrogate | `runtime error at 1:1: argument 1 for 'x' is not valid Unicode text` |
| `run report.ngbl missing.txt 80` | `runtime error at 3:1: could not find the file 'missing.txt'; check the name and the folder the program runs in` |
| `run report.ngbl missing.txt eighty` | The argument 2 error, because that `read` comes first |
| `run report.ngbl . 80`, where `.` is a folder | Starts with `runtime error at 3:1: could not read the file '.': ` |
| `roster.ngbl` with a file that is not UTF-8 | `runtime error at 1:1: the file 'roster.txt' is not UTF-8 text; save it as UTF-8 and try again` |
| `roster.ngbl` with lines `Ana, 72` and `Ben, eighty` | `runtime error at 1:1: line 2 of 'roster.txt' must have a whole number after the comma, but it has "eighty"` |
| Lines `Ana, 72` and `Ben,` | `runtime error at 1:1: line 2 of 'roster.txt' must have a whole number after the comma, but it has ""` |
| Lines `Ana, 72`, a blank line, and `Ben 91` | `runtime error at 1:1: line 3 of 'roster.txt' must have text, one comma, then a whole number` |
| Line `, 72`, or line `Santos, Ana, 72` | `runtime error at 1:1: line 1 of 'roster.txt' must have text, one comma, then a whole number` |
| Line `"Santos, Ana",72` | `runtime error at 1:1: line 1 of 'roster.txt' has a double quote, which is not supported` |
| Line `Ana, 9223372036854775808` | `runtime error at 1:1: line 1 of 'roster.txt' has a number outside the signed 64-bit range: "9223372036854775808"` |
| Lines `Ana, 72`, `Ben, 91`, and `Ana, 80` | `runtime error at 1:1: line 3 of 'roster.txt' repeats "Ana" from line 1` |
| `show "start"` before a read of a missing file | `start` on standard output, then the file error |
| `show "start"` before a read of a missing argument | The argument error, with no output |

### Check errors

Each case fails in `check`, at the position shown, with the usual
`path:line:column: error:` prefix.

| Source | Position and message |
| --- | --- |
| `read x from argument 0 as Integer` | 1:22, `argument positions start at 1` |
| `read x from argument n as Integer` | 1:22, `expected a position such as 1 after 'argument'` |
| `read x from "a.txt" as Text` | 1:13, `expected 'argument' or 'file' after 'from'` |
| `read x from file 5 as Dictionary of Text to Integer` | 1:18, `expected text, found integer` |
| `read x from argument 1` | 1:23, `expected 'as' and a type after the input` |
| `read x from argument 1 as Boolean` | 1:27, `an argument can be read as Text or Integer` |
| `read x from file "a.txt" as Text` | 1:29, `a file can be read as Dictionary of Text to Integer` |
| `read x from argument 1 as Text` inside an `if` block or function | At `read`, `read is only allowed at top level, outside blocks and functions` |
| `read x from argument 1 as Text`, then `set x to "b"` | 2:5, the existing immutable-binding error |
| `let x = 1`, then `read x from argument 1 as Text` | 2:6, the existing duplicate-name error |
| `Read x from argument 1 as Text` with no period | 1:31, the existing `expected '.' after the sentence` |

## Migration

Existing `.ngbl` programs keep their meaning. One command changes: today,
`langible run hello.ngbl extra` is a usage error with exit code two. Under D9 and
D10 it compiles, then reports that the program needs no arguments, with exit code
one. The `run` case in the usage-error test in `tests/cli.rs` asserts the old
behavior. It is superseded by this contract, and moves to a new test of the count
message. This is a specification change, not a relaxation to hide a failure.

### Later migration

Recoverable errors belong to [roadmap](../roadmap.md) milestone 4 and have their
own draft. This contract is meant to fit them without changing its programs:

- A `read` with no handler keeps stopping the program with the messages above.
  Handling a failure is an addition that a program asks for.
- Each row of the failure table is a distinct kind of failure. The rows after the
  first can become the cases of a typed error, with the path, line number, and
  text as its data.
- The argument count check runs before any statement, so no statement can handle
  it. An optional argument would need its own form, which exempts that position
  from the check.

This contract does not choose the syntax for either.

## Implementation notes

- **Lexer:** No change.
- **Parser and syntax tree:** A new statement at the start-of-statement position,
  in both spellings. The expression grammar does not change, so expression nesting
  and stack use are unaffected.
- **Checker:** Declares the binding, requires a `Text` path, checks the type
  allowed for each source, and finds the highest argument position.
- **Generated code:** Needs helpers for the argument count, integer conversion, and
  file lines. `_NgblError` always carries a position today, so the count message
  needs a path of its own. Rust's `env::args` panics on invalid Unicode, so the
  helpers need `args_os`. Rust's integer parsing accepts a leading `+`, so `+72`
  must be rejected separately.
- **CLI and driver:** `run` accepts and forwards native operating-system
  arguments, and its usage line changes. The driver already leaves the current
  folder unchanged for the program. `build` needs no driver change.
- **Text values:** Generated text is `&'static str`, and list and dictionary
  helpers copy it freely. Text read at run time can keep that type if it is
  kept in memory until the program ends, for example with `String::leak`. Under D3
  each read runs at most once, so the memory held is limited by the size of
  the inputs. This does not change what a program can observe, so it is not a
  language decision. Changing text to an owned type would touch every helper that
  copies items, with no visible benefit here. Reconsider this if D3 option 2 or
  3 is chosen, because a read in a loop would hold more memory each round.
- **Boundaries:** The frontend library still has no process or filesystem
  dependency. Only the generated program opens input files. It runs with the
  permissions of the person who starts it, and there is no sandbox.
- **Performance:** No claim is made for large files. The ordered dictionary's
  index can find repeated names. Keep their original file line numbers separately
  because blank lines count toward file positions.

The [compiler architecture](../architecture/compiler.md),
[commands](../development/commands.md), and
[verification guidance](../development/testing.md) need updates when this is
implemented.

## Out of scope

Optional arguments and fallbacks, named arguments and options, generated help
text, prompts and standard input, environment variables, writing files, listing
folders, network access, reading lists or other dictionary types, splitting or
joining text, converting text already in a program, header lines, quoted CSV cells,
separators other than a comma, other encodings, and handling a failed read inside
the program.

## References

- Rust standard library, [`std::env::args`](https://doc.rust-lang.org/std/env/fn.args.html)
  and [`args_os`](https://doc.rust-lang.org/std/env/fn.args_os.html) (panic on
  invalid Unicode, and the alternative).
- Rust standard library, [`String::leak`](https://doc.rust-lang.org/std/string/struct.String.html#method.leak).
- Microsoft Support, [Opening CSV UTF-8 files correctly in Excel](https://support.microsoft.com/en-us/office/opening-csv-utf-8-files-correctly-in-excel-8a935af5-3416-4edd-ba7e-3dfd2bc4a032)
  (byte order marks in UTF-8 CSV files).
