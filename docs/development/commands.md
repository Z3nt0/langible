# Available commands

Run these from the repository root. Rust 1.96 or later is required.

## Compiler verification

Run in this order:

| Command | Purpose |
| --- | --- |
| `cargo build --locked --offline` | Build the compiler |
| `cargo test --locked --offline` | Run unit, integration, and documentation tests |
| `cargo test --locked --offline --test stack_headroom -- --ignored --nocapture` | Optional: measure the [stack nested programs need](testing.md#recursion-stack) |
| `cargo clippy --locked --offline --all-targets -- -D warnings` | Lint all targets |
| `cargo check --locked --offline --all-targets` | Typecheck all targets |
| `cargo fmt --check` | Verify Rust formatting |
| `LANGIBLE_FUZZ_CASES=200000 LANGIBLE_FUZZ_SEED=123 cargo test --locked --offline --test fuzz -- --nocapture` | Optional longer [front-end fuzz campaign](testing.md#compiler-fuzzing) in Git Bash |

Cargo.lock is committed. There are no third-party dependencies, so these commands
do not require registry access. The native-execution tests require `rustc` and a
working platform linker.

## Continuous verification

On pushes to `main` and pull requests, [CI](../../.github/workflows/ci.yml)
runs formatting, Clippy, tests, benchmark compilation, and the hello example on
Windows using Rust 1.96.0. A non-blocking Linux job runs the same commands as a
platform assessment; it does not establish Linux support. CI compiles the
benchmark with `cargo bench --no-run --locked` but does not run measurements.
A separate job runs the contribution rules tests.

## Contribution rules

| Command | Purpose |
| --- | --- |
| `node --test .github/scripts/contribution-rules.test.cjs` | Test the scripts that enforce the [pull request rules](../../CONTRIBUTING.md#pull-request-rules) |

The test uses only Node's built-in test runner and needs no packages.

## Langible commands

| Command | Purpose |
| --- | --- |
| `cargo run --locked --offline -- --help` | Display CLI usage |
| `cargo run --locked --offline -- check examples/hello.ngbl` | Check source without invoking a native backend |
| `cargo run --locked --offline -- check examples/hello.ngbl --message-format json` | Check source and print the result as JSON for an editor |
| `cargo run --locked --offline -- format examples/hello.ngbl` | Rewrite a source file in the canonical layout |
| `cargo run --locked --offline -- format examples/hello.ngbl --check` | Print the path and exit 1 if the file would change, without writing it |
| `cargo run --locked --offline -- run examples/hello.ngbl` | Compile and run the example in temporary storage |
| `cargo run --locked --offline -- run examples/numbers.ngbl` | Exercise integer updates, arithmetic, and comparisons |
| `cargo run --locked --offline -- run examples/collections.ngbl` | Exercise filtering, transformation, sorting, and take |
| `cargo run --locked --offline -- run examples/sentence-pipeline.ngbl` | Exercise the sentence syntax for declarations, filtering, addition, and display |
| `cargo run --locked --offline -- run examples/dictionaries.ngbl` | Exercise ordered dictionaries, updates, fallback lookup, and iteration |
| `cargo run --locked --offline -- run examples/functions.ngbl` | Exercise typed functions, Boolean operators, and control-flow blocks |
| `cargo run --locked --offline -- run examples/linear-search.ngbl` | Find the first matching position, or zero if the target is absent |
| `cargo run --locked --offline -- run examples/frequency-counting.ngbl` | Count repeated integers in first-seen order |
| `cargo run --locked --offline -- run examples/binary-search.ngbl` | Find a target in a sorted integer list using sentence syntax and one-based indexed reads |
| `cargo run --locked --offline -- run examples/breadth-first-search.ngbl` | Find the fewest steps from one place to each place it can reach, using a queue |
| `cargo run --locked --offline -- run examples/named-routes.ngbl` | Find the fewest steps between named places, using a queue of text |
| `cargo run --locked --offline -- run examples/depth-first-search.ngbl` | Number places in depth-first visit order, using a stack |
| `cargo run --locked --offline -- run examples/tree-traversal.ngbl` | Total folder sizes and count folder levels with recursion |
| `cargo run --locked --offline -- run examples/student-roster.ngbl` | Read, change, and return named records held in a list |
| `cargo run --locked --offline -- run examples/missing-student.ngbl` | Look up students by name, and handle, replace, or pass on a failure |
| `cargo run --locked --offline -- run examples/tickets.ngbl` | Change a caller's list, and look at, change, give away, and release a resource |
| `cargo run --locked --offline -- run examples/roster/report.ngbl` | Use a record and a function that can fail from a second file, `people.ngbl` |
| `cargo run --locked --offline -- run examples/score-report.ngbl` | List the students who meet an editable score cutoff and count them |
| `cargo run --locked --offline -- run examples/score-report-from-file.ngbl examples/scores.txt 80` | Read the sample roster and show the three students who meet the cutoff |
| `cargo run --locked --offline -- build examples/hello.ngbl -o target/hello.exe` | Build a standalone Windows executable |
| `cargo build --locked --offline --release` | Build an optimized Langible compiler |
| `cargo bench --locked --offline --bench runtime` | Compare Langible with handwritten Rust for the [performance baseline](performance.md) |
| `cargo bench --locked --offline --bench runtime -- --compile` | Measure front end, object generation, estimated linking, and native builds for all workloads and examples |
| `cargo install --locked --path .` | Install the `langible` command for the [developer preview](developer-preview.md) |
| `cargo uninstall langible` | Remove the installed command |

After the Windows build, execute `.\target\hello.exe` in PowerShell. Explicit
outputs must have existing parent directories and must not already exist. Without
`-o`, `build` replaces the source extension with the platform executable extension
to choose an output name; it still refuses to overwrite an existing file.

Give `check`, `build`, and `run` the start file of a program in several files. They
find the others through its [`use` lines](../specs/modules.md). `format` changes only
the file it is given, so run it on each file.

`format` needs a file that parses, but not one that passes `check`. Neither `format`
nor JSON output needs `rustc`. The
[formatter and editor diagnostics contract](../specs/formatter-and-editor-diagnostics.md)
defines the layout, the JSON fields, and the exit codes.

To check every checked-in program in Git Bash, run:

```sh
for file in examples/*.ngbl examples/roster/*.ngbl benches/workloads/*.ngbl; do
    cargo run --quiet --locked --offline -- format "$file" --check
done
```

It prints nothing when every file is canonical.

`run` reuses the executable from an earlier run of the same program. Set these
environment variables to change that:

| Variable | Effect |
| --- | --- |
| `LANGIBLE_NO_CACHE=1` | Compile on every run and store nothing |
| `LANGIBLE_CACHE_DIR=<directory>` | Keep executables in this directory instead of the [default location](../architecture/compiler.md#executable-cache) |

It is safe to delete the cache directory at any time.

`cargo run` launches the compiler; the later `run` is Langible's own subcommand.
See the [first compiler contract](../specs/first-compiler.md) for CLI behavior and
the [numbers/list extension](../specs/numbers-and-collections.md) for expression
syntax and runtime errors, and the
[functions and control-flow contract](../specs/functions-and-control-flow.md) for
functions, blocks, and Boolean operators.

## Program arguments and files

`langible run source.ngbl [arguments...]` passes everything after the source path
to the program, including `--` and values starting with `-`. Quote a path that
contains spaces. The required count equals the highest argument position read,
or zero if there are no argument reads. A wrong count exits 1 before any output.
`check` and `build` take no program arguments and do not read the roster.

To reuse one executable from the repository root in PowerShell, run:

```powershell
cargo run --locked --offline -- build examples/score-report-from-file.ngbl -o target/report.exe
.\target\report.exe examples/scores.txt 80
.\target\report.exe examples/scores.txt 85
```

Both `run` and the built executable resolve paths from the current directory.
The [roster](../../examples/scores.txt) stays separate from the executable.
Use UTF-8 with one `name, score` per line, without headers or quoted cells.
See [external inputs](../specs/external-inputs.md) for the format and diagnostics.

## Repository checks

| Command | Purpose |
| --- | --- |
| `git status --short --branch` | Inspect the working tree and branch |
| `git diff --check` | Check unstaged changes for whitespace errors |
| `git diff --cached --check` | Check staged changes for whitespace errors |
| `git check-attr text eol -- example.ngbl` | Inspect Langible source-file conventions |
| `git log -1 --format=fuller` | Inspect the latest commit and identity |
| `git remote -v` | Inspect configured remotes |

Structural repository checks complement the executable compiler tests. They do not
establish human readability or runtime performance.
