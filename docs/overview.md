# Project overview

Langible is a new programming language intended to use `.ngbl` source files. The
initial contributor is the language's creator. The target audience, use cases,
and language features remain open design decisions.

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

- Intended users and the first programming task Langible should support.
- Syntax, type system, and runtime behavior.
- Interpreter, compiler, or another execution model.
- Implementation language, toolchain, and supported platforms.
- License and distribution model.

Keeping the starter independent of a toolchain avoids committing to these choices
before the language's goals are defined. It also means this repository cannot yet
execute `.ngbl` programs.
