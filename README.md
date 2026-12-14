# Langible

Langible is a programming language project. Its name combines **language** and
**legible**, pronounced **LAN-juh-buhl**, like *tangible*. Langible source files
use the `.ngbl` extension.

The project is in the language design stage. The selected syntax direction uses
compact `let`/`var` declarations, explicit `set` updates, descriptive collection
operations, and `end` blocks. The full grammar, remaining semantics, implementation
stack, and execution model are still open. There is no compiler, interpreter, or
runnable example yet.

## Project documents

- [Overview and project structure](docs/overview.md)
- [Initial scope](docs/specs/initial-scope.md)
- [Selected syntax direction and intended examples](docs/specs/language-syntax.md)
- [Local setup](docs/development/setup.md)
- [Available commands](docs/development/commands.md)
- [Verification](docs/development/testing.md)
- [Contributor instructions](AGENTS.md)

The first implementation milestone is to complete the behaviour needed for one small
`.ngbl` program, select the implementation stack and execution model, then build and
test the smallest implementation that runs that program.
