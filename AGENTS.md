# Langible contributor instructions

- The language name is Langible. Its source file extension is `.ngbl`.
- Read [the overview](docs/overview.md) and [initial scope](docs/specs/initial-scope.md)
  before implementation.
- This repository currently contains project documentation and Git configuration
  only. No implementation language, runtime, framework, or package manager is selected.
- Agree on the language behavior and implementation stack before scaffolding a
  compiler, interpreter, or toolchain. Mark proposed language features as draft.
- Use UTF-8 text and LF line endings for `.ngbl` files. Do not assume an existing
  programming language's grammar applies to Langible.
- Maintain [commands](docs/development/commands.md) and
  [verification guidance](docs/development/testing.md) when adding tooling.
- Keep implementation decisions and boundaries in project documentation. Link new
  architecture documents from this file when modules are introduced.
