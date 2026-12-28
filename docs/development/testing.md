# Verification

Run the configured build, tests, lint, typecheck, and formatting commands in the
[command reference](commands.md).

## Continuous verification

The [CI workflow](../../.github/workflows/ci.yml) runs on pushes to `main` and
pull requests. Its Windows job checks formatting and Clippy, runs the tests,
compiles the benchmark without measuring it, and runs the hello example with
Rust 1.96.0. A separate non-blocking Linux job runs the same checks to assess
another platform; it does not establish Linux support. A third job tests the
contribution rules.

## Contribution rules

`.github/scripts/contribution-rules.test.cjs` covers the
[pull request rules](../../CONTRIBUTING.md#pull-request-rules) with a fake GitHub
client. It checks that the unedited pull request template fails every description
rule, that a fourth open pull request is closed, that vouched contributors,
maintainers, and bots get their exemptions, and when the daily sweep labels,
unlabels, or closes a pull request. It does not call GitHub, so the workflows'
permissions and triggers are verified only on GitHub.

## Executable acceptance tests

`tests/reference.rs` extracts every `ngbl` fence from the
[versioned language reference](../reference/language.md) and checks each program
through the compiler frontend. Use `ngbl fails` for a program that must be
rejected. For a program in several files, write each used file in an
`ngbl file <name>` fence, then the start file in an `ngbl start` fence. For examples with expected output, put a `text` fence immediately after
the `ngbl` fence, separated by a blank line. The test runs those examples with
`langible run` and compares stdout exactly, including the final LF.

`tests/cli.rs` exercises the public compiler binary. It covers text binding and
update behavior, native build/run, Unicode, escapes, BOM and CRLF input, diagnostics,
invalid UTF-8, invalid programs, source-like text staying literal, existing-output
protection, filenames with spaces and Unicode, default outputs, and backend failures.
The native-binary test removes its own source fixture and runs with an empty PATH.

`tests/external_inputs.rs` covers [external inputs](../specs/external-inputs.md)
through the CLI and standalone executables. It checks exact argument counts
before output, native argument forwarding, conversion at the point of each read,
relative paths, UTF-8 and line endings, row validation order, duplicate line
numbers, fixed bindings, contextual names, and the three score report cutoffs.
The first 17 tests failed because the parser rejected `read` or the CLI rejected
program arguments. The replaced CLI case first printed usage. A further test
reproduced a path call named `dictionary` being mistaken for a dictionary literal.

Run the [file-based report](../../examples/score-report-from-file.ngbl) with
`examples/scores.txt 80` and compare it with the [sample output](../specs/score-report.md#sample-output).
Replace `80` with `eighty` and verify exit 1, empty stdout, and this stderr line:

```text
runtime error at 2:1: argument 2 for 'passing_score' must be a whole number, but it is "eighty"
```

`tests/numbers_collections.rs` covers integer bounds, checked arithmetic, precedence,
type-preserving updates, comparison results, eager integer-list stages, duplicate
and snapshot preservation, contextual words, nested sources, item scopes, malformed
syntax, nesting limits, and runtime failure positions. Runtime-error cases set
`RUST_BACKTRACE=1` and require readable errors without Rust panic output.
The suite runs the [sentence pipeline example](../../examples/sentence-pipeline.ngbl)
verbatim and checks stage order, source preservation, name and punctuation
errors, source types, and checked addition. The new tests first failed because
the lexer rejected sentence-ending periods.

The same suite checks [list access](../specs/list-access.md) with empty lists,
boundary positions, wrong operand types, contextual names, and evaluation
order. Its first length test failed when the parser left `of` unconsumed.
It runs the [binary-search example](../../examples/binary-search.ngbl) with
additional cases for empty and single-item lists, endpoints, and absent values.

`tests/dictionaries.rs` covers both literal forms, typed empty values, membership,
lazy lookup, duplicate diagnostics, checked updates, snapshot iteration, function
boundaries, contextual names, display escaping, invalid syntax and nesting limits.
The initial tests failed at the first entry of a multiline literal and on the
dictionary type annotation. Run [the example](../../examples/dictionaries.ngbl)
to see the original scores, updated roster, missing-key fallback, and qualifying name.
The suite also runs the [score report](../specs/score-report.md) with the sample
cutoff, a higher cutoff, and a cutoff that leaves zero matches. It checks that a
score entered as text is rejected.

Three more tests protect value behavior where the compiler skips a copy: updates
whose key or value reads the same dictionary, loops whose source changes in a nested
block, and functions that return or loop over the caller's collections. They passed
before and after that change. The change was also checked once with 800 randomly
generated programs, whose output, errors, and exit codes matched the previous
compiler. That generator is not in the repository.

`tests/list_updates.rs` covers the [list updates contract](../specs/list-updates.md):
adding, removing either end, reading either end, empty-list runtime errors and
their positions, snapshots, grouping, evaluation order, wrong types, mixed list
and dictionary forms, and names such as `first` and `item`. Thirteen of its tests
first failed because the parser required `as` after `adding` and stopped before
`item`. The other two protect existing dictionary behavior and passed throughout.

`tests/text_lists.rs` covers the [text lists contract](../specs/text-lists.md):
display with quotes and escapes, typed empty lists, reads, updates, loops,
snapshots, runtime errors, function and dictionary boundaries, wrong and mixed
types, the `empty List of Text` suggestion, pipelines, and unsupported item
types. It also runs the [named routes](../../examples/named-routes.ngbl)
example. Twenty of its tests first failed because the compiler rejected text
items, `empty List of ...`, and `List of Text`, or because the example did not
exist yet. The other one protects `List`, `empty`, and `Text` as names and passed
throughout.

`tests/plain_wording.rs` covers the [plain wording contract](../specs/plain-wording.md):
`is` and `is not` on integers, text, and Booleans, the word comparisons, the
retired `==` and `!=`, mixed types, chained comparisons, and `repeat N times`
with zero, negative, changing, and non-integer counts, nesting, the sentence
form, `return`, and mislabelled endings. All 15 tests first failed because
`is` was not an operator, `repeat` was not a statement, and `==` was accepted.
Existing tests changed their `==` and `!=` to the new spelling first, as the
contract's migration describes.

`tests/records.rs` covers the [record contract](../specs/records.md): both
declaration forms, labelled construction, field reads and updates, display,
snapshots, list fields, lists and dictionaries of records, function boundaries,
evaluation order, names such as `record` and `of`, exact diagnostics, and nesting
limits. It also runs the [student roster](../../examples/student-roster.ngbl)
example. Its first 26 tests failed before implementation. Most stopped at the
first `record` line, and the others at a record name used as a type or at the old
`List of` and unknown-statement messages. The test for the example was added with
the example, after the feature.

`tests/recoverable_errors.rs` covers the
[recoverable errors contract](../specs/recoverable-errors.md): fallbacks and their
grouping, `try` blocks in both forms, passing a failure on, failing from loops and
nested blocks, return coverage, values left unchanged by a failed call, unhandled
failures, runtime errors that stay unhandled, the call limit, names such as `try` and
`fail`, exact diagnostics, and nesting limits. Its first 25 tests failed before
implementation. All but one stopped at `or fails with` in a signature. The other
found `try` and `fail` missing from the unknown-statement message. The test for the
[missing student](../../examples/missing-student.ngbl) example was added with the
example. The rule that changes made through `change` survive a failure is tested in
`tests/ownership.rs`.

`tests/ownership.rs` covers the [ownership contract](../specs/ownership.md): `change`
on lists, dictionaries, records, and resources, giving, views, `release`, paths through
branches, loops, `try` blocks, and skipped operands, changes kept after a failure,
marks across files, words such as `change` and `resource` used as names, both forms, and
the exact diagnostics. Its 16 tests for `change` first failed because a parameter could
not have a mark. Of its 21 tests for resources, 20 first failed because
`resource record` was not a statement. The other checks that existing names keep
working, and passed throughout. The test for the [tickets](../../examples/tickets.ngbl)
example was added with the example.

`src/ownership/tests.rs` checks the blocks behind those rules. Nine tests compare the
representation of small programs and first failed against an empty lowering. Ten check
the release order and first failed because `resource record` was not a statement. They
also compile the same program with a `Drop` implementation added to each resource, and
compare the order that `rustc` produces.

`tests/modules.rs` covers the [module contract](../specs/modules.md) through the CLI
with several files in a temporary folder: the
[roster example](../../examples/roster/report.ngbl) and every listed edit to it,
including an invalid import and a type mismatch in another file, unusable paths and
names, missing, unreadable, and circular files, paths from another folder, shared and
same-named records, helpers that are not listed, runtime errors in used files, the
call limit, the order of errors, JSON output, a built program without its sources,
and a changed used file under the run cache. Its first 25 tests failed before
implementation, 24 because `use` was not a statement and one because an unknown
character on a later line was reported first. Two of its programs broke existing
naming and operand rules and were corrected before the feature was committed. The
test that runs the example in place was added with the example. The test for paths
that differ in letter case runs only on Windows, and links have no test.

`tests/source_files.rs` calls `compile_files` with files held in memory. It checks
that each file is read once, that an error carries its file and text, that `compile`
reports a `use` line as a missing file, and that a chain of 5,000 files compiles on a
256 KiB stack. It first failed to compile, because the entry point did not exist.

`tests/format.rs` covers `langible format` under the
[formatter and editor diagnostics contract](../specs/formatter-and-editor-diagnostics.md):
the specimens, `--check`, exit codes, and files that are already canonical, do not
parse, have a type error, or are read-only. It removes the indentation of every
example and benchmark program and changes its line endings, then requires the
original bytes back. Tests for symbolic links and file modes run only on Unix, and
the read-only test runs only on Windows. The cases for records and `read` statements
first failed because the parser did not mark a new record's `(` and commas. Record
declarations and `read` lines were already laid out correctly. The cases for
[recoverable errors](../specs/recoverable-errors.md) first failed because the parser
did not mark the `(` of a call after `try` or the `otherwise` line of a `try` block.
The cases for `use` lines were added after the parser accepted them and passed at once.
Run against the compiler before modules, all of them failed on the first `use`. One
checks that `format` neither reads nor changes a used file. The cases for ownership
marks also passed at once, because `change`, `give`, and `look` are spaced like other
words and a resource record already had its marks.

`src/formatter/tests.rs` generates Rust before and after formatting with every
position replaced by one value, and requires the same Rust or the same diagnostic. It
covers the examples, benchmark programs, language reference, and multiline programs
quoted in `tests/`.

`tests/json_diagnostics.rs` compares the exact output of
`check --message-format json`, including escaping, columns after `é`, `𝔸`, and tabs,
fixes for `==` and `!=`, and tool failures that stay on standard error. It also
covers record and `read` errors, which passed when added because they use the same
output code. The
acceptance tests in both files first failed because the CLI rejected the new
arguments. The test that rejects invalid arguments passed throughout. It once
expected `run` to reject `--message-format`. `run` now forwards that option to the
program, and a separate test checks this.

`tests/traversal.rs` runs the [breadth-first](../../examples/breadth-first-search.ngbl),
[depth-first](../../examples/depth-first-search.ngbl), and
[tree](../../examples/tree-traversal.ngbl) examples. It covers cycles, repeated
links, isolated nodes, and nodes missing from the graph. It also checks that the
stack version follows a 200-node path, while the recursive tree version handles
128 levels and reports a readable error at 129.

`tests/functions_control_flow.rs` covers typed signatures and calls, forward and
mutual recursion, the 128-call depth limit, return coverage, `if`/`while`/`for each`
execution and snapshots, `else if` chain order and scoping, early return, lexical scopes and shadowing, parameter-only
dependencies, the no-`show` rule, Boolean precedence and short circuiting, reserved
words, checked block labels, list copying across calls, and nesting limits. It also
checks programs at the maximum nesting depth through the CLI. That test reproduced
a stack overflow in the debug compiler before the CLI moved to a sized-stack thread.
The suite's acceptance tests were observed failing before implementation, the first
on the unsupported `:` in a parameter annotation.

The [sentence syntax](../specs/functions-and-control-flow.md#sentence-syntax)
tests cover punctuation, binding updates, return rules, and comparison precedence.
The binary-search example first failed on its capitalized `Function` header.

The numeric/list contract was specified with new failing tests before implementation.
The first observed failure was `show 42` being rejected by the text-only lexer. The
old rejection of integer literals was replaced with a fractional-literal rejection
as part of that approved language expansion, in a separate specification/test commit.

The first runtime acceptance test was observed failing against the Cargo stub's
`Hello, world!` output before implementation. Current tests require exact source
program output rather than matching the generated Rust's incidental structure.
Failure-path tests check that staging artifacts are removed from their output
directories. OS-denied cleanup is reported by the driver but has not been forced
in an acceptance test.

The suite invokes the actual installed Rust compiler and native linker. It needs
neither a database nor network access. Windows x64 is the verified platform.

## Compiler fuzzing

`tests/fuzz.rs` runs 3,000 cases by default with seed 42. It alternates between
random characters, Langible tokens, and edits to sorted `.ngbl` files in
`examples/` and `benches/workloads/`. Edits delete, duplicate, or swap lines
or tokens, change indentation, or truncate the source. A source with a `use` line
reports a missing file, because `compile` has no files. Each call to
`langible::compile` must finish within 30 seconds without panicking and either
generate Rust or report a positive line and column no later than one line past
the source. Each case also goes through the formatter. A source that parses must
keep its diagnostic, apart from positions, including any named inside the message, and
must not change when formatted again.
A source that does not parse must report the compiler's error. The test never builds
or runs the generated Rust.

For a longer run in Git Bash, use
`LANGIBLE_FUZZ_CASES=200000 LANGIBLE_FUZZ_SEED=123 cargo test --locked --offline --test fuzz -- --nocapture`.
Both settings take unsigned decimal integers. The case count must be positive.
To replay a failure on the same checkout, set the seed and case count to the
reported seed and one-based case number.

## Recursion stack

`tests/stack_headroom.rs` protects the
[stack budget](../architecture/compiler.md) of recursive compiler functions. For
each nesting form it compiles the deepest program within the limits and one with
140 levels, on a thread with a 1 MiB stack. An overflow aborts the test binary and
names the form, for example `thread 'dictionaries' has overflowed its stack`. Add an
entry to `NESTINGS` for each new construct that can contain itself. If the guard
fails, make the frames smaller; do not raise its stack size. The nesting tests in the
other suites still run on the default test thread.

To print the smallest stack each form needs, to within 4 KiB, run:

```bash
cargo test --locked --offline --test stack_headroom -- --ignored --nocapture
```

Add `--release` for optimized code. Each probe runs in a separate process because an
overflow cannot be caught. On 2026-12-27, on Windows x64 with Rust 1.96.0, splitting
the recursive functions reduced these debug results:

| Form | Before | After |
| --- | ---: | ---: |
| `if` blocks | 1,939 KiB | 799 KiB |
| `for each` blocks | 2,202 KiB | 795 KiB |
| Calls | 1,935 KiB | 775 KiB |
| `quotient` calls | 2,258 KiB | 791 KiB |
| Lists | 2,011 KiB | 575 KiB |
| Dictionaries | 1,875 KiB | 779 KiB |
| Parentheses | 1,631 KiB | 579 KiB |
| Records | 1,543 KiB | 615 KiB |

The largest debug result across all forms fell from 2,258 KiB to 799 KiB. In
release, measured with Rust 1.100.1, it fell from 355 KiB to 239 KiB.

Recoverable errors added four forms, measured on the same day in debug with Rust
1.100.1: `try` blocks and `otherwise` blocks need 686 KiB, `try` expressions 760 KiB,
and `try` fallbacks 672 KiB. The largest result, for `if` blocks, was 802 KiB. After
modules were added, it was 815 KiB.

Ownership added five forms: calls with `change` and calls with `give` need 799 KiB,
fallbacks that use a resource 871 KiB, blocks that each own a resource 851 KiB, and
loops that each own one 715 KiB. The largest result is now 903 KiB, for `try`
expressions. That leaves 121 KiB before the guard fails.

## Developer preview

Before announcing a preview, repeat the [preview guide](developer-preview.md) from
a new clone outside this checkout. Set `CARGO_INSTALL_ROOT` to a temporary folder
so the rehearsal does not replace an installed `langible`. Update the guide's
verification date and list any step that was skipped.

## Performance

The [performance baseline](performance.md) checks that each Langible workload
prints the same output as its Rust version before timing it. It is not part of
`cargo test` and has no pass or fail threshold. Run it before and after a change
to code generation. `cargo fmt` does not reach the Rust workloads, so format them
with `rustfmt --edition 2024 benches/workloads/*.rs`.

Run the [compile benchmark](commands.md#langible-commands) before and after
native build changes. Expect one row per workload and example, with medians
and ranges over five builds. Compare the native build column first. The front
end includes generation of Rust from in-memory source. The object column times
a separate `rustc --emit=obj` invocation. The link estimate subtracts the object
median from the native build median, so it includes staging and can be negative
under load. Neither mode sets a timing threshold.

For changes to list literals, compare the search and pipeline workloads with
the previous compiler. Large literals must preserve order, duplicates, signed
bounds, text escaping, and independent snapshots. A computed item must still
fail at its original source position before any later failing item.

Unit tests in `src/prelude.rs` check which runtime helpers are kept.
`tests/runtime_helpers.rs` lists the exact helpers for programs that read
arguments, read a file, use a record, or handle a failure. The execution
suites check that every generated program still compiles.

`tests/run_cache.rs` puts a wrapper named `rustc` on `PATH` and counts compilations.
It covers reuse with unchanged output and exit status, different arguments for one
cached executable, a changed program, another `rustc` version, damaged entries,
opting out, an unusable directory, and simultaneous runs. Five of its original seven
tests first failed because every run compiled. The opt-out and unusable-directory
tests passed before the cache existed. A later test makes the wrapper reject the
bundled linker and expects the default linker to be used; it first failed with a
native compilation error. On Windows GNU, `tests/cli.rs` also checks that built
programs reserve a 2 MiB main stack, which first failed at 1 MiB. The other
suites set `LANGIBLE_NO_CACHE=1`, so they always compile and leave the user's cache
alone.

## Structural checks

- Verify all relative Markdown links resolve to tracked documents.
- Run `git diff --check` and `git diff --cached --check` before committing.
- Run `git check-attr text eol -- example.ngbl`; expect `text: set` and `eol: lf`.
  This path checks attributes; `examples/hello.ngbl` is the runnable source fixture.
- Inspect the commit identity and GitHub remote.
- Confirm the local commit matches `origin/main` after publishing.
- Confirm a clean working tree and the independent T3 Code project registration.

These checks validate repository structure. Native execution is established by the
acceptance suite and by exercising the checked-in example, not by these checks.

## Future implementation tests

The [syntax specification](../specs/language-syntax.md) includes intended acceptance
cases for binding updates, rejected updates, ordered collection operations,
duplicate preservation, empty results, and block boundaries. These now have
executable coverage under the [numbers/list contract](../specs/numbers-and-collections.md).
The original text milestone remains documented in the
[first compiler contract](../specs/first-compiler.md).

Resolve the remaining language behavior before implementing those cases. Then
derive executable tests from the agreed outcomes, observe their intended failures,
and implement the next slice. Additional numeric types, resources inside collections,
functions without a result, and further collection behavior cannot be inferred from
the Rust backend.

## Human evaluation

A future readability evaluation can include nontechnical users with varied English
reading proficiency and measure output prediction, mutation identification,
targeted edits, defect detection, repair correctness, and confidence.
