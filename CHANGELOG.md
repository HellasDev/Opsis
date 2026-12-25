# Changelog

All notable changes to Opsis are documented here. Releases follow
[Semantic Versioning](https://semver.org/), and entries use the structure from
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.2] - 2026-12-25

### Added

- New Opsis artwork in the README and native launcher icons for Windows, Linux,
  and macOS.
- Windows installation into the Start Menu, a Linux desktop entry installer,
  and a macOS `Opsis.app` bundle.
- A Buy Me a Coffee support section and QR code in the README.
- Packaged Windows, Linux, and macOS release artifacts in CI.

### Changed

- Updated GitHub Actions checkout and artifact-upload actions and the direct
  Windows API dependency through Dependabot changes.

### Fixed

- Bounded CI job and Cargo step execution so a stalled runner cannot remain
  active indefinitely.

## [0.1.1] - 2026-12-25

### Added

- MIT OR Apache-2.0 licensing and contribution terms.
- Community, security, privacy, and code-signing policies.
- Issue, pull-request, and dependency-maintenance templates.
- Windows product and version metadata for release provenance.

### Fixed

- Made the worker-panic isolation test wait independently for the Process
  collector on slower CI runners.

## [0.1.0] - 2026-12-25

### Added

- Live Linux, macOS, and Windows host inspection in six TUI views.
- Live Inspectors with guarded process and service actions.
- Native interfaces, sockets, services, mounted storage, and logs.
- Sorting, filtering, log follow and wrapping, responsive Help, and mouse input.
- Unicode and complete ASCII layouts with bounded text sanitization.
- Native CI, PTY and ConPTY tests, and release builds.
- Fedora tests covering PTYs, tmux, GNU Screen, resources, stress, and latency.

[0.1.0]: https://github.com/HellasDev/Opsis/releases/tag/v0.1.0
[0.1.1]: https://github.com/HellasDev/Opsis/releases/tag/v0.1.1
[0.1.2]: https://github.com/HellasDev/Opsis/releases/tag/v0.1.2
