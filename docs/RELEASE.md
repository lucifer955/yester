# Making a release

1. Set the version in `Cargo.toml` and run `cargo check`, so `Cargo.lock` follows.
2. In `CHANGELOG.md`, rename "Unreleased" to the version and today's date.
3. Merge to `main` and wait for CI to pass.
4. Tag it: `git tag v1.2.3 && git push origin v1.2.3`.

The Release workflow builds and tests Linux, macOS and Windows. Once all of them work, it publishes one
GitHub release with every download and its `.sha256` file. The install scripts always fetch the latest release, so try one
of them afterwards and run `yester --version`.
