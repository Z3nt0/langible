# Available commands

Run these from the repository root:

| Command | Purpose |
| --- | --- |
| `git status --short --branch` | Inspect the working tree and branch |
| `git diff --check` | Check unstaged changes for whitespace errors |
| `git diff --cached --check` | Check staged changes for whitespace errors |
| `git check-attr text eol -- example.ngbl` | Inspect Langible source-file conventions |
| `git log -1 --format=fuller` | Inspect the latest commit and identity |
| `git remote -v` | Inspect configured remotes |

There are no configured build, test, lint, typecheck, or formatting commands. There
is no Langible executable. Add exact commands here when an implementation stack is
selected and its tooling is introduced.
