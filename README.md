# Langible

Langible is a programming language project. Its name combines **language** and
**legible**, pronounced **LAN-juh-buhl**, like *tangible*. Langible source files
use the `.ngbl` extension.

The first compiler milestone supports text literals, `let`/`var` declarations,
explicit `set` updates, and `show` output. It is written in Rust with Cargo and
generates Rust source that `rustc` compiles into native executables.

Descriptive collection operations and `end` blocks are the selected direction for
later language features. Numbers, collections, blocks, and functions are not
implemented yet. Runtime performance and human readability have not been benchmarked.

## Try it

Install Rust 1.96 or later and a native linker, then run:

```sh
cargo run --locked --offline -- check examples/hello.ngbl
cargo run --locked --offline -- run examples/hello.ngbl
```

The [example](examples/hello.ngbl) updates a text binding and prints:

```text
Hello, Langible!
```

On Windows, build and execute a standalone binary:

```powershell
cargo run --locked --offline -- build examples/hello.ngbl -o target/hello.exe
.\target\hello.exe
```

Existing output files are never overwritten; use a new output name for another
build. `check` validates without invoking `rustc`. `run` compiles and executes in
a temporary directory. Windows x64 is the first verified platform.

## Project documents

- [Overview and project structure](docs/overview.md)
- [Initial scope](docs/specs/initial-scope.md)
- [Selected syntax direction and intended examples](docs/specs/language-syntax.md)
- [First compiler contract](docs/specs/first-compiler.md)
- [Compiler architecture](docs/architecture/compiler.md)
- [Local setup](docs/development/setup.md)
- [Available commands](docs/development/commands.md)
- [Verification](docs/development/testing.md)
- [Contributor instructions](AGENTS.md)

Future work must settle numeric and collection contracts before implementing the
remaining syntax examples. See the [verification guide](docs/development/testing.md)
for the automated checks and unverified areas.
