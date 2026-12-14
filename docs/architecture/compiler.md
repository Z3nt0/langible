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
| `validate` | Resolve names and enforce binding-update rules |
| `codegen` | Emit Rust from validated statements, escaping text as data |
| `driver` | Stage files, invoke `rustc`, publish outputs, execute on `run`, clean up |
| `diagnostic` | Structured source diagnostics shared by frontend stages |

The frontend library has no process or filesystem dependency. The driver consumes
only validated generated source. `check` uses the frontend without invoking a
backend. No source program is executed during `check` or `build`.

For this text-only milestone, generated bindings refer to immutable Rust string
literals. Reassigning a source `var` changes which text value it denotes; it does
not mutate a shared string. Numeric types, general ownership, and collection
representations require later specifications.

## Files and processes

Source and output paths use native operating-system path types. Processes receive
individual arguments through `std::process::Command`, without shell evaluation.
Generated Rust stays in an exclusively created staging directory. Build staging
is on the output filesystem, so a hard link can publish without overwriting an
existing path. Run staging is in the system temporary directory. Cleanup is
explicit, including failure paths, and cleanup errors are reported.

The CLI maps frontend errors back to the original `.ngbl` path and character
position. Backend failures are reported as toolchain failures without displaying
generated source or internal stack traces. Output failures return nonzero status.

No application framework, persistence, authentication, network integration, or
deployment service belongs to this compiler milestone.
