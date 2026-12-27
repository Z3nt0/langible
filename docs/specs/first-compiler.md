# First compiler milestone

Status: implementation acceptance contract, 2026-12-14.

This records the original text-only milestone. The implemented
[numbers and collections extension](numbers-and-collections.md) supersedes its
text-only expression and flat-scope restrictions while preserving its CLI and
text-program behavior.

The creator selected Rust + Cargo, Rust source generation, and native compilation
through `rustc`. The output word is `show`.

## Scope

The first runnable slice supports text literals, names, `let`, `var`, `set ... to`,
and `show`. It has one flat scope and one value type: immutable text. It does not
implement numeric expressions, collection operations, blocks, functions, comments,
or explicit type annotations. The broader [syntax direction](language-syntax.md)
remains the design baseline, with its unimplemented cases kept separate from
executed tests.

```text
let greeting = "Hello, Langible!"
var message = "Before"
set message to greeting
show message
```

Expected standard output is UTF-8 `Hello, Langible!` followed by LF, with exit code
zero. `show` writes a text value and a newline to standard output; it does not
return a value to the source program.

## Source contract

- Source files use `.ngbl` and UTF-8. Repository files use LF; the reader also
  accepts CRLF and an optional leading UTF-8 BOM.
- Each statement ends with a newline or end of file. Blank lines and surrounding
  spaces or tabs are allowed. Indentation does not create a scope.
- Names use ASCII letters or `_` initially, followed by ASCII letters, digits,
  or `_`. The words `let`, `var`, `set`, `to`, `show`, and `end` cannot name bindings.
- Text uses double quotes and can contain Unicode. Escapes are `\"`, `\\`, `\n`,
  `\r`, and `\t`. Raw line breaks, control characters, unknown escapes, and
  unterminated literals are rejected.
- A text expression is a literal or an already declared name. Declaration
  initializers and update expressions are evaluated at their statement.
- `let` prevents reassignment. `var` permits `set`. An update cannot declare a
  missing name or mutate the text value itself.
- Duplicate declarations are rejected in this milestone. Shadowing and nested
  scopes remain unimplemented.
- Bare `name = expression` updates are rejected. Extra tokens after a statement
  and unsupported constructs are errors.

Source diagnostics use `<path>:<line>:<column>: error: <message>`, with one-based
line and Unicode-character column numbers. Invalid input must fail before invoking
`rustc`, and diagnostics must not expose internal stack traces.

## Commands

| Proposed command | Contract |
| --- | --- |
| `langible check source.ngbl` | Parse and validate; do not invoke `rustc` or execute the program |
| `langible build source.ngbl [-o output]` | Compile a native executable without executing it |
| `langible run source.ngbl` | Compile in a temporary directory or reuse a [cached executable](../architecture/compiler.md#executable-cache), execute, and return its exit status |
| `langible --help` | Display command usage |
| `langible --version` | Display the compiler version |

The default build output is the input path with its extension replaced by the
platform's executable extension. Existing output files are never overwritten.
Builds create an isolated staging directory alongside the destination and publish
the binary using a non-overwriting hard link. A filesystem supporting hard links
is required for `build`. `run` needs only temporary-file support;
its cache is optional.

Input paths and process arguments are passed directly to operating-system APIs,
without a shell. Langible text must be escaped as data when generating Rust.
Temporary directories are cleaned up on success and failure; cleanup failures are
reported. Rust and a working native linker are build-time requirements. There are
no third-party Cargo dependencies or network calls during compilation.

Successful commands exit zero. Source, I/O, toolchain, and cleanup errors exit one.
Invalid CLI arguments exit two. Native program failure is propagated by `run`.

## Acceptance criteria

- Build and run the text example with exact output, including Unicode and escapes.
- Show the old and new text around a `set` update.
- Reject immutable, missing, duplicate, reserved, and bare-assignment targets.
- Reject invalid UTF-8, malformed strings, unknown names, and extra tokens.
- Keep source line and column information in diagnostics, including after CRLF.
- Treat Rust-looking string contents as text, with no code execution.
- `check` works without a native toolchain on `PATH`.
- Building does not execute the source program or overwrite an existing output.
- Paths containing spaces and Unicode work for source and output.
- Missing toolchain and failed backend invocations produce readable errors.
- Native binaries execute independently of the compiler and source file.

These criteria must become executable tests. This milestone does not establish
performance parity with Rust or improvements in human comprehension.
