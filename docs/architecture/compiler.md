# Compiler architecture

## Selected stack

The accepted choice is recorded in [ADR 0001](../adr/0001-rust-native-compiler.md).

One Rust 2024 Cargo package implements the compiler and CLI. Rust 1.96 is the
minimum version. It has no third-party dependencies. Cargo.lock is versioned.
Windows x64 with the MSVC toolchain is the first verified target.

The compiler emits Rust source and invokes the installed `rustc` to create a native
executable. This reuses Rust's backend and linker integration while the language
is small. Building requires Rust and a native linker. Generated executables do not
need the Langible compiler or an installed Rust toolchain to execute. This does not
promise static linking of operating-system libraries.

Direct LLVM integration is deferred. Rust generation constrains lowering and adds
compiler invocation overhead; it does not prove runtime parity with handwritten
Rust. Langible's source contracts remain authoritative rather than inheriting every
Rust syntax or semantic rule.

## Boundaries

| Module | Responsibility |
| --- | --- |
| `main` | Parse CLI arguments, read UTF-8 source, find and read used files, render user-facing errors; run the compiler on a sized-stack thread |
| `files` | Follow `use` lines from the start file, resolve paths, find cycles, and order the parsed files |
| `lexer` | Recognize tokens and retain source positions |
| `parser` | Produce source statements, blocks, and expressions; check `end` labels and function-only statements |
| `formatter` | Lay out the original tokens from the parser's layout marks, and check the result |
| `validate` | Resolve names and function signatures, infer types, enforce lexical scopes, binding updates, return coverage, declared failures, marks, and where resources can be |
| `ownership` | Follow resources through blocks, loops, and errors, and reject a use after a resource was handed over |
| `codegen` | Emit Rust functions and statements from validated input, escaping text as data |
| `prelude` | Select the runtime helpers that a generated program needs |
| `driver` | Stage files, invoke `rustc`, publish outputs, execute on `run`, clean up |
| `cache` | Store and validate executables that `run` can reuse |
| `cleanup` | Remove staging directories, retrying while Windows briefly locks a finished program |
| `diagnostic` | Structured source diagnostics shared by frontend stages |
| `format_file` | Replace a source file with its formatted text through a temporary file |
| `json_diagnostics` | Write a diagnostic and its suggested fix as one line of JSON |

The frontend library has no process or filesystem dependency. It asks for used files
through the `SourceFiles` trait, which `main` implements. `format_file` and
`json_diagnostics` belong to the CLI, not the library. The driver consumes only
validated generated source. `check` and `format` use the frontend without invoking
a backend. No source program is executed during `check` or `build`.

