# Verification

Run the configured build, tests, lint, typecheck, and formatting commands in the
[command reference](commands.md). The repository has no CI workflow yet.

## Executable acceptance tests

`tests/cli.rs` exercises the public compiler binary. It covers text binding and
update behavior, native build/run, Unicode, escapes, BOM and CRLF input, diagnostics,
invalid UTF-8, invalid programs, source-like text staying literal, existing-output
protection, filenames with spaces and Unicode, default outputs, and backend failures.
The native-binary test removes its own source fixture and runs with an empty PATH.

The first runtime acceptance test was observed failing against the Cargo stub's
`Hello, world!` output before implementation. Current tests require exact source
program output rather than matching the generated Rust's incidental structure.
Failure-path tests check that staging artifacts are removed from their output
directories. OS-denied cleanup is reported by the driver but has not been forced
in an acceptance test.

The suite invokes the actual installed Rust compiler and native linker. It needs
neither a database nor network access. Windows x64 is the verified platform.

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
duplicate preservation, empty results, and block boundaries. Its numeric, collection,
and block examples remain unimplemented. The first text-only milestone is specified
separately in the [first compiler contract](../specs/first-compiler.md).

Resolve the remaining language behavior before implementing those cases. Then
derive executable tests from the agreed outcomes, observe their intended failures,
and implement the next slice. Numeric width, overflow, ownership, functions, and
collection execution cannot be inferred from the Rust backend.

## Human evaluation

Structural document checks do not show that the syntax is easier to understand or
edit. A future evaluation should include nontechnical users with varied English
reading proficiency and measure output prediction, mutation identification,
targeted edits, defect detection, repair correctness, and confidence. The protocol
and participant study remain unperformed.
