# Rust compiler with Rust source generation

Status: accepted by the creator on 2026-12-14.

## Context

Langible needs a small runnable compiler while its language contracts are still
being defined. The creator selected Rust + Cargo and approved starting the native
compiler. The first milestone must validate source and execute a text-only example
without external crate dependencies.

## Decision

Use a single Rust 2024 Cargo package, requiring Rust 1.96 or later. Separate frontend
stages from CLI/filesystem/process work. Generate Rust from validated statements
and invoke the installed `rustc` for native code. Use no application framework or
third-party crates initially. Start verification on Windows x64 with MSVC.

## Alternatives

- Direct LLVM generation offers lower-level control but adds backend integration
  and runtime implementation work before the language contracts are stable.
- Interpretation can simplify initial execution but would not exercise the chosen
  native delivery path.
- C generation is another native route, but preserving safety and language
  semantics would require additional runtime and validation decisions.

## Consequences

Building programs requires Rust and a native linker. The compiler can reuse native
toolchain support while retaining responsibility for source validation, diagnostics,
escaping, and Langible semantics. Backend invocations add build latency and Rust
lowering constrains representations. Neither Rust implementation nor a shared
backend proves runtime parity. Future backend changes require an explicit decision.

The [compiler architecture](../architecture/compiler.md) records module boundaries
and process/file behavior. The [first compiler contract](../specs/first-compiler.md)
limits what is implemented.
