# Developer preview

The preview is for people who want to try Langible on Windows x64. It installs
from source with Cargo. There are no prebuilt downloads yet: Langible needs
`rustc` to build and run programs, so anyone running it already has the tools to
install it this way.

The language can still change between commits. Version 0.1.0 makes no
compatibility promise.

## Before you start

You need Git, Rust 1.96 or later with the MSVC toolchain, and Visual Studio C++
Build Tools. [Local setup](setup.md) has the verified versions.

## Install

```sh
git clone https://github.com/Z3nt0/langible.git
cd langible
cargo install --locked --path .
langible --version
```

The last command prints `langible 0.1.0`. Cargo installs `langible` in
`.cargo\bin` under your user folder. If the command is not found, add that
folder to PATH and open a new terminal.

## Run and edit the score report

```sh
langible check examples/score-report.ngbl
langible run examples/score-report.ngbl
```

`check` prints nothing when the program is valid. `run` prints the cutoff, the
three students who qualify, and a total of `3`. The
[score report guide](../specs/score-report.md#sample-output) has the full output
and a cutoff edit to try.

To make a standalone program:

```powershell
langible build examples/score-report.ngbl -o target/score-report.exe
.\target\score-report.exe
```

The executable runs without Langible or Rust. `build` never replaces an existing
file, so delete the old executable or choose another name before building again.

## Read an error

Put quotes around Cai's score so that it reads `"Cai" to "84"`, then run `check`
again:

```text
examples/score-report.ngbl:6:14: error: expected integer, found text
```

The numbers are the line and column. Line 6 is Cai's entry, where the report
needs an integer. Remove the quotes to fix it.

| Message | What to do |
| --- | --- |
| `could not start rustc` | Install Rust, or add `.cargo\bin` to PATH, then open a new terminal. |
| `native compilation failed` | Check that Visual Studio C++ Build Tools are installed. |
| `output '...' already exists` | Delete that file or pass a different name to `-o`. |

## Update or remove

From the checkout, run `git pull` and then `cargo install --locked --path .` to
update. Run `cargo uninstall langible` to remove it.

## What has been verified

On 2026-12-16, an anonymous clone of the public repository, with the pending
score-report changes copied in, was installed and used on Windows x64 with Rust
1.96.0. These steps passed:

- The build, all 92 tests, Clippy, typecheck, and formatting
- Install, reinstall, and uninstall
- `check`, `run`, and `build` on the score report, and running the executable
  with an empty PATH
- The cutoff edit, the error above, and the missing-`rustc` and existing-output
  messages

This used a development machine that already had Rust and the Build Tools.
Installing those tools on a clean machine, and the message for a missing linker,
have not been tested. Other platforms have not been verified.

## Check a clean machine

Use a Windows x64 machine, or a new Windows user account, that has never had
Rust or Visual Studio installed. Record each tool's version and anything that
differs from these steps.

1. Install Git.
2. Install Rust 1.96 or later from the official Rust installer, choosing the
   default MSVC toolchain. Record whether the installer offered to install the
   Visual Studio prerequisites, and decline that offer for now.
3. Follow [Install](#install). Then run `langible run examples/score-report.ngbl`
   before the Build Tools are installed. Record the exact message. It should be
   `native compilation failed`, or a message about the missing linker.
4. Install Visual Studio C++ Build Tools with the C++ desktop workload, open a
   new terminal, and run the score report again. It should print the output in
   [the score report guide](../specs/score-report.md#sample-output).
5. Run the cutoff edit and the error in [Read an error](#read-an-error), and
   build and run the standalone program.

Add the date, versions, and outcome to [What has been verified](#what-has-been-verified),
and update the message table if step 3 printed something else.
