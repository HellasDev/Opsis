## Summary

Describe the user-visible problem and the resulting behavior.

## Validation

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --all-targets --all-features -- -D warnings`
- [ ] `cargo test --locked --workspace --all-targets`
- [ ] Native behavior was tested on every affected OS, or the unverified host is
      stated explicitly.
- [ ] UI changes were checked with rendered tests and, when applicable, at
      compact, standard and wide terminal sizes in Unicode and ASCII profiles.

## Documentation and contracts

- [ ] The technical plan and ADRs are updated when a contract changed.
- [ ] Tests do not control production services or kill unrelated processes.
- [ ] Build scripts, workflows and release/signing behavior received explicit
      review when changed.
- [ ] This contribution is submitted under MIT OR Apache-2.0 and is DCO
      signed-off (`git commit -s`).

## Evidence

Add relevant command output, screenshots, recordings or concise notes about
failure, stale, restricted and unsupported states.
