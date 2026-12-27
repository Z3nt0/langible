# Langible capability checklist

Use this checklist to track what Langible can express, from data structures and
algorithms to complete programs. Checked items have compiler support or runnable
examples. Open items are candidates to consider as the language develops.

## Data structures and algorithms

- [x] Create and traverse integer lists, including empty lists and lists with
  duplicates. [List contract](../specs/numbers-and-collections.md#integer-lists)
- [x] Filter, transform, take, and sort integers with [collection pipelines](../../examples/collections.ngbl).
- [x] Filter and add to each value with a [sentence pipeline](../../examples/sentence-pipeline.ngbl).
- [x] Look up keys with a fallback, check membership, update entries, and
  iterate in insertion order. [Dictionary example](../../examples/dictionaries.ngbl)
- [x] Sum matching items with a loop and an accumulator. [Functions example](../../examples/functions.ngbl)
- [x] Add runnable examples for [linear search](../../examples/linear-search.ngbl)
  and [frequency counting](../../examples/frequency-counting.ngbl).
- [x] Read list length and items at [one-based positions](../specs/list-access.md),
  with checked out-of-range errors.
- [x] Search a sorted list in the [binary-search example](../../examples/binary-search.ngbl).
- [x] Traverse a graph with a queue in [breadth-first search](../../examples/breadth-first-search.ngbl)
  and with a stack in [depth-first search](../../examples/depth-first-search.ngbl).
- [x] Total sizes and measure depth in a [tree](../../examples/tree-traversal.ngbl)
  with recursion, up to 128 levels.
- [x] Add an item to the end of a list, and read or remove its first or last
  item, under the [list updates contract](../specs/list-updates.md). The search
  examples use a list as their queue and stack.
- [x] Hold text in lists under the [text lists contract](../specs/text-lists.md).
  The [named routes example](../../examples/named-routes.ngbl) searches a graph
  of named places.

## Language and program structure

- [x] Work with text, Booleans, and checked 64-bit integers. Declare immutable
  and mutable bindings and update mutable bindings with `set`.
  [Syntax reference](../specs/language-syntax.md)
- [x] Use conditional branches, loops, and typed value functions with
  [recursion](../specs/functions-and-control-flow.md#value-functions).
- [x] Compare integers, text, and Booleans with `is` and `is not`, and run a
  block a counted number of times with `repeat N times`, under the
  [plain wording contract](../specs/plain-wording.md).
- [x] Group named values in records, read and change their fields, and hold
  records in lists and dictionaries, under the [record contract](../specs/records.md).
  See the [student roster example](../../examples/student-roster.ngbl).
- [x] Declare that a function can fail, and handle, replace, or pass on the failure
  at each call, under the [recoverable errors contract](../specs/recoverable-errors.md).
  See the [missing student example](../../examples/missing-student.ngbl).
- [x] Define modules and imports for sharing code across source files, under the
  [module contract](../specs/modules.md). See the
  [two-file roster example](../../examples/roster/report.ngbl).
- [x] Let a function change a caller's list, dictionary, or record with `change`, and
  follow resources that have one owner, under the
  [ownership contract](../specs/ownership.md). See the
  [tickets example](../../examples/tickets.ngbl).
- [ ] Define additional collection types as programs need richer data.

## Complete programs and tooling

- [x] Print results and use [compiler commands](commands.md) to check, build,
  and run a source file.
- [x] Rewrite a source file in one layout with `langible format`, and report errors
  to editors as JSON, under the
  [formatter and editor diagnostics contract](../specs/formatter-and-editor-diagnostics.md).
- [x] Build the first application, a [score report](../specs/score-report.md) with
  a sample roster, expected output, and an editable cutoff.
- [x] Read [command-line arguments and UTF-8 files](../specs/external-inputs.md)
  and report invalid inputs in the score report.
- [x] Verify installation and native execution from a fresh checkout, and document
  how to obtain and run the [developer preview](developer-preview.md).
- [x] Compare runtime and compilation time with equivalent Rust in the
  [performance baseline](performance.md).
- [ ] Try the developer preview on a Windows machine without Rust or the C++
  Build Tools, following the [clean-machine steps](developer-preview.md#check-a-clean-machine).
- [ ] Run the [reader session](reader-session.md) with representative readers.

See the [roadmap](../roadmap.md) for milestone order, performance measurement,
and platform support.
