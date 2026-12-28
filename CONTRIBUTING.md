# Contributing

Bug reports, ideas and pull requests are welcome. For anything larger than a fix, please open an issue
first so we can agree on the direction.

## Getting started

You need Rust 1.89 or newer, and Git.

```sh
cargo run -- help
cargo test
```

The tests use throwaway folders and never touch your own notes. To try things by hand, do the same:

```sh
export YESTER_CONFIG=/tmp/yester-try/config.yaml
cargo run -- setup --local --path /tmp/yester-try/notes
cargo run -- add hello
```

[How the code is organised](docs/ARCHITECTURE.md) explains where things go.

## Before you open a pull request

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- Add a test for what you changed. `tests/` has examples for every command.
- Update `README.md` when something changes for users, and add a line to `CHANGELOG.md`.
- Notes written by older versions must keep working.

## What fits

yester should stay quick to use and easy to understand. Good additions save people typing or help them
find something. Accounts, servers and a database are out of scope.
