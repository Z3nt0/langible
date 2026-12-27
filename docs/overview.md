# Project overview

Langible is a new programming language intended to use `.ngbl` source files. It
targets nontechnical people and AI-assisted programmers who need to understand,
review, safely edit, and maintain code. The initial contributor is the language's
creator. The first application is a [score report](specs/score-report.md) that
lists the students who meet an editable cutoff.

The [Langible 0.1.0 language reference](reference/language.md) describes the
syntax and behavior of the current compiler, with examples checked by Cargo tests.

The [selected syntax direction](specs/language-syntax.md) uses compact declarations,
explicit `set` updates, descriptive collection operations, and `end` blocks.
The [first compiler milestone](specs/first-compiler.md) established text output.
The [numbers and collections extension](specs/numbers-and-collections.md) adds
checked 64-bit arithmetic, integer comparisons, and eager integer-list pipelines.
The approved [readability revisions](specs/readability-revisions.md) replace
integer `/` and `%` with `quotient` and `remainder` and require explicit Boolean
grouping. The [dictionary contract](specs/dictionaries.md) adds ordered key-value pairs,
explicit updates, and lookups with a required fallback. The
[record contract](specs/records.md) adds declared types with named fields, and the
[recoverable errors contract](specs/recoverable-errors.md) lets a function declare a
failure that its callers must handle. The [module contract](specs/modules.md) lets a
file use records and functions from other files. The
[ownership contract](specs/ownership.md) lets a function change a caller's value and adds
resource records, which have one owner and are never copied.
Rust-comparable runtime performance is a target. The
[performance baseline](development/performance.md) meets it for arithmetic but not
for function calls, list pipelines, or dictionaries.

## Current structure

This is a single Rust 2024 Cargo package with no application framework or
third-party dependencies. The frontend parses and validates `.ngbl` source, then
emits Rust. The native driver invokes `rustc` for `build` and `run`. Its boundaries
are defined in the [compiler architecture](architecture/compiler.md).

| Path | Responsibility |
| --- | --- |
| `README.md` | Project entry point and current status |
| `AGENTS.md` | Project-specific contributor instructions |
| `CONTRIBUTING.md` | Contribution workflow and ground rules |
| `CODE_OF_CONDUCT.md` | Community standards (Contributor Covenant 2.1) |
| `LICENSE` | MIT License |
| `Cargo.toml` / `Cargo.lock` | Rust package, minimum version, lints, and dependency lock |
| `src/` | Frontend, generated Rust backend, native driver, and CLI |
| `examples/` | Runnable programs within the implemented subset |
| `tests/` | CLI and native-execution acceptance tests |
| `benches/` | Paired Langible and Rust programs for the performance baseline |
| `docs/specs/` | Scope and future language behavior specifications |
| `docs/development/` | Setup, commands, and verification guidance |
| `.gitattributes` | Text and line-ending conventions, including `.ngbl` files |

There are no deployment services, persistence layers, authentication systems, or
network integrations. Rust and the platform linker are build-time requirements.

## Open decisions

- Full grammar, type system, and remaining runtime behavior.
- Platforms beyond the verified Windows x64 target.
- Prebuilt downloads. The [developer preview](development/developer-preview.md)
  installs from source with Cargo. The source is licensed under MIT.

The compiler can check, build, and run `.ngbl` programs using text, integers, Booleans,
integer and text lists, dictionaries, named and resource records, and recoverable
errors, in one file or several. Programs can read [arguments and UTF-8 roster
files](specs/external-inputs.md). The broader language specification remains incomplete.
