# Initial scope

## Confirmed requirements

- Create a new project named Langible.
- Use `.ngbl` as the language's source file extension.
- Use the creator's Z3nt0 Git identity.

## Starter setup

Create an independent Git repository on `main`, with project documentation and
text-file conventions. Keep the initial GitHub repository private and register the
local folder as a Langible project in T3 Code.

## Acceptance criteria

- The local repository exists independently of the z-agentic checkout.
- The repository records the Langible name and `.ngbl` extension consistently.
- Git identifies `.ngbl` files as text with LF line endings.
- The initial commit uses the configured Z3nt0 identity.
- The GitHub repository belongs to Z3nt0, is private, and matches the local commit.
- T3 Code registers the Langible folder as its own project.
- Documentation states that no language implementation or build tooling exists yet.

## Exclusions

The starter does not define language syntax or semantics, select an implementation
stack, install dependencies, implement a compiler or interpreter, add a language
server, or configure deployment.

## Next specification

Define the intended users, first use case, a representative `.ngbl` program,
expected output, and invalid-input behavior before implementation. Treat proposed
syntax as draft until selected by the creator.
