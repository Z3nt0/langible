<div align="center">
  <img src="docs/assets/langible.svg" alt="Langible" width="420">

[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE) [![Rust 1.96+](https://img.shields.io/badge/rust-1.96%2B-orange?logo=rust)](docs/development/setup.md) [![Status: early development](https://img.shields.io/badge/status-early%20development-yellow)](#status) [![Platform: Windows x64](https://img.shields.io/badge/verified-Windows%20x64-lightgrey)](#status)

[Getting started] | [Syntax] | [Examples] | [Documentation] | [Contributing]
</div>

[Getting started]: #try-it
[Syntax]: docs/specs/language-syntax.md
[Examples]: examples
[Documentation]: docs/overview.md
[Contributing]: CONTRIBUTING.md

**Code should be readable by the people who have to trust it.**

More code is now written with AI assistants, and more of the people approving it
are not full-time programmers. They still need to know what a program does, spot
what a change touches, and edit it without breaking something else. Most languages
are built for people who already read code all day: `=` both creates and changes
values, updates hide inside expressions, and a chain of symbols can filter, reshape,
and reorder a list in one line.

I started Langible to try the opposite. Its name combines **language** and
**legible**, pronounced **LAN-juh-buhl**, like *tangible*. The words say what is
happening:

- `let` names a value that stays the same. `var` names one that can change.
- A `var` changes only where you see `set name to value` or pass `change name` to a
  function, so every update is visible.
- `show` prints a value.
- Collection steps read top to bottom, like `keep where`, `transform each`,
  `take`, and `sort ascending`, and run in the order they are written.
- `end` closes a block, so indentation alone never changes what a program means.
  Optional labels such as `end if` and `end for` are checked by the compiler.

Readable doesn't have to mean slow. The compiler turns `.ngbl` source into Rust and
uses `rustc` to build native executables. In the latest
[performance baseline](docs/development/performance.md), startup and arithmetic kept
up with handwritten Rust, while searches, dictionaries, pipelines, and recursive calls
took between 1.7 and 2.8 times as long. Whether Langible is
actually easier to read, review, and safely edit has not been tested with users yet.

## What it looks like

This runs today:

```text
let greeting = "Hello, Langible!"
var message = "Before"
set message to greeting
show message
```

The sentence form of a collection pipeline looks like this:

```text
Let scores be [72, 91, 84].

From scores:
    Keep scores of at least 80.
    Add 5 to each score.
    Save as adjusted.
End.

Show adjusted.
```

This prints `[96, 89]`. The [numbers and collections contract](docs/specs/numbers-and-collections.md#sentence-syntax)
defines the sentence form and its naming rules.

Typed functions and control flow run too:

```text
function passing_total(scores: List of Integer) returns Integer
    var total = 0
    for each score in scores
        if score >= 80
            set total to total + score
        end if
    end for
    return total
end function

show passing_total([72, 91, 84])
```

This prints `175`. Functions use only their inputs and their own local values, and
cannot `show`, so everything a function depends on appears in its first line. The
[functions and control-flow contract](docs/specs/functions-and-control-flow.md)
defines scopes, return checking, and recursion limits. The
[syntax direction](docs/specs/language-syntax.md) lists the broader decisions still open.

[Dictionaries](docs/specs/dictionaries.md) keep entries in insertion order.

```text
var scores = dictionary "Ana" to 91, "Ben" to 78 end
set scores to scores adding "Cai" as 85
show lookup "Cai" in scores otherwise 0
```

This prints `85`. If the name is missing, the lookup returns `0`.

[Records](docs/specs/records.md) group values that belong together.

```text
record Student
    name: Text
    score: Integer
end record

var ana = Student(name: "Ana", score: 91)
set score of ana to 95
show ana
```

This prints `Student(name: "Ana", score: 95)`.

A function can [fail](docs/specs/recoverable-errors.md), and each call says what
happens then.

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

try score_for("Zed", dictionary "Ana" to 91 end) as score
    show score
otherwise as problem
    show name of problem
end try
```

This prints `Zed`. A call that could fail without `try` is reported before the
program runs.

A program can [use other files](docs/specs/modules.md). Each name it needs is listed.

```text
use Student, find_student from "people.ngbl"
```

The [roster example](examples/roster/report.ngbl) shares a record and a function
that can fail between two files.

A function can [change a caller's value](docs/specs/ownership.md) only when both sides
say so.

```text
function add_visitor(change visitors: List of Text, name: Text) returns Integer
    set visitors to visitors adding name
    return length of visitors
end function

var visitors = ["Ana"]
show add_visitor(change visitors, "Ben")
show visitors
```

This prints `2`, then `["Ana", "Ben"]`. The same contract adds
[resource records](examples/tickets.ngbl), which have one owner at a time. Using one
after it was given away is reported before the program runs.

## Status

The compiler supports text, checked signed 64-bit integers, arithmetic and integer
comparisons, `let`/`var` declarations, type-preserving `set` updates, and `show`.
Eager integer lists support `keep where`, `transform each`, `take`, and
`sort ascending`, with `end` closing each pipeline. Inputs and duplicates are
preserved unless a stage explicitly removes occurrences. A list can
[add an item](docs/specs/list-updates.md) at the end and read or remove its
first or last item. Lists can also [hold text](docs/specs/text-lists.md), such as
place names in a graph. [Named records](docs/specs/records.md) hold fields of
different types, and lists and dictionaries can hold records. A function can declare
a [recoverable error](docs/specs/recoverable-errors.md), and every call to it uses
`try` to handle the failure, replace it with a fallback, or pass it on. A file can
[use records and functions](docs/specs/modules.md) from other files. A function can
update a caller's list, dictionary, or record through a
[`change` parameter](docs/specs/ownership.md). A `resource record` is never copied: it is
looked at, changed, given away, or released, and the compiler checks every path.
Releasing one has no visible effect yet, because no resource holds a file or anything
else outside the program.

Top-level [`read` declarations](docs/specs/external-inputs.md) accept text or
integer arguments and load UTF-8 files into ordered dictionaries of names and
integer values.

`true`/`false` with short-circuit `and`, `or`, and `not`; equality written as
[`is` and `is not`](docs/specs/plain-wording.md) for integers, text, and Booleans;
`if`/`else if`/`else`, `while`, `repeat N times`, and
`for each` blocks with lexical scopes; and typed value functions with checked returns,
forward calls, and recursion up to 128 active calls are also supported.

Fractions, functions without a result, top-level constants inside functions,
and mutable list items remain unimplemented. Windows x64 is the first verified platform.

## Try it

To install the `langible` command on Windows x64, follow the
[developer preview](docs/development/developer-preview.md). To run the examples
from a checkout without installing it, you need Rust 1.96 or later and a native
linker:

```sh
cargo run --locked --offline -- check examples/hello.ngbl
cargo run --locked --offline -- run examples/hello.ngbl
cargo run --locked --offline -- run examples/numbers.ngbl
cargo run --locked --offline -- run examples/collections.ngbl
cargo run --locked --offline -- run examples/sentence-pipeline.ngbl
cargo run --locked --offline -- run examples/functions.ngbl
cargo run --locked --offline -- run examples/dictionaries.ngbl
cargo run --locked --offline -- run examples/student-roster.ngbl
cargo run --locked --offline -- run examples/missing-student.ngbl
cargo run --locked --offline -- run examples/tickets.ngbl
cargo run --locked --offline -- run examples/roster/report.ngbl
```

The [example](examples/hello.ngbl) updates a text binding and prints:

```text
Hello, Langible!
```

For a complete example, run the [score report](docs/specs/score-report.md) and
edit its cutoff to see how the results change.

The [file-based report](examples/score-report-from-file.ngbl) takes a
[roster](examples/scores.txt) and a required cutoff. Try changing `80` to `85`
on the command line to see only Ben qualify.

```sh
cargo run --locked --offline -- run examples/score-report-from-file.ngbl examples/scores.txt 80
```

On Windows, build and execute a standalone binary:

```powershell
cargo run --locked --offline -- build examples/hello.ngbl -o target/hello.exe
.\target\hello.exe
```

Existing output files are never overwritten; use a new output name for another
build. `check` validates without invoking `rustc`. `run` compiles in a
temporary directory and [reuses the executable](docs/architecture/compiler.md#executable-cache)
while the program is unchanged.

Rewrite a program in the standard layout, or get errors as JSON for an editor:

```sh
cargo run --locked --offline -- format examples/hello.ngbl
cargo run --locked --offline -- check examples/hello.ngbl --message-format json
```

`format` changes only spaces and line breaks. The
[formatter and editor diagnostics contract](docs/specs/formatter-and-editor-diagnostics.md)
defines the layout and the JSON fields.

## Project documents

- [Overview and project structure](docs/overview.md)
- [Roadmap](docs/roadmap.md)
- [Language capability checklist](docs/development/checklist.md)
- [Initial scope](docs/specs/initial-scope.md)
- [Selected syntax direction and intended examples](docs/specs/language-syntax.md)
- [First compiler contract](docs/specs/first-compiler.md)
- [Numbers and collections contract](docs/specs/numbers-and-collections.md)
- [Dictionary contract](docs/specs/dictionaries.md)
- [Record contract](docs/specs/records.md)
- [Recoverable errors contract](docs/specs/recoverable-errors.md)
- [Module contract](docs/specs/modules.md)
- [Ownership contract](docs/specs/ownership.md)
- [Formatter and editor diagnostics contract](docs/specs/formatter-and-editor-diagnostics.md)
- [Compiler architecture](docs/architecture/compiler.md)
- [Developer preview](docs/development/developer-preview.md)
- [Local setup](docs/development/setup.md)
- [Available commands](docs/development/commands.md)
- [Verification](docs/development/testing.md)
- [Performance baseline](docs/development/performance.md)
- [Agent and contributor instructions](AGENTS.md)

## Contributing

Contributions are welcome. Read the [contributing guide](CONTRIBUTING.md) before
opening a pull request; language changes start as an agreed contract, not code.
Everyone taking part is expected to follow the [code of conduct](CODE_OF_CONDUCT.md).

## License

Langible is available under the [MIT License](LICENSE).
