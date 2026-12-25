# Contributing to Opsis

Thank you for helping improve Opsis. Contributions are welcome through focused
issues and pull requests. Read the technical design document before changing
behavior: [`serv-technical-plan-app-tui-menonoma-Opsis.md`](serv-technical-plan-app-tui-menonoma-Opsis.md)
is the project's durable source of truth.

## Before starting

- Search existing issues and pull requests to avoid duplicate work.
- For a substantial feature, open an issue describing the user problem before
  implementing it.
- The v1 action set is intentionally limited to process termination and service
  lifecycle control. Arbitrary shell execution, firewall/mount/interface
  mutation and fleet management are outside scope.
- Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Development setup

Opsis requires Rust 1.95 or newer, edition 2024, and a native linker for the
target OS.

```sh
cargo build --locked
cargo test --locked --workspace --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

Windows includes a native ConPTY smoke test. macOS includes native kernel-PTY,
lsof, launchd and Unified Logging coverage. Linux native tests exercise system
data, `/proc/net`, systemd/journald and sacrificial process control when the
host exposes those resources. An unavailable host facility should be reported
honestly, never emulated in shared UI code.

## Design rules

- Keep native APIs, OS paths, external commands and target-conditioned code
  inside `src/platform/`; target selection may appear only in
  `src/platform/mod.rs`.
- Shared behavior belongs in core, application or UI code and must remain
  OS-neutral.
- A new capability, mutation, trusted command, persistent process or data source
  with different semantics needs an ADR and an update to the technical plan
  before implementation.
- Untrusted command lines, service text and logs must pass through the bounded
  presentation sanitizer before reaching terminal cells.
- UI work must preserve the shared keyboard contract, measured responsive
  layout, stable selection and ASCII/no-color behavior. Add rendered-buffer or
  PTY coverage for visible regressions.
- Tests must never control production services or kill unrelated processes.
  Native mutation tests may target only resources created by that test.

## Pull requests

- Keep each change reviewable and explain what user-visible behavior changed.
- Add or update tests and documentation in the same change.
- Run formatting, clippy and tests before opening the pull request.
- Sign commits with `git commit -s` to certify the Developer Certificate of
  Origin, or explicitly state in the pull request that you retain the right to
  submit the work under the project license.
- Changes to CI workflows, build scripts, release jobs or signing configuration
  receive explicit review because they affect release provenance.

## License

Opsis is licensed under either the MIT License or Apache License 2.0, at your
option. Unless you explicitly state otherwise, by submitting a contribution you
agree to license it under these same terms, without additional restrictions.

## Conduct

Participation is governed by [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Be
respectful, assume good faith and focus feedback on the work and its users.
