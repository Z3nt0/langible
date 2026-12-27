# Langible roadmap

Langible aims to make programs easier for nontechnical readers and AI-assisted
programmers to understand and edit. The long-term direction is to carry that goal
into systems programming, where readers also need to understand ownership,
resource lifetime, and the cost of operations.

## Current progress

- The compiler statically checks `.ngbl` programs and supports `check`, `build`,
  and `run`. It emits Rust and invokes `rustc` to build native executables.
  Windows x64 is the first verified target. See the
  [compiler architecture](architecture/compiler.md) and
  [command reference](development/commands.md).
- The language supports text, checked signed 64-bit integers, Booleans, immutable
  and mutable bindings, scoped conditionals and loops, typed value functions, and
  recursion. See the [language syntax](specs/language-syntax.md) and
  [functions and control-flow contract](specs/functions-and-control-flow.md).
- [External inputs](specs/external-inputs.md) let the
  [file-based score report](../examples/score-report-from-file.ngbl) read a
  roster path and cutoff from the command line. The same executable can report
  on different classes. Invalid entries identify the file and line to fix.
- Eager integer lists support two pipeline forms, length, checked one-based
  reads, and [adding and removing items](specs/list-updates.md) at either end.
  [Lists of text](specs/text-lists.md) support the same operations except
  pipelines. Ordered dictionaries support updates, membership, lookup with a fallback,
  and iteration. [Named records](specs/records.md) group values of different types,
  and lists and dictionaries can hold them, as in the
  [student roster example](../examples/student-roster.ngbl). The [scores example](../examples/collections.ngbl) prints
  `[96, 89]` as its first result. Runnable examples cover
  [linear search](../examples/linear-search.ngbl),
  [frequency counting](../examples/frequency-counting.ngbl),
  [binary search](../examples/binary-search.ngbl),
  [breadth-first](../examples/breadth-first-search.ngbl) and
  [depth-first](../examples/depth-first-search.ngbl) graph search,
  [routes between named places](../examples/named-routes.ngbl), and
  [tree traversal](../examples/tree-traversal.ngbl). See the
  [capability checklist](development/checklist.md) for further details.
- [Recoverable errors](specs/recoverable-errors.md) let a function declare a failure
  record. Every call that can fail is marked with `try` and says what happens next,
  as in the [missing student example](../examples/missing-student.ngbl).
- [Modules](specs/modules.md) let a file use records and functions from another file.
  The [roster example](../examples/roster/report.ngbl) shares a record type between
  two files and handles a recoverable error. Its tests also produce the diagnostics for
  an invalid import and a type mismatch across files, which meets the acceptance case
  of milestone 4.
- `langible format` rewrites a file in one layout, and
  `langible check --message-format json` reports errors to editors. See the
  [formatter and editor diagnostics contract](specs/formatter-and-editor-diagnostics.md).

The milestones below are proposed. Agree on language behavior and executable
acceptance cases before implementation.

## 1. Build the first application

The [score report](specs/score-report.md) is Langible's first application. It uses
an ordered roster of integer scores, an editable cutoff, and a summary of the
students who qualify. The example specifies the sample input, expected output,
and a cutoff edit for a representative reader to try. The
[reader session guide](development/reader-session.md) sets out the tasks and
reading questions.

## 2. Prepare a developer preview

