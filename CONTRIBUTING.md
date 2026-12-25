# Contributing to Opsis

Contributions are welcome through focused issues and pull requests. Before
changing behavior, read the relevant parts of
[docs/TECHNICAL_PLAN.md](docs/TECHNICAL_PLAN.md). It is the project's design
contract, and the ADRs under [docs/adr](docs/adr/) explain the decisions behind
it.

## Before you start

- Search existing issues and pull requests before starting work.
- Open an issue for a substantial feature or a change to a public contract.
- Keep v1 actions limited to process termination and service lifecycle control.
  Opsis does not provide arbitrary shell execution, firewall or interface
  reconfiguration, mount mutation, or fleet management.
- Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Development

Opsis requires Rust 1.95 or newer, edition 2024, and a native linker for the
target operating system.

```sh
cargo build --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets
```

The test suite includes native process and host checks where the operating
system exposes them, a Windows ConPTY test, a macOS PTY test, and Linux checks
for system data, sockets, services, logs, and a sacrificial child process. A
missing host facility must produce an explicit unavailable or permission state.

Tests must not alter production services or terminate unrelated processes.
Mutation tests may target only a child process, service, or other fixture created
by that test.

## Design rules

- Keep native APIs, operating-system paths, external commands, and target checks
  inside `src/platform/`. Target selection belongs in `src/platform/mod.rs`.
- Keep shared core, application, and UI behavior independent of the host OS.
- Record a new capability, mutation, trusted command, persistent process, or
  data source with different semantics in an ADR before implementing it. Update
  the technical plan when the user-visible contract changes.
- Pass command lines, service text, logs, and error text through the bounded
  presentation sanitizer before sending them to the terminal.
- Preserve the shared keyboard contract, stable selection, measured responsive
  layout, mouse hit targets, and ASCII/no-color behavior. Add a rendered-buffer
  or native terminal test for a visible regression.
- Keep data limits, timeouts, cancellation, and failure states inside the
  provider or worker that owns them. Do not move them into the UI as guesses.

## Pull requests

Describe the user-visible problem and the behavior after the change. Include the
affected platforms and the checks performed. Add tests and documentation in the
same change.

Sign commits with `git commit -s` to certify the Developer Certificate of Origin,
or state in the pull request that you have the right to submit the work under the
project license. Changes to CI, build scripts, release jobs, or signing setup
need explicit review because they affect release provenance.

Participation is governed by [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## License

Opsis is licensed under MIT OR Apache-2.0. Unless you explicitly state otherwise,
contributions are accepted under the same terms without additional restrictions.
