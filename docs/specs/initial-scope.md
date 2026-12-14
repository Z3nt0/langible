# Initial scope

## Confirmed requirements

- Create a new project named Langible.
- Use `.ngbl` as the language's source file extension.
- Use the creator's Z3nt0 Git identity.
- Support a design goal of understandable, reviewable, and safely editable code for
  nontechnical people and AI-assisted programmers.
- Use compact `let`/`var` declarations, explicit `set` updates, descriptive
  collection operations, and `end` blocks as the selected syntax direction.
- Implement the compiler in Rust with Cargo, generate Rust, and invoke `rustc`
  for native executables. Use `show` for standard-output text.

The [language syntax specification](language-syntax.md) records these selected
conventions, intended examples, and unresolved decisions. The initial repository
setup below predates these language-design and implementation decisions. The
[first compiler contract](first-compiler.md) defines the implemented subset.

The creator later approved checked signed 64-bit integers and eager integer lists.
The [numbers and collections contract](numbers-and-collections.md) defines this
implemented extension and supersedes the first milestone's text-only limits.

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
- The initial documentation stated that no implementation or build tooling existed.
  Current documentation must distinguish implemented features from drafts.

## Exclusions

The initial documentation starter excluded compiler work. The creator subsequently
approved Rust + Cargo and starting implementation. The first compiler slice added
text declarations, updates, and output; the next added checked integer expressions
and eager list pipelines; the third added typed value functions, Boolean operators,
and `if`/`while`/`for each` blocks. A language server, third-party dependencies,
and deployment remain outside the implemented scope.

## Next specification

Agree on the next language contract before adding further numeric types, collection
operations, or control flow. Carry selected conventions forward; keep unresolved
proposals explicitly draft. Human readability and runtime performance need separate
evaluation.
