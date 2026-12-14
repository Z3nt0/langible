# Local setup

The documentation starter requires Git. No SDK, runtime, framework, or package
manager is required yet.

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

Read [the overview](../overview.md) and [initial scope](../specs/initial-scope.md)
before selecting a toolchain.
