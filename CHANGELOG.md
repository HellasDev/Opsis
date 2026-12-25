# Changelog

All notable changes to Opsis are documented here. The project follows
[Semantic Versioning](https://semver.org/) and the format of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- Updated GitHub Actions checkout/upload-artifact and the direct Windows API
  dependency through reviewed Dependabot changes.

## [0.1.1] - 2026-12-25

### Added

- Dual MIT OR Apache-2.0 licensing and open-source contribution terms.
- Community governance, security reporting, privacy and code-signing policies.
- Issue, pull-request and dependency-maintenance repository templates.
- Windows product and version resource metadata for release provenance.

### Fixed

- Stabilized the worker-panic isolation test so it waits independently for the
  Process collector result on slower CI runners.

## [0.1.0] - 2026-12-25

### Added

- Native Linux, macOS and Windows host inspection with six live TUI views.
- Live Inspectors with contextual guarded process and service actions.
- Native sockets/interfaces, services, mounted storage and log providers.
- Sorting, filtering, follow/pause/wrap, responsive Help and full mouse input.
- Unicode and complete ASCII presentation with bounded hostile-text cleaning.
- Linux, macOS and Windows native CI, PTY/ConPTY smoke tests and release builds.
- Linux Fedora PTY, tmux/Screen, resource, stress and latency verification.

[0.1.0]: https://github.com/HellasDev/Opsis/releases/tag/v0.1.0
[0.1.1]: https://github.com/HellasDev/Opsis/releases/tag/v0.1.1
