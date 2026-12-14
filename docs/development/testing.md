# Verification

The starter has no implementation, automated test suite, build manifest, or CI
workflow. Build, test, lint, typecheck, and formatting checks do not apply yet.

## Structural checks

- Verify all relative Markdown links resolve to tracked documents.
- Run `git diff --cached --check` before the initial commit.
- Run `git check-attr text eol -- example.ngbl`; expect `text: set` and `eol: lf`.
  The example path checks attributes without defining a source program.
- Inspect the commit identity and GitHub remote.
- Confirm the local commit matches `origin/main` after publishing.
- Confirm a clean working tree and the independent T3 Code project registration.

These checks validate repository setup. They do not evaluate agent behavior or
demonstrate that any Langible program can execute.

## Future implementation tests

When language behavior and the toolchain are selected, derive executable tests
from the agreed examples and error cases before implementing them. Cover source
handling, valid-program output, and useful diagnostics for invalid input. Record
the resulting commands in [the command reference](commands.md).