The [developer preview](development/developer-preview.md) installs from source with
`cargo install` on Windows x64. The path from a fresh checkout to a native score
report has been verified, including a common error. Installation on a machine
without Rust or the C++ Build Tools is still untested; the preview guide has
[steps for that check](development/developer-preview.md#check-a-clean-machine).

## 3. Measure performance and assess platform support

The [performance baseline](development/performance.md) compares six Langible
programs with equivalent Rust on Windows x64. Startup and arithmetic keep up with
Rust, while searches, dictionary updates, pipelines, and recursive calls take between
1.7 and 2.8 times as long. Evaluate an additional platform
with the native build and execution tests, then run the same baseline there before
listing it as supported.

## 4. Model larger programs and typed errors

[Named records](specs/records.md), [recoverable errors](specs/recoverable-errors.md),
and [modules](specs/modules.md) are implemented. The
[roster example](../examples/roster/report.ngbl) meets the acceptance case: a
multi-file program that uses a shared type, handles an error, and produces a source
diagnostic for an invalid import or type mismatch. Draft variants next. Add generic
types and functions when a concrete reuse case calls for them. Extend the grammar and
semantic specification with each accepted slice.

## 5. Define ownership and resource lifetimes

Specify which values copy or move, how shared and exclusive borrows work, and
when resources are released on normal and error exits. Use today's list and
dictionary snapshot behavior as the starting point. Document any compatibility
changes explicitly. Once the rules need analysis across branches and loops,
introduce a typed intermediate representation with basic blocks, control flow,
and source locations. Verify that the compiler accepts valid transfers and
rejects use-after-move, conflicting borrows, and references that outlive their
owners.

The [ownership contract](specs/ownership.md) is implemented, including the
[representation](architecture/compiler.md#ownership-check) and these acceptance cases.
The first resource is a record that holds nothing outside the program, so releasing it
has no visible effect. Files and other external resources, resources inside
collections, and an evaluation of the wording with readers remain open.

## 6. Establish native interoperability

Keep the [Rust-generation backend](adr/0001-rust-native-compiler.md) while
validating the new language contracts. Define target-specific data layout,
alignment, calling conventions, and an explicit boundary for unsafe operations
before exposing a C foreign function interface. Use a small native library to
verify linking, argument layout, and responsibility for releasing resources
across the boundary. Revisit direct code generation when measurements or target
requirements expose a specific limitation. Evaluate object output, linking, and
source-level debugging as part of that decision.

## 7. Build a small standard library and add concurrency in stages

Start with reusable core types, collections, byte buffers, text, and basic I/O.
Use a small systems program, such as a file-processing command-line tool, to
verify predictable resource cleanup and recoverable I/O failures. Define which
values can cross thread boundaries and how threads share data before adding
threads, synchronization, or channels. Use an ordered parallel workload to
verify the chosen safety, ordering, and failure rules before considering parallel
collection pipelines or async execution.

## 8. Optimize measured workloads

The [baseline](development/performance.md#where-the-time-goes) led to the
first optimization, which avoids copying lists and dictionaries where a program
cannot tell the difference. The compiler now indexes dictionary keys to avoid
scanning every entry and reserves space for each filter and transformation
based on its input length.

Evaluate pipeline fusion against the
[eager pipeline contract](specs/numbers-and-collections.md#pipeline-contract).
Any fusion must preserve output order, duplicates, and which checked error is
reported when multiple stages can fail. Keep semantic regression cases alongside
benchmarks and publish measured results for each workload.

## 9. Prepare stable releases and tooling

Publish a versioned language specification, target support matrix, and
compatibility policy. Add reproducible release builds, continuous verification
on supported targets, compiler fuzzing, and performance regression checks.
The [formatter and editor diagnostics](specs/formatter-and-editor-diagnostics.md)
are available from the command line. Define package manifests, dependency
resolution, and lockfiles as multi-package projects need them.
Self-hosting is an optional later milestone once Langible can express and test
its own compiler.

## Estimated timeline

These ranges start from the current compiler and assume one developer working
10–15 hours per week. Study the relevant fundamentals alongside each milestone.
The ranges are planning estimates. Move to the next stage once the current
milestone's acceptance cases pass, and revisit the estimates after the preview
and the first ownership prototype.

| Time from now | Target |
| --- | --- |
| Months 1–2 | Run the score report with a representative reader and try the Windows x64 developer preview on a clean machine. |
| Months 3–4 | Assess one additional target and repeat the performance baseline there. |
| Months 5–8 | Run a multi-file example that shares a type and handles a recoverable error. |
| Months 9–12 | Draft copy, move, borrow, and cleanup rules. Prototype ownership analysis across branches and loops. |
| Year 2 | Validate the first ownership and resource-lifetime rules, verify a small C interoperability example, and build a file-processing tool with an initial standard library. |
| Year 3 | Validate basic concurrency on one workload, and measure targeted optimizations. |
| Years 4–5 | Harden releases for the supported targets, publish a compatibility policy, and add package tooling as projects need it. |
| Later | Consider self-hosting or a direct native backend when a concrete use case justifies the work. |
