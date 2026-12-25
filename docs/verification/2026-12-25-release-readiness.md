# Release-readiness verification — 2026-12-25

## Clean staging checkout

The project was archived without `.git` or `target` (1,024,000-byte source archive) into a fresh temporary directory. From that clean tree, using a fresh target directory, the following passed:

- `cargo test --locked --workspace --all-targets`: **79 Windows tests**, including native ConPTY
- `cargo clippy --locked --all-targets --all-features -- -D warnings`
- `cargo build --locked --release`
- Release executable reports `opsis 0.1.0`

The Fedora server independently built and tested from a copied project snapshot without `.git` or `target`: **84 Linux tests** passed on the final source, in addition to the recorded PTY, resource, stress and multiplexer audits.

## Packaged artifacts

GitHub Actions run [`51756446532`](https://github.com/HellasDev/Opsis/actions/runs/51756446532) produced the tested Windows, Linux GNU and macOS x86_64 release executables. The static Linux musl archive was produced by the recorded Fedora release build. The release asset checksums are:

```text
362c8e7dfc6f07734dc0f26eb7b5bb1edd1ee2a3ca35e142952f91172db698d8  opsis-v0.1.0-x86_64-apple-darwin.tar.gz
4615a8839f358ef3530de336f4f2c52b3e7a2621f714afadf4ee00ffee92586f  opsis-v0.1.0-x86_64-pc-windows-msvc.exe
f209a513e33e59e9d2bae3adfafe2358b516296f8d391586bb2ad58523665961  opsis-v0.1.0-x86_64-pc-windows-msvc.zip
c6dae733db209ae94a40befb5efc3630c4c5ee0ac037db414438275f17a9f99d  opsis-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
ff62a02f31fab61a1aad4a2e69dbba6334e6f03f91a5ffe51a03543423f32690  opsis-v0.1.0-x86_64-unknown-linux-musl.tar.gz
```

`SHA256SUMS.txt` is attached to the GitHub Release with the same assets.

## Published repository and native CI

The public standalone repository is <https://github.com/HellasDev/Opsis>. Run `51756446532` completed successfully on all three GitHub-hosted native jobs:

- `ubuntu-latest`: locked clippy, tests and release build.
- `windows-latest`: native providers, ConPTY TUI flow and release build.
- `macos-26-intel`: native lsof/launchd/Unified Logging/storage/process tests, real macOS PTY TUI flow and release build.

The first macOS run caught and led to fixes for duplicate `lsof` socket rows across PID boundaries and an incorrect remote-endpoint fixture. The final native runner passed all 44 library tests, 30 UI tests, 3 collector tests, 4 native provider tests and the macOS PTY test, followed by clippy and release build.

This closes the recorded automated Phase 6 and Phase 8 gates for the published v0.1.0 release. Named interactive Terminal/iTerm2 sessions, a Greek physical keyboard on macOS and legacy Windows conhost remain outside the automated record and are not claimed as manually exercised.
