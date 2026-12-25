# Release-readiness verification — 2026-12-25

## Clean staging checkout

The project was archived without `.git` or `target` (1,024,000-byte source archive) into a fresh temporary directory. From that clean tree, using a fresh target directory, the following passed:

- `cargo test --locked --workspace --all-targets`: **79 Windows tests**, including native ConPTY
- `cargo clippy --locked --all-targets --all-features -- -D warnings`
- `cargo build --locked --release`
- Release executable reports `opsis 0.1.0`

The Fedora server independently built and tested from a copied project snapshot without `.git` or `target`: **84 Linux tests** passed on the final source, in addition to the recorded PTY, resource, stress and multiplexer audits.

## Packaged artifacts

`dist/` contains the tested Windows MSVC release executable and zip, and the static Linux x86_64 musl tar archive. The checksums are:

```text
d8f2e7644bb80fe3af4118dda82216fe185b909dabc40a426a83dd2b982f9c8a  opsis-v0.1.0-x86_64-pc-windows-msvc.exe
1f7b06362f92fd71d56cb51b22a1d2c2223469f047bc4bd99f1e654a72e16a7d  opsis-v0.1.0-x86_64-pc-windows-msvc.zip
ff62a02f31fab61a1aad4a2e69dbba6334e6f03f91a5ffe51a03543423f32690  opsis-v0.1.0-x86_64-unknown-linux-musl.tar.gz
```

`dist/SHA256SUMS.txt` is machine-readable. These artifacts are locally produced and checksummed; they have not been uploaded as a GitHub Release.

## CI reachability and release blockers

The project contains `.github/workflows/ci.yml` with Linux/macOS/Windows test, clippy and release-build jobs and now uses `--locked`. However, the current git root is the parent repository `HellasDev/dev`, so a workflow file under `work/Cross-platform/TUI/Opsis/.github/workflows` is not a repository-root workflow and cannot be dispatched by GitHub Actions. The planned standalone repository `https://github.com/HellasDev/Opsis` does not exist yet.

Consequently:

- No GitHub Actions run exists for this working tree.
- No real macOS runner has executed the native macOS tests or a Terminal/iTerm2 PTY smoke.
- No release has been published under `HellasDev/Opsis`.
- Creating/publishing a standalone repository and uploading release assets remain external release actions requiring an explicit repository visibility/ownership decision.

These are release blockers; the source, build, local artifacts and workflow are prepared and verified up to that boundary.
