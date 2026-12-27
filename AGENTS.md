# Langible contributor instructions

- The language name is Langible. Its source file extension is `.ngbl`.
- Read [the overview](docs/overview.md), [initial scope](docs/specs/initial-scope.md),
  and [selected syntax direction](docs/specs/language-syntax.md) before implementation.
- The compiler uses Rust 2024 and Cargo, requires Rust 1.96 or later, and has no
  third-party dependencies. Keep Cargo.lock versioned.
- Read the [first compiler contract](docs/specs/first-compiler.md),
  [numbers and collections contract](docs/specs/numbers-and-collections.md),
  [functions and control-flow contract](docs/specs/functions-and-control-flow.md),
  [readability revisions](docs/specs/readability-revisions.md),
  [dictionary contract](docs/specs/dictionaries.md),
  [plain wording contract](docs/specs/plain-wording.md),
  [record contract](docs/specs/records.md),
  [recoverable errors contract](docs/specs/recoverable-errors.md),
  [module contract](docs/specs/modules.md),
  [ownership contract](docs/specs/ownership.md),
  [external inputs contract](docs/specs/external-inputs.md),
  [formatter and editor diagnostics contract](docs/specs/formatter-and-editor-diagnostics.md),
  and [compiler architecture](docs/architecture/compiler.md) before changing compiler
  stages or the native build driver.
- Preserve selected syntax conventions and the Rust-generation backend. Agree on
  new language contracts before expanding the compiler; mark unresolved features
  as draft. The compiler supports text, checked 64-bit integers, comparisons, Booleans,
  eager integer and text lists, ordered dictionaries, flat named records, typed value functions,
  recoverable errors with `try` and `fail with`,
  records and functions from other files with `use`,
  `change` parameters, resource records with `give`, `look`, and `release`,
  top-level reads of arguments and UTF-8 roster files,
  and `if`/`else if`/`else`, `while`, `repeat`, and `for each` blocks;
  broader language features remain unimplemented.
- Use UTF-8 text and LF line endings for `.ngbl` files. Do not assume an existing
  programming language's grammar applies to Langible.
- Keep checked-in programs in the layout that `langible format` writes. New syntax
  needs layout marks in the parser, as described in the
  [compiler architecture](docs/architecture/compiler.md#formatter-and-editor-diagnostics).
- Maintain [commands](docs/development/commands.md) and
  [verification guidance](docs/development/testing.md) when adding tooling.
- Keep implementation decisions and boundaries in project documentation. Link new
  architecture documents from this file when modules are introduced.
