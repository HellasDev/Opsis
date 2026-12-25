# Release-readiness verification

**Date:** 2026-12-25

## Clean staging build

The project was archived without `.git` or `target` into a fresh directory and
built with a fresh target directory. On Windows, the following passed:

- `cargo test --locked --workspace --all-targets`: 79 tests, including ConPTY.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`.
- `cargo build --locked --release`.
- The release executable reported `opsis 0.1.0`.

The Fedora server built and tested a separate copy without `.git` or `target`.
The final source passed 84 Linux tests, in addition to the recorded PTY,
resource, stress, and multiplexer checks.

## Packaged artifacts

GitHub Actions run [`51756446532`](https://github.com/HellasDev/Opsis/actions/runs/51756446532)
produced the tested Windows, Linux GNU, and macOS x86_64 executables. The Fedora
release build produced the static Linux musl archive.

```text
362c8e7dfc6f07734dc0f26eb7b5bb1edd1ee2a3ca35e142952f91172db698d8  opsis-v0.1.0-x86_64-apple-darwin.tar.gz
4615a8839f358ef3530de336f4f2c52b3e7a2621f714afadf4ee00ffee92586f  opsis-v0.1.0-x86_64-pc-windows-msvc.exe
f209a513e33e59e9d2bae3adfafe2358b516296f8d391586bb2ad58523665961  opsis-v0.1.0-x86_64-pc-windows-msvc.zip
c6dae733db209ae94a40befb5efc3630c4c5ee0ac037db414438275f17a9f99d  opsis-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
ff62a02f31fab61a1aad4a2e69dbba6334e6f03f91a5ffe51a03543423f32690  opsis-v0.1.0-x86_64-unknown-linux-musl.tar.gz
```

`SHA256SUMS.txt` is attached to the v0.1.0 release with the artifacts.

## Native CI

Run `51756446532` passed on all GitHub-hosted jobs:

- `ubuntu-latest`: locked tests, Clippy, and release build.
- `windows-latest`: native providers, ConPTY, and release build.
- `macos-26-intel`: native lsof, launchd, Unified Logging, storage, and process
  checks, a kernel-PTY flow, and release build.

The first macOS run exposed duplicate `lsof` socket rows across PID boundaries
and an incorrect remote-endpoint fixture. Both were fixed. The final job passed
44 library tests, 30 UI tests, 3 collector tests, 4 native provider tests, the
macOS PTY test, Clippy, and the release build.

These results close the automated Phase 6 and Phase 8 checks for v0.1.0.
Named interactive Terminal and iTerm2 sessions, physical macOS keyboards, and
legacy Windows conhost were not exercised by this record.
