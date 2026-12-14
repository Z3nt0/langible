# Initial scope

## Confirmed requirements

- Create a new project named Langible.
- Use `.ngbl` as the language's source file extension.
- Use the creator's Z3nt0 Git identity.
- Support a design goal of understandable, reviewable, and safely editable code for
  nontechnical people and AI-assisted programmers.
- Use compact `let`/`var` declarations, explicit `set` updates, descriptive
  collection operations, and `end` blocks as the selected syntax direction.

The [language syntax specification](language-syntax.md) records these selected
conventions, intended examples, and unresolved decisions. The initial repository
setup below predates this language-design decision.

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

The current work records language-design decisions without selecting an
implementation stack, installing dependencies, implementing a compiler or
interpreter, adding a language server, or configuring deployment. The full grammar
and remaining semantics are still open.

## Next specification

Choose the first use case and implementation stack. Complete the grammar and
semantics needed for a representative `.ngbl` program, including expected output
and invalid-input behavior, before implementation. Carry the selected syntax
conventions forward; keep unresolved proposals explicitly draft.
