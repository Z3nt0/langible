# Contributing to Langible

Thanks for helping. Langible is early, so the most useful contributions are often
questions, readability feedback, and bug reports, not only code.

Everyone taking part is expected to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Before you start

Read the [overview](docs/overview.md), the [selected syntax direction](docs/specs/language-syntax.md),
the [first compiler contract](docs/specs/first-compiler.md), and the
[numbers/list contract](docs/specs/numbers-and-collections.md). Before changing a
compiler stage or the native build driver, also read the
[compiler architecture](docs/architecture/compiler.md).

## What we accept

Langible follows a spec-first process: a language contract is agreed before the
compiler grows. That decides what a pull request can contain.

- **Bug fixes.** Welcome. A bug is a crash, a valid program the compiler rejects,
  an invalid program it accepts, wrong output, or a real performance regression.
  A change in agreed behavior is a feature, even when it is described as a fix.
- **Features that implement an agreed spec.** Welcome once the spec in
  `docs/specs/` is agreed and the pull request links the issue where it was agreed.
- **Documentation and examples.** Welcome when they describe what the compiler
  actually does.

These pull requests are closed without review:

- New language features or syntax changes with no agreed spec.
- Replacing the Rust-generation backend without an accepted
  [architecture decision](docs/adr/README.md).
- New third-party dependencies.
- Reformatting, renaming, or refactoring that is not needed for a fix.

## Ways to contribute

Issues use forms. Blank issues are turned off.

- **Report a bug** with the *Bug report* form: the `.ngbl` source, the command,
  the expected and actual output, your operating system, and `rustc --version`.
- **Give readability feedback** with the *Readability feedback* form. If a
  Langible program was hard to follow or change, say what you expected and where
  you got stuck. This evidence shapes the language as much as code does.
- **Propose a language feature** with the *Language proposal* form: the behavior,
  example programs and their output, programs that must be rejected, and what
  stays out of scope. Unresolved parts stay marked as draft in `docs/specs/`.
- **Help with triage.** Reproduce reported bugs, point out duplicates, and say
  when a bug is already fixed. Comment on an existing pull request instead of
  opening a competing one.

## Ground rules

- Keep the selected syntax conventions: `let`/`var` declarations, explicit `set`
  updates, `show` output, descriptive collection operations, and `end` blocks.
  Don't assume another language's grammar applies to Langible.
- Keep the Rust-generation backend. Changing it needs a new
  [architecture decision](docs/adr/README.md).
- The compiler targets Rust 2024, requires Rust 1.96 or later, and has no
  third-party dependencies. Keep `Cargo.lock` versioned.
- Use UTF-8 and LF line endings for `.ngbl` files.
- Update the [commands](docs/development/commands.md) and
  [verification](docs/development/testing.md) guides when you add tooling, and
  record implementation decisions and boundaries in `docs/`.

## Making a change

1. Fork the repository and create a branch from `main`.
2. For behavior changes, write the acceptance test first in `tests/` and watch it
   fail for the intended reason. Then implement it.
3. Run the checks below in order. They must all pass.
4. Open a pull request and fill in every section of the template.

```sh
cargo build --locked --offline
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo check --locked --offline --all-targets
cargo fmt --check
git diff --check
```

The native-execution tests need `rustc` and a working platform linker. See
[local setup](docs/development/setup.md) if any check fails because of your
environment. Say which platforms you tested; Windows x64 is the only verified
platform so far.

## Pull request rules

These rules apply to draft pull requests too.

- **One problem per pull request.** Put cleanups and unrelated fixes in their own
  pull requests.
- **Link the issue.** A small fix to an obvious bug can tick the small-fix box in
  the template instead. Everything else links an issue, and a feature links the
  issue where its spec was agreed.
- **Show evidence.** "Tests pass" is not enough. Name the test that failed before
  your change, give the commands you ran and what you saw, and say which
  platforms you tested.
- **At most three open pull requests per person.** A fourth is closed when it is
  opened.
- **Keep it mergeable.** A pull request that conflicts with `main` is labelled
  `needs-rebase`. It is closed if it still conflicts after seven days without
  activity.
- **Complete the description.** A pull request whose Problem, Change, Scope, or
  Verification section is empty is labelled `needs-info`, with a comment that says
  what is missing. It is closed if it stays incomplete for three days without
  activity. Editing the description removes the label.

Spam, automated mass pull requests, and attempts to get around these limits, such
as using a second account, lead to a block under the
[code of conduct](CODE_OF_CONDUCT.md).

### How the rules are enforced

[`pr-rules.yml`](.github/workflows/pr-rules.yml) checks the open-pull-request limit
and the description whenever a pull request is opened, reopened, or edited.
[`pr-sweep.yml`](.github/workflows/pr-sweep.yml) runs daily to label conflicts and
close idle pull requests. Both run
[`contribution-rules.cjs`](.github/scripts/contribution-rules.cjs).

Maintainers (owners, members, and collaborators) and bots are exempt. Trusted
contributors are listed in [`.github/VOUCHED`](.github/VOUCHED), one GitHub login
per line. They skip the open-pull-request limit and the `needs-rebase` closure,
but their descriptions are still checked. A maintainer adds a login there through
a pull request.

## Commits

Keep commits small and focused. Describe intent in the message using the existing
style, for example `feat(compiler): reject updates to let bindings` or
`docs(language): record numeric overflow contract`.

## License

By contributing, you agree that your contributions are licensed under the
[MIT License](LICENSE) that covers this project.