Validated expressions carry text, integer, Boolean, list, dictionary, or record types. Generated
scalars use `&'static str`, `i64`, or `bool`. Integer lists use
`Vec<i64>`. Referenced lists are copied when an owned value is needed. Display,
length, and indexed reads borrow existing lists. A [list position](../specs/list-access.md)
is converted from a one-based integer to a checked slice index. Updating a `var`
changes its binding without changing another binding's snapshot. Resource records are
never copied, as the [ownership check](#ownership-check) describes.

A nonempty list containing only integer or text literals copies a constant
slice into a fresh vector. This lets Rust compile a large literal as data
while preserving an independent list on every evaluation. If any item needs
evaluation, the generator keeps the entire list in expression order using
`vec!` so checked operations can report the first error at its source position.
Empty lists keep their explicit element type.

The generated file includes only the runtime helpers its program needs, so
`rustc` does not check the rest. `prelude` splits the helper source at blank lines
and starts from the names in the program. It keeps each function, type, or trait
that is named, and each trait whose method is called, then repeats with the names in
the kept helpers. An `impl` block is kept when every helper type and trait on its
first line is in use. An `impl` without a trait must also have a method that is
called. The helpers for reading arguments and files, and the display code for each
record, follow the same rules. Text in a program can keep an unused helper but
cannot remove a needed one. Separate helpers with one blank line, and put no blank
lines inside a helper. Put methods that are not always needed together in separate
`impl` blocks.

[Dictionaries](../specs/dictionaries.md) store typed key-value pairs in insertion
order in a vector. A [hash map](https://doc.rust-lang.org/std/collections/struct.HashMap.html)
maps each key to its vector position for expected constant-time searches. Adding
appends a pair and changing replaces its value in place. [Removal](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.remove)
shifts later pairs left and updates their positions, which takes linear time in
the worst case. Display and iteration use the vector, so a loop that needs a
snapshot copies only the pairs.
Lookups and membership borrow named dictionaries. A lookup copies the selected
value and evaluates its fallback only on a miss. The validator checks
duplicate literal keys. Generated code checks computed collisions and invalid
updates at the source position, with escaped text keys in errors.

A [record](../specs/records.md) lowers to a Rust structure named from its
identifier, with one numbered field per declared field. Source names appear only
in the text that displays the record. The parser assigns the identifier when it
first reads a record name, which keeps types copyable, and the validator rejects
an identifier that has no declaration. The validator writes type labels, because
a record's label comes from the declaration table. It also decides whether
`length of` reads a list length or a field.

Lists, dictionaries, and records are values in the source language. Generated code skips a
copy only where a program cannot observe the difference:

- Function parameters borrow the caller's list, dictionary, or record. The caller's
  value cannot change during the call, because a name passed with `change` cannot appear
  twice in one expression.
- A `change` parameter is a Rust `&mut`, so the function updates the caller's value in
  place. The in-place updates below work through it too.
- `set d to d adding ...`, `changing`, or `removing` changes the stored dictionary
  directly. The key and value are evaluated first because both can read the old
  dictionary. An update from another binding, or a chain of updates, copies once.
  [List updates](../specs/list-updates.md) work the same way: `set queue to queue
  adding ...` evaluates the value, then pushes it onto the stored list, and
  `removing first item` or `removing last item` removes in place. A list field
  follows the same rule in `set marks of ana to marks of ana adding ...`.
- Reading a field of a named record copies only that field. Display, length, and
  item reads borrow a list field.
- `for each` borrows a named source unless the loop body, including nested blocks,
  updates that binding or one of its fields, or passes it with `change`. In that case
  the loop keeps its own snapshot. A loop over a list field always copies the list.
- Returning a local list, dictionary, or record moves it out of the function. Returning a
  parameter copies it, except a `give` parameter, which moves.

Other uses that need an owned value, such as `let copy = scores` or the source of a
pipeline, still copy. Reading a record from a list copies the whole record, even
when only one of its fields is used.

Arithmetic lowers to checked integer methods, with explicit zero checks for division
and remainder. Failure helpers return source-positioned errors through generated
code rather than panicking. List display uses explicit separators, not Rust
debug formatting. A [text list](../specs/text-lists.md) is a
`Vec<&'static str>`, because text values are static string slices, and the list
helpers are generic over the item type. Text items display with quotes and
escapes, as in dictionaries and records. These decisions implement the
[numeric/list contract](../specs/numbers-and-collections.md).

Each query source is evaluated once. Filtering and transformation each reserve
space for as many items as enter that stage. This avoids growing the output
vector, though a selective filter can leave unused capacity. The loops still
run separately, retaining written order, duplicates, and error timing. Taking
items truncates the current vector and sorting remains stable. Each query item has a
unique binding ID scoped to its per-item expressions; after transformation it
denotes the next stage's value. No optimizer reorders these operations. Source AST
depth and parser recursion are bounded to reject excessive expression nesting.
The parser lowers a [sentence pipeline](../specs/numbers-and-collections.md#sentence-syntax)
to the same collection expression, bound by a fixed declaration. It checks that
the names in the stages agree with the source's spelling. The lowered item name
cannot be written in source, so the sentence introduces no visible item binding.

Functions implement the [functions and control-flow contract](../specs/functions-and-control-flow.md).
Signatures are collected before any body is validated, so calls may precede a
declaration. Function bodies are validated with a fresh scope stack that excludes
top-level bindings. The parser rejects `show`, nested functions, and top-level
`return` by position. Return coverage is conservative: a `return`, or an `if` whose
branches all return and that ends with `else`, ends a path; loops never do. This matches Rust's divergence
analysis, so generated functions need no fallback value.

The parser maps [sentence statements and comparisons](../specs/functions-and-control-flow.md#sentence-syntax)
to the existing syntax tree. Both spellings use the same type checks, scope
rules, and code generation.

Each Langible function lowers to a Rust function returning `Result`. A trailing
`_depth` argument counts active calls; each call site checks it before entering
the callee and reports a source-positioned error beyond 128. Arguments are
evaluated left to right before that check. An `if`/`else if` chain is one statement holding
sibling branches, so it lowers to a flat Rust `else if` chain and consumes one
nesting level at any length. `for each` stores its source in a local
before looping, which gives the snapshot rule. `and`/`or` lower to Rust's
short-circuiting operators.

A function that can [fail](../specs/recoverable-errors.md) lowers to a Rust function
returning `Result<Result<T, R>, _NgblError>`, where `R` is the structure of its failure
record. The outer `Err` is a runtime error, which every call still passes on with `?`,
so `try` only ever sees the inner result. A `try` expression or block matches on that
inner result. The validator decides where a failure goes: `fail with` and
`otherwise fail` return it from the enclosing function, or at top level turn it into a
runtime error at their source position. Failures add no runtime helper of their own.
The display code of a record is kept only when the program shows it or its failure can
stop the program.

A runtime error, `_NgblError`, keeps its line, column, and message as separate fields
and formats the report only when `main` prints it. Every checked operation returns a
`Result` that carries this type, so its size and the code that builds it sit on the
hot path: formatting the report where the error is made slowed arithmetic by about a
third, and a larger error slowed recursive calls. A line of zero marks a message that
is already a complete report, which the argument count check and `in_file` produce on
their error paths. The argument count check runs once, before the first statement, and
is marked `#[cold]` and `#[inline(never)]` so its code does not shift the layout of the
program's loops.

Blocks and expressions share one 128-level nesting budget in the parser. Recursive
descent at that limit measured up to about 900 KiB of stack in debug builds, while the
Windows main thread provides 1 MiB. The CLI runs on a thread with a 16 MiB stack, so
bounded input cannot overflow it in either profile.
Library callers that pass maximally nested source must provide at least 1 MiB,
plus whatever their own calls use.

A function that recurses once per level pays for its stack frame up to 128 times,
and a debug build reserves space for the locals of every `match` arm at once. Keep
these frames small:

- The parser's `expression`, `primary`, `atom`, `word`, and `statement`, the
  validator's `expression`, `value`, and `statement`, and the generator's
  `expression` and `statements` only choose the next step. Put each new language
  form in its own `#[inline(never)]` function, so its locals occupy the stack only
  while that form is being compiled.
- Move checks and messages that surround a nested call into functions that return
  before the call.
- Pass nested expressions and large statements as boxes instead of moving them out
  in the dispatching function. `Read`, `ForEach`, `FieldUpdate`, `TryBlock`, and
  `Fail` are boxed in the syntax tree because they would enlarge every `Statement`
  or the frames that match on it.
- Build the part of a block that comes before its bodies in a function that returns
  first. `try_header` and `open_success_branch` do this for `try` blocks.

A [guard test](../development/testing.md#recursion-stack) compiles nested programs
with a 1 MiB stack and fails when these frames grow past it.

Checked arithmetic and stable-sort behavior were verified against the installed
Rust 1.96 standard-library documentation. The [performance baseline](../development/performance.md)
measures dictionary updates, eager stages, and call checks.

## Ownership check

This implements the [ownership contract](../specs/ownership.md). The rules that need no
flow analysis stay in the validator: whether marks match, whether a name can be changed,
where a resource can be, second mentions, and collection stages. `validate::marks` and
`validate::resources` hold them.

The other rules depend on the path that reaches a line. After a file passes every other
check, `ownership` lowers each function body and the top-level statements into basic
blocks, uses the blocks for checks, and drops them. The generator still works from the
validated tree. The [contract](../specs/ownership.md#d10-where-ownership-is-checked)
gives the reasons.

- `ir` defines the representation. A body has locals, blocks, and a list of open
  resources. Each operation keeps its source position: declare, read, change, assign,
  make, move to a local, hand over to a call, release, or `Check` for a step that can
  stop the program. A block ends in a jump, a branch, a return, or a failure.
- `lower` builds the blocks in evaluation order and decides where resources are
  released. Every `Check` and every early exit refers to the resources that are open at
  that point, as a linked chain from the innermost one outward. The chain is shared, so
  an error exit costs one number instead of a block of its own.
- `flow` finds the first problem in a body. It runs forward for what each name still
  holds and where it was lost, and backward for how long each view is used.
- `invariants` checks the lowering itself in debug builds: a local has a value on every
  path to its use, and every error exit releases each resource that is still held once.
  A failure there is a compiler defect.

If a file has several problems, the one with the earliest position is reported. A
release build skips the lowering when a program declares no resource record. A debug
build lowers every program, so the test suite covers the lowering with all programs.

The time grows with the number of resources multiplied by the number of blocks in one
body. A generated program with 1,500 resources and 6,000 blocks took 0.8 seconds to
check in release and 22 seconds in debug, where the invariants also run.

| Source | Generated Rust |
| --- | --- |
| `resource record` | A structure without `Clone` |
| `change` parameter and argument | `&mut` |
| `give` parameter and argument | The structure by value |
| `let seen = look name` | A shared reference |
| `release name` | `drop` |

Rust drops the remaining resources at the end of their blocks, which matches the order
in the contract. A resource record has no code to run on release, so that order is
checked on the representation and, in unit tests, against `rustc` with a `Drop`
implementation added to the generated structure. A program that passes `check` must
compile. An ownership error from `rustc` is a compiler defect.

## Used files

These implement the [module contract](../specs/modules.md). `compile` takes one source
text and reads no files. `compile_files` takes the start file and a `SourceFiles`
value with two functions:

- `identify` returns a value that is equal for two paths to the same file. `None`
  means the start file. `main` uses
  [`fs::canonicalize`](https://doc.rust-lang.org/std/fs/fn.canonicalize.html), which
  follows symbolic links and returns the letter case on disk under Windows.
- `read` returns the text of a file that was identified and not yet read.

Both receive a path from the start file's folder, with `/` separators and `..`
already resolved from the text. `main` joins that path to the folder of the start
file. The start file is identified only when a `use` line is found, so a program in
one file needs no extra filesystem access.

`files` keeps the files being read in a vector, not on the call stack. It parses one
`use` line, then reads that file completely before it continues. A file's own lexer
error waits until its `use` lines have been followed. A file that is reached again
while it is still in the vector closes a cycle.

Each file has its own parser and the full nesting budget. Files are finished in an
order where each used file comes before the files that use it. Record identifiers are
numbered in that order across the program, and the parser receives the identifiers of
the listed records before it reads the first statement, so types stay copyable. The
validator checks the files in the same order. It keeps one name table for the current
file and a list of the declarations of each finished file. A label names a record's
file only when a message holds two different records with the same name.

All files become one generated Rust program, so the [executable cache](#executable-cache)
sees every change in a used file that affects the program. A call into another file
adds that file's name to a runtime error that has none yet, with the `in_file`
helper. Files cannot form cycles, so an error without a name always comes from the
file of the called function. Calls within one file generate the same Rust as before.

A `FileError` holds a `Diagnostic`, the used file it belongs to, if any, and that
file's text, which JSON output needs to suggest a fix.

## Formatter and editor diagnostics

These implement the
[formatter and editor diagnostics contract](../specs/formatter-and-editor-diagnostics.md).
The syntax tree drops `end` labels, redundant parentheses, and original spellings,
so the formatter works on tokens. The lexer records each token's byte range, and the
parser records a `LayoutMark` for the roles that a token alone does not show:

| Role | Marked token |
| --- | --- |
| `OpenBody` | The line break after a construct's opening line |
| `CloseBody` | The `end`, `End`, `else`, `Else`, `otherwise`, or `Otherwise` that ends a body |
| `CallOpening` | The `(` of a call, including one after `try`, `quotient` or `remainder`, a new record, or a function declaration |
| `Negate` | A `-` that negates one value |
| `ItemSeparator` | A `,` between list items, call arguments, or the values of a new record |

The parser decides these roles because names such as `if` and `dictionary` are
contextual. It records marks only for `format`. Marks appear in source order, at most
one per token. A new construct with a body, a call-like `(`, or a separator needs its
mark, or `format` gives it the wrong indentation or spacing. A `use` line needs no
marks, because it has no body and cannot continue on another line. The checks below compare
tokens, so they do not catch that. `closes_block` marks the end of every statement
block and record declaration.

Before returning, the formatter lexes its result, compares every token's kind and
spelling with the original, and parses the result. It also requires every mark to be
used and every body and bracket to be closed. A mismatch is an internal formatter
error, and the file stays unchanged.

`format_file` writes the result to a new file beside the resolved target, copies the
permissions, checks that the source has not changed since it was read, and renames
the new file over the target. The rename creates a new file, so other hard links keep
the old text. On Windows only the read-only attribute is copied. The replacement
inherits its access control list from the directory.

JSON output uses the same `compile_files` call and `Diagnostic` as human output, so
positions and messages cannot differ. The rejected `==` and `!=` have their own
`Diagnostic` variant, which is the only one that produces a fix.

## Files and processes

The parser accepts [`read`](../specs/external-inputs.md) only at top level.
The validator declares a fixed binding, checks file paths as text expressions,
and records argument positions, names, and source locations in statement order.
The generator emits the maximum required position and the list of reads.
The executable counts native arguments before running statements, then checks
Unicode and converts integers at each read. Excess arguments have no source
position. `run` forwards native strings after the source path via
[`Command::args`](https://doc.rust-lang.org/std/process/struct.Command.html#method.args)
and inherits the working directory.

Only the executable opens input files, with the caller's permissions. It reads
each file as UTF-8, strips one leading BOM, and iterates
[`str::lines`](https://doc.rust-lang.org/std/primitive.str.html#method.lines).
The dictionary index detects repeated names. A parallel vector of physical line
numbers supplies the first occurrence in a diagnostic and is dropped after the
read. Argument and file integers share one strict decimal conversion.

The native argument vector and each file buffer live until exit. Borrowing
their text as static slices preserves the existing list, dictionary, and function
representations. Each read runs at most once. Allowing reads in loops would
require revisiting this memory cost.

Source and output paths use native operating-system path types. Processes receive
individual arguments through `std::process::Command`, without shell evaluation.
Generated Rust stays in an exclusively created staging directory. Build staging
is on the output filesystem, so a hard link can publish without overwriting an
existing path. Run staging is in the system temporary directory. Cleanup is
explicit, including failure paths, and cleanup errors are reported.

### Windows GNU linker

When Langible is built for `x86_64-pc-windows-gnu`, the driver asks `rustc` to
invoke its bundled `rust-lld` directly instead of going through GCC to GNU `ld`.
Both [`linker` and `linker-flavor=ld.lld`](https://doc.rust-lang.org/rustc/codegen-options/index.html#linker-flavor)
are stable options. LLD would reserve 1 MiB for the main thread's stack, so the
driver requests the 2 MiB that GNU `ld` reserves. If that compilation fails, the
driver compiles again with the default linker. A Langible built for GNU but used
with an MSVC `rustc` should reach this fallback on every build, so build both for
the same target. Other targets use the default linker.

### Executable cache

`run` keeps the executables it builds and reuses one when nothing that affects it
has changed. `build` and `check` do not use the cache. Entries are in the user's
cache directory, never beside the source: `%LOCALAPPDATA%\langible` on Windows,
`~/Library/Caches/langible` on macOS, and `$XDG_CACHE_HOME/langible` or
`~/.cache/langible` elsewhere. The system temporary directory is not used, because
other users could place an executable there. `LANGIBLE_CACHE_DIR` selects another
directory. A nonempty `LANGIBLE_NO_CACHE` turns the cache off.

An entry is named by the FNV-1a hash of the generated Rust, the `rustc` flags, and
the compiler's target. Its `record` file holds those inputs in full, the output of
`rustc -vV`, and a checksum of the executable. `run` compares the whole record
before reusing an entry, so a hash collision or a different `rustc` version causes
a rebuild. The version is checked on every reuse. A missing, incomplete, or
damaged entry is also rebuilt. The checksum detects damage, not deliberate
tampering by someone who can already write to the user's cache.

Program arguments are not part of the record, because they do not affect the
executable. Each run passes its own arguments to the new or cached executable. A
program that reads a file reads it again on every run.

A new entry is written to its own directory and then renamed into place, so
simultaneous runs never use a partial entry. The cache keeps the 32 newest entries.
A failure to read or write the cache does not stop a run or print a message; the
program is compiled as usual. The record does not cover changes to the native
linker or its libraries, or say whether the fallback linker was used. Set
`LANGIBLE_NO_CACHE` or delete the directory after changing those.

The CLI maps frontend errors back to the original `.ngbl` path, of the start file or a
used file, and character position. Backend failures are reported as toolchain failures without displaying
generated source or internal stack traces. Generated-program arithmetic and loop count errors
report their source line and column and exit one. Output failures return nonzero status.

No application framework, persistence, authentication, network integration, or
deployment service belongs to this compiler milestone.
