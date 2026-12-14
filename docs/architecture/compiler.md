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
| `main` | Parse CLI arguments, read UTF-8 source, render user-facing errors |
| `lexer` | Recognize tokens and retain source positions |
| `parser` | Produce source statements and expressions |
| `validate` | Resolve names, infer types, enforce binding updates and query item scope |
| `codegen` | Emit Rust from validated statements, escaping text as data |
| `driver` | Stage files, invoke `rustc`, publish outputs, execute on `run`, clean up |
| `diagnostic` | Structured source diagnostics shared by frontend stages |

The frontend library has no process or filesystem dependency. The driver consumes
only validated generated source. `check` uses the frontend without invoking a
backend. No source program is executed during `check` or `build`.

Validated expressions carry text, integer, Boolean, or integer-list types. Generated
scalars use immutable Rust string literals, `i64`, or `bool`. Integer lists use
`Vec<i64>`. Referenced lists are copied when an owned value is needed, while display
borrows an existing list. Updating a `var` changes its binding without changing
another binding's snapshot. General mutable values and ownership remain future work.

Arithmetic lowers to checked integer methods, with explicit zero checks for division
and remainder. Failure helpers return source-positioned errors through generated
code rather than panicking. Integer list display uses explicit separators, not Rust
debug formatting. These decisions implement the
[numeric/list contract](../specs/numbers-and-collections.md).

Each query source is evaluated once. Eager stages use separate loops or a stable
sort, retaining written order, duplicates, and error timing. Each query item has a
unique binding ID scoped to its per-item expressions; after transformation it
denotes the next stage's value. No optimizer reorders these operations. Source AST
depth and parser recursion are bounded to reject excessive expression nesting.

Checked arithmetic and stable-sort behavior were verified against the installed
Rust 1.96 standard-library documentation. Runtime performance has not been measured.

## Files and processes

Source and output paths use native operating-system path types. Processes receive
individual arguments through `std::process::Command`, without shell evaluation.
Generated Rust stays in an exclusively created staging directory. Build staging
is on the output filesystem, so a hard link can publish without overwriting an
existing path. Run staging is in the system temporary directory. Cleanup is
explicit, including failure paths, and cleanup errors are reported.

The CLI maps frontend errors back to the original `.ngbl` path and character
position. Backend failures are reported as toolchain failures without displaying
generated source or internal stack traces. Generated-program arithmetic/count errors
report their source line and column and exit one. Output failures return nonzero status.

No application framework, persistence, authentication, network integration, or
deployment service belongs to this compiler milestone.
