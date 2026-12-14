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

## Ways to contribute

- **Report a bug.** Open an issue with the `.ngbl` source, the command you ran,
  the output you expected, and the output or diagnostic you got. Include your
  operating system and `rustc --version`.
- **Give readability feedback.** If a Langible program was hard to follow or edit,
  say what you expected it to do and where you got stuck. This evidence shapes the
  language as much as code does.
- **Propose a language feature.** Open an issue first. Describe the behavior,
  example programs with their expected results, rejected programs, and what stays
  out of scope. Language contracts are agreed before the compiler is expanded;
  unresolved parts stay marked as draft in `docs/specs/`.
- **Fix or improve the compiler.** Small fixes can go straight to a pull request.
  Larger changes should start with an issue so the approach can be agreed first.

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
4. Open a pull request that explains what changed, why, and how you verified it.
   Link the issue it resolves.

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

## Commits

Keep commits small and focused. Describe intent in the message using the existing
style, for example `feat(compiler): reject updates to let bindings` or
`docs(language): record numeric overflow contract`.

## License

By contributing, you agree that your contributions are licensed under the
[MIT License](LICENSE) that covers this project.
