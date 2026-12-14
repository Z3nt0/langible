# Local setup

Development requires Git, Rust 1.96 or later, and Cargo. The compiler uses Rust 2024
and no application framework or third-party crates. Keep the generated Cargo.lock
versioned.

Building native programs also requires a working platform linker. Windows x64
with the MSVC Rust toolchain and Visual Studio C++ Build Tools is the first verified
environment. The tests were developed with Rust/Cargo 1.96.0 and MSVC tools
14.44.35207. Other platforms have not been verified.

Install Rust using its official installation instructions. Confirm tools with:

```sh
rustc --version
cargo --version
rustup component list --installed
```

Clippy and rustfmt are required for verification. If absent, install the official
components with `rustup component add clippy rustfmt`. No component installation
is needed when they are already present.

The local checkout is at `C:\Users\anthony\anthony-git\langible`.

For another checkout, authenticate to GitHub with an account that has access to the
private repository, then run:

```sh
git clone https://github.com/Z3nt0/langible.git
cd langible
```

Check the repository's effective commit identity before committing:

```sh
git config --get user.name
git config --get user.email
```

Git identity configuration is local to each checkout. The initial checkout uses the
creator's existing Z3nt0 name and GitHub noreply email. Credentials are managed
outside the repository.

Read [the overview](../overview.md), [compiler architecture](../architecture/compiler.md),
and [first compiler contract](../specs/first-compiler.md) before changing the toolchain
or compiler behavior. Run the checks in [the command reference](commands.md), then
try the checked-in example:

```sh
cargo run --locked --offline -- run examples/hello.ngbl
```

Expected output is `Hello, Langible!` followed by LF. `check` does not need a backend
once the compiler executable is built. `build` and `run` require `rustc` on PATH.
The resulting native executable does not require an installed Rust toolchain.
