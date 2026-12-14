# Project overview

Langible is a new programming language intended to use `.ngbl` source files. It
targets nontechnical people and AI-assisted programmers who need to understand,
review, safely edit, and maintain code. The initial contributor is the language's
creator. The first application use case remains open.

The [selected syntax direction](specs/language-syntax.md) uses compact declarations,
explicit `set` updates, descriptive collection operations, and `end` blocks. Its
examples define intended outcomes without an implementation. Rust-comparable
runtime performance is a target, not a measured result.

## Current structure

This is a single repository containing the project brief, development guidance,
and Git text-file conventions. No application framework or external dependency
is required for this stage.

| Path | Responsibility |
| --- | --- |
| `README.md` | Project entry point and current status |
| `AGENTS.md` | Project-specific contributor instructions |
| `docs/specs/` | Scope and future language behavior specifications |
| `docs/development/` | Setup, commands, and verification guidance |
| `.gitattributes` | Text and line-ending conventions, including `.ngbl` files |

There are no implementation modules, deployment surfaces, persistence layers,
authentication systems, or external service integrations. Their boundaries will
be documented if introduced.

## Open decisions

- The first programming task Langible should support.
- Full grammar, type system, and remaining runtime behavior.
- Interpreter, compiler, or another execution model.
- Implementation language, toolchain, and supported platforms.
- License and distribution model.

The repository remains independent of an implementation toolchain while these
choices are resolved. It cannot yet execute `.ngbl` programs.
