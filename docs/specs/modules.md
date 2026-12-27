# Modules

Status: implemented language contract, 2026-12-27. The creator approved the
recommended option of each decision, D1 to D8, before implementation.
`tests/modules.rs` and `tests/source_files.rs` encode the acceptance cases below. The
[roster example](../../examples/roster/report.ngbl) is the worked example.

This contract extends the [functions and control-flow contract](functions-and-control-flow.md)
and the file rules of the [first compiler contract](first-compiler.md). It is the
last of three contracts for [roadmap milestone 4](../roadmap.md#4-model-larger-programs-and-typed-errors),
after [named records](records.md) and [recoverable errors](recoverable-errors.md).

## Problem

A Langible program is one file. Two programs that need the same function must each
hold a copy, and a correction to one copy does not reach the other. A long program
cannot be split into parts that a reader can review one at a time.

## Evidence

No study of module wording was reviewed, so the wording below is a hypothesis for a
later [reader session](../development/reader-session.md). The proposal rests on
rules the project already has.

- Functions cannot read top-level bindings, so a function behaves the same whichever
  file it is in.
- A signature lists everything a function needs. A `use` line does the same for a
  file.
- Go rejects packages that import themselves, directly or through others.

## Worked example

This program shares a record type between two files, handles a recoverable error,
and is the common example for all three contracts.

`people.ngbl`:

```text
record Student
    name: Text
    score: Integer
end record

record MissingStudent
    name: Text
end record

function find_student(wanted: Text, students: List of Student) returns Student or fails with MissingStudent
    for each student in students
        if name of student is wanted
            return student
        end if
    end for
    fail with MissingStudent(name: wanted)
end function
```

`report.ngbl`, in the same folder:

```text
use Student, find_student from "people.ngbl"

let students = [
    Student(name: "Ana", score: 72),
    Student(name: "Ben", score: 91)
]

for each wanted in ["Ben", "Zed"]
    try find_student(wanted, students) as student
        show student
    otherwise as problem
        show "No student has this name"
        show name of problem
    end try
end for
```

`langible run report.ngbl` prints:

```text
Student(name: "Ben", score: 91)
No student has this name
Zed
```

[Edits to this example](#edits-to-the-worked-example) produce the milestone's two
source diagnostics, an invalid import and a type mismatch.

## Proposal

| Form | Meaning |
| --- | --- |
| `use Name, name from "file.ngbl"` | Make these records and functions from that file available here |
| `Use Name, name from "file.ngbl".` | Sentence form of the same line |

The file given to `langible` is the **start file**. A file named by a `use` line is
a **used file**.

## Rules

### Files

- Each file is one module. It has no name of its own beyond its file name.
- The text after `from` is a path relative to the folder of the file that contains
  the `use` line. Folders are separated by `/` on every platform, and `..` means the
  parent folder, as in `"../shared/people.ngbl"`.
- `..` removes the folder written before it, so `"shared/../people.ngbl"` is
  `"people.ngbl"`. This is decided from the text, before looking at the disk, so it
  is the same on every platform. `.` and repeated `/` have no effect.
- The path ends in a file name with the lowercase extension `.ngbl`. Absolute paths,
  a drive such as `C:` in any part, and paths containing `\` are check errors. A line
  break or tab in the path gives the same error as `\`, because it usually comes from
  text such as `"shared\names.ngbl"`, where `\n` is an escape.
- Used files follow the existing source rules: UTF-8, LF or CRLF, and an optional
  byte order mark.
- Paths that reach the same file on disk name the same module. A file used by
  several others is read once, and its records have one type everywhere. The system
  decides what is the same file, so on Windows `"People.ngbl"` and `"people.ngbl"`
  are one file, and a symbolic link is the file it points to. Two hard links to one
  file count as two files.
- Paths written in a file reached through a symbolic link start from the folder of
  the link, not the folder of the file it points to.

### `use` lines

- `use` lines come before every other statement in a file. A `use` line anywhere
  else, including inside a block or function, gets the same error.
- A `use` line cannot continue on another line.
- Each line lists one or more names, separated by commas. Several lines can use the
  same file.
- A listed name must be a record or function declared at top level in that file.
  Names that the file itself brought in with `use` do not count.
- A listed name behaves as if it were declared in the current file. It cannot match
  another record, function, binding, or listed name there.
- A name can be listed and never used.
- `use` and `Use` keep their other uses as names, so a listed name can be `from`, as
  in `use from from "people.ngbl"`.

### What is visible

- Every top-level record and function can be used by other files, under D4.
- Only listed names are available. The used file's other names stay out of the way,
  and the current file can declare its own record or function with the same name.
- A function from a used file still reaches everything in its own file, including
  names that the current file did not list.
- Values keep their types across files. `report.ngbl` can read `name of problem`
  without listing `MissingStudent`, because it never writes that name. A name must be
  listed to write it in a type or to make a record.
- Two records with the same name from different files are different types. When both
  appear in one message, each name is followed by its file:
  `expected Student from "people.ngbl", found Student from "school.ngbl"`.

### Used files hold declarations

- A used file contains only `use` lines, records, and functions, under D5. Any other
  top-level statement is a check error at that statement. This includes `read` from
  the [external inputs contract](external-inputs.md), so every input of a program is
  in its start file.
- Because bindings are not shared, share a constant as a function without
  parameters: `function pass_mark() returns Integer`.
- A file of declarations is a complete program. `langible check people.ngbl` checks
  it directly.

### Cycles

Files cannot use each other, directly or through other files, and a file cannot use
itself. The error is reported at the path that closes the cycle.

### Finding files

- `langible check`, `build`, and `run` take one start file, as today. Every other
  file is found through `use` lines. The compiler does not scan folders or read a
  project file or environment variable.
- The folder the command is run from does not affect which files are found.
- `check` reads and checks every reachable file, including functions that are never
  called. `build` and `run` do the same, then compile one executable.
- Without `-o`, `build` names its output after the start file. The executable does
  not need any source file.

### Diagnostics

- An error in a source file keeps the format `<path>:<line>:<column>: error: <message>`,
  with the path of the file that contains the error. A used file's path is the start
  file's folder joined with the path to the used file, written in the platform's
  style.
- Every command still reports one error and stops. Files are read in the order of
  their `use` lines, each used file before the rest of the file that uses it. Syntax
  errors, missing files, cycles, and statements that a used file cannot contain are
  found while reading. Names and types are then checked, used files first.
- An error at a `use` line repeats the path as written there. Everywhere else, a used
  file is named by its path from the start file's folder, with `/` separators and
  `..` already removed where possible. If several paths reach the file, the first one
  read gives the name. The start file is named by its file name.
- With `--message-format json`, `file` holds the same path as the human output, and
  a suggested fix applies to that file.
- A runtime error in the start file keeps its current text. One in a used file names
  the file, as a path from the start file's folder with `/` separators, so an
  executable does not contain folder names from the machine that built it:

```text
runtime error at 5:5: integer overflow
runtime error in people.ngbl at 9:12: division by zero
```

### Names

`use`, `Use`, and `from` stay contextual. A statement is a `use` line only when `use`
or `Use` is its first word, which is a syntax error today.

## Decisions

Each decision lists the approved option first, in bold. The other options are
kept as the alternatives considered.

### D1. Import wording

1. **`use Student, find_student from "people.ngbl"`.** Plain words in reading order:
   what, then where.
2. `import Student, find_student from "people.ngbl"`. Familiar to programmers, but
   "import" suggests copying data in, as spreadsheets use the word.
3. `from "people.ngbl" use Student, find_student`. Puts the file first, but `from`
   already starts a collection pipeline.

### D2. Naming the file

1. **A quoted path with its extension, relative to the current file.** A reader knows
   exactly which file to open, and moving a folder keeps its links working.
2. A bare name: `use find_student from people`. Shorter, but needs a rule for
   folders, and file names with spaces could not be used.
3. A path relative to the start file. Shared files would then mean different things
   in different programs.

### D3. Choosing names

1. **List each name.** Every name in a file is either declared there or listed at the
   top, so a reader can find its source without a tool. An unlisted name added to a
   used file later cannot clash.
2. Bring in everything: `use "people.ngbl"`. Shorter, but a reader cannot tell which
   file a name came from.
3. Qualify each use, as in `find_student from people(...)`. Always clear, but long,
   and a new form in every expression.

Two files that both declare `total` cannot both be listed. One must be renamed. A
renaming form, such as `use total as class_total from ...`, can be added later.

### D4. What other files can use

1. **Every top-level record and function.** No new word, and a small program does not
   need to hide its helpers.
2. Only declarations marked `shared`. States what a file promises to others, but adds
   a word to most declarations in a used file, and a missing mark is one more error to
   explain.

A later contract can add a mark that hides a helper without breaking existing files.
The reverse change would break them.

### D5. Statements in a used file

1. **Reject them.** A `use` line then only makes names available. Nothing runs or
   prints because a file was mentioned.
2. Skip them when the file is used. A file could then hold its own demonstration, but
   the same text would run or not depending on how the file is reached.
3. Run them once, before the start file. This allows setup, but the order of output
   then depends on the order of `use` lines.

### D6. Files that use each other

1. **Reject cycles.** Files can be read in one direction, each understood after the
   ones it uses. Shared parts move to a third file.
2. Allow them. Files of declarations could support this, since functions can already
   call forward, but readers would have no place to start. Allowing cycles later would
   not break programs.

### D7. Runtime error locations

1. **Name the file only when it is a used file.** Every single-file program keeps its
   exact output.
2. Always name the file: `runtime error in report.ngbl at 5:5`. Uniform, but it
   changes every existing runtime error and the tests that check them.
3. Never name the file. Two files both have a line 5, so the position is ambiguous.

### D8. Finding files

1. **Only through `use` lines from the start file.** The program is exactly what its
   text says.
2. Add a project file that lists sources and folders. Useful for packages, which the
   [roadmap](../roadmap.md#9-prepare-stable-releases-and-tooling) places later.

## Acceptance cases

### Edits to the worked example

Each row changes one thing in the worked example and runs `langible check report.ngbl`
from the folder that holds both files.

| Edit | Expected diagnostic |
| --- | --- |
| None | No output, exit code zero |
| Line 1 of `report.ngbl` names `"peple.ngbl"` | `report.ngbl:1:32: error: cannot find file 'peple.ngbl'` |
| Line 1 of `report.ngbl` lists `find_studnt` | `report.ngbl:1:14: error: 'people.ngbl' has no record or function named 'find_studnt'` |
| Line 1 of `report.ngbl` lists only `Student` | `report.ngbl:9:9: error: unknown function 'find_student'` |
| Line 1 of `report.ngbl` lists only `find_student` | `report.ngbl:4:5: error: unknown record 'Student'` |
| Line 5 of `report.ngbl` has `score: "91"` | `report.ngbl:5:33: error: expected integer, found text` |
| Line 9 of `report.ngbl` calls `find_student(wanted, ["Ana"])` | `report.ngbl:9:30: error: expected List of Student, found text list` |
| Line 13 of `people.ngbl` is `return wanted` | `people.ngbl:13:20: error: expected Student, found text` |
| `show 1` added as line 18 of `people.ngbl` | `people.ngbl:18:1: error: a file that another file uses can only contain 'use', records, and functions` |
| `use pass_mark from "report.ngbl"` added as line 1 of `people.ngbl` | `people.ngbl:1:20: error: files cannot use each other: report.ngbl uses people.ngbl, which uses report.ngbl` |
| `function find_student() returns Integer` added as line 2 of `report.ngbl`, with a body | `report.ngbl:2:10: error: name 'find_student' is already declared` |
| `let limit = 80` added above line 1 of `report.ngbl` | `report.ngbl:2:1: error: 'use' lines must come before every other statement` |

Replacing lines 8 to 15 of `report.ngbl` with
`show try find_student("Zed", students) otherwise fail` passes `check`. `run` then
reports this and exits with code one:

```text
runtime error at 8:6: unhandled failure: MissingStudent(name: "Zed")
```

### Paths and files

| Case | Expected outcome |
| --- | --- |
| Run the worked example from its parent folder, as `langible run reports/report.ngbl` | Same output |
| The same, with `"peple.ngbl"` on line 1 | `reports/report.ngbl:1:32: error: cannot find file 'peple.ngbl'` |
| A type error in `people.ngbl`, checked from the parent folder on Windows | The diagnostic starts with `reports\people.ngbl:` |
| `use a from "people.txt"` | `1:12: error: a used file must have the .ngbl extension` |
| `use a from "/people.ngbl"` or `use a from "C:/people.ngbl"` | `1:12: error: write the path to a used file from this file's folder, not from the top of the disk` |
| `use a from "shared\\people.ngbl"` | `1:12: error: separate folders with '/' in the path to a used file` |
| `use a from people` | `1:12: error: expected a file name in quotes after 'from'` |
| `use a from "shared\names.ngbl"` | `1:12: error: separate folders with '/' in the path to a used file` |
| `use a from "shared/C:/people.ngbl"` | `1:12: error: write the path to a used file from this file's folder, not from the top of the disk` |
| `use from "people.ngbl"` | `1:5: error: expected the names to use before 'from'` |
| `use a, from "people.ngbl"` | `1:8: error: expected the names to use before 'from'` |
| `use a "people.ngbl"` | `1:7: error: expected ',' or 'from' after a name to use` |
| A used file that is not valid UTF-8 | At the path in the `use` line: `error: source file 'people.ngbl' must contain valid UTF-8` |
| A used file that exists but cannot be read | At the path in the `use` line: `error: could not read 'people.ngbl': ` and the system's message |
| A file that uses itself, `report.ngbl` | At the path: `error: files cannot use each other: report.ngbl uses report.ngbl` |
| On Windows, `"people.ngbl"` and `"People.ngbl"` | One file |
| A missing file on line 1 and an unknown character on line 2 | The missing file |
| An error in a used file with `--message-format json` | The used file's path in `file` |
| Used file names with spaces and Unicode | Accepted |
| `build report.ngbl`, then delete both sources and run the executable | Same output |

### Programs across files

- `report.ngbl` and `people.ngbl` both use `Student` from a third file. A `Student`
  made in one is accepted by a function in the other.
- `"people.ngbl"` and `"../reports/people.ngbl"` reach one file, and give one
  `Student` type.
- Two files declare different records named `Student`. Passing one where the other is
  expected names both files.
- `report.ngbl` lists a function that calls an unlisted helper in `people.ngbl`, and
  declares its own function with the helper's name. Each file calls its own.
- Listing the same name twice reports that the name is already declared.
- A division by zero at line 9, column 12 of `people.ngbl`, reached from
  `report.ngbl`, reports
  `runtime error in people.ngbl at 9:12: division by zero`.
- A division by zero in `report.ngbl` reports today's text, without a file name.
- A recursive function in `people.ngbl`, called from `report.ngbl`, reaches the
  128-call limit at the same depth as in one file. The error names `people.ngbl`.
- The sentence form `Use Student, find_student from "people.ngbl".` gives the same
  result.
- Bindings named `use` and `from`, and every existing example and test, keep their
  behavior.

## Migration

No existing program changes meaning. Every file without a `use` line compiles as
today, with the same diagnostics and runtime errors.

## Implementation notes

- **Reading files.** The frontend library has no filesystem dependency, and that
  boundary should stay. The command-line layer can supply file contents while the
  frontend asks for the paths it finds in `use` lines. The public `compile` function
  takes one source text, so sharing files needs a new entry point. A long chain of
  files must not use one stack level per file.
- **Library entry points.** `compile` keeps its signature. It has no files, so a
  source with a `use` line that otherwise parses reports that its file cannot be
  found. `compile_files` takes the start file's name and text and a `SourceFiles`
  value, which identifies and reads the files that the frontend asks for. Its error
  is a `FileError`: the `Diagnostic`, the used file it belongs to, if any, and that
  file's text. `Diagnostic` itself does not change.
- **Parser.** Adds the `use` line and its placement rule. Each file is parsed on its
  own and has the full nesting budget.
- **Diagnostics.** A position holds a line and column. A diagnostic also needs to say
  which file it belongs to, and the command-line layer currently assumes the start
  file.
- **Checker.** Record and function identifiers become unique across files, while name
  tables stay per file. Used files are checked before the files that use them.
- **Code generation.** All files still become one generated Rust program and one
  `rustc` run. Runtime error helpers receive a file name for used files, written as
  escaped text data.
- **Stack frames.** Loading adds no work to the recursive parser, checker, or
  generator functions beyond carrying a file identity. Keep that identity out of
  their stack frames, for example as a field of the stage's state.

The [compiler architecture](../architecture/compiler.md#used-files) describes the
result.

## Order of work

Records come first. Recoverable errors need records for the failure they carry.
Modules need neither, and could be built earlier with functions alone, but the
worked example needs all three.

## Out of scope

Packages, version numbers, downloads, a project file, a standard library, hiding
declarations, renaming on use, sharing bindings, passing on names from another file,
checking that a path matches the letter case on disk, compiling files separately, and
reporting several errors at once.

## References

- The Go Programming Language Specification, "Import declarations": a package cannot
  import itself, directly or indirectly.
  <https://go.dev/ref/spec#Import_declarations>
