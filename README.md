# Opsis

[![CI](https://github.com/HellasDev/Opsis/actions/workflows/ci.yml/badge.svg)](https://github.com/HellasDev/Opsis/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/HellasDev/Opsis)](https://github.com/HellasDev/Opsis/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Cross-platform terminal host inspection for developers and system administrators.

> **Status: v0.1.1 released under an open-source license and verified on native Linux, macOS and Windows CI.** Storage uses native mount tables and sockets use each platform's native/table adapter. Services use Windows SCM, Linux systemd and macOS launchd; Logs use Windows Event Log, Linux journald and bounded macOS Unified Logging.

The source of truth for every design and implementation decision is [`serv-technical-plan-app-tui-menonoma-Opsis.md`](serv-technical-plan-app-tui-menonoma-Opsis.md). Read its three non-negotiable priorities first: deliberate engineering, cross-platform by design, and a designed user experience.

**Project links:** [Releases](https://github.com/HellasDev/Opsis/releases) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Privacy](PRIVACY.md) · [Code signing policy](docs/CODE_SIGNING_POLICY.md) · [Changelog](CHANGELOG.md) · [License](#license)

## What exists now

- OS-neutral domain types for processes, sockets and interfaces, services, storage, logs, system pressure, capabilities, and platform errors.
- Provider traits with honest unsupported implementations and fake providers in tests.
- Six independent collector threads with bounded command/result channels and panic containment. Worker panics become source errors without writing a default trace over the TUI; main-thread panics still reach Ratatui's terminal-restoring hook.
- A pure application state with last-good snapshots, loading/error/stale handling, selection, filtering, network/storage modes, and navigation actions.
- A responsive six-tab `ratatui` shell: Overview, Processes, Network, Services, Storage, and Logs.
- Overview pressure bars share an equal width and value column; activity counts use responsive aligned columns rather than free-form spacing.
- Overview Attention is a selectable, scrollable `LEVEL / SOURCE / DETAIL` list. Enter opens its live Inspector; the embedded action menu can open the owning view with the exact filter (ADR 0015, ADR 0017, ADR 0018).
- Row-identity restoration during background refreshes applies only while the owning list tab is active. Overview refreshes cannot reinterpret or move the Attention selection.
- Processes, sockets, interfaces, Services and Storage share table padding, selection gutter, header/body alignment and right-aligned numeric columns; compact widths hide secondary columns instead of crushing primary values. Logs use separate aligned time/message columns.
- Real System and Process data from the shared `sysinfo` adapter: host identity, uptime, aggregate CPU after a valid delta, memory/swap, process owner/state/command/memory/CPU.
- Confirmed, forceful process termination on Processes: `c` opens a PID/name review dialog, `Enter`/`y` confirms and `Esc`/`n` cancels. The separate control provider revalidates PID plus start time, refuses self-termination and reports OS permission/protected-process failures.
- Graceful Unix termination: the Process Inspector offers `Terminate … gracefully` (`SIGTERM`) before force Kill when the capability is supported, with a distinct warning that the process may clean up or ignore the request. Windows honestly reports this capability Unavailable (ADR 0023).
- Processes sorting and live inspection: `s`/`F6` opens the sort picker for CPU, memory, PID, name or state; `S` reverses direction; Enter opens the same live Inspector used across Opsis, including guarded Kill and Refresh actions. Live row reordering keeps selection on the same PID plus start time.
- All data tabs sort: Processes, Network interfaces/sockets, Services, Storage and Logs open the picker with `s`/`F6`; the active column and direction are marked in the table header. Logs sort by native time, severity or provider/message, pause follow outside native time, and return to chronological tail on `f`.
- Freshness and slow work are visible: successful samples carry monotonic age, Overview shows system sample age, stale banners name last-good age and reason, and in-flight work over three seconds shows a slow-request notice. Idle loops do not redraw unchanged frames (ADR 0027).
- Resource behavior is measured and contract-tested: a blocked provider coalesces every overdue tick until its first request completes, and a quiet tick does not request a redraw. The recorded four-core Fedora release run averaged 1.83% of one core / 3.5 MiB RSS in settled Overview, 0.20% / 3.7 MiB in paused Logs, and 1.25% / 3.7 MiB while following incoming journal entries.
- Logs scheduling releases the first page as soon as source discovery succeeds, and a new source or `Open related logs` invalidates the previous selection's cooldown. A live Fedora PTY audit caught and fixed the original ten-second first-page delay; the rendered Help now also keeps the full mouse drag instruction inside the standard-width window (ADR 0030).
- The complete Help reference is responsive: two columns only when both measured columns fit, otherwise one scrollable column. `j/k`, arrows, PgUp/PgDn, Home/End, wheel and a draggable scrollbar reach every binding at 60×16 and 80×24; wide 120×36 shows it at once (ADR 0031).
- Network interfaces from the shared adapter: names, operational state, one primary IPv4/IPv6 address with `+N` for additional addresses, and clearly labelled RX/s and TX/s. Enter opens the live Inspector with full IPv4/IPv6 addresses, MAC, MTU/link speed, operational/admin/loopback state, cumulative totals and an All sockets action. Hosts without native socket tables currently open on Interfaces (ADR 0003).
- Windows native TCP/UDP socket tables from IP Helper: IPv4/IPv6 listeners and connections, TCP state mapping, UDP bound sockets, and best-effort PID/process ownership (ADR 0004).
- Windows Services from the Service Control Manager: native/display names, canonical current state and active primary PID in state detail. A stopped service with a retained exit code stays `Inactive` with `last exit N` detail because SCM cannot prove that it is a current failure (ADR 0016).
- Guarded Windows service actions: Enter opens a live Service Inspector whose embedded menu changes from Start to Restart/Stop with current state; target/consequence preview, confirmation, separate control worker and snapshot-confirmed outcome remain mandatory (ADR 0012, ADR 0017).
- Windows Event Logs: bounded native channel discovery, System-first defaults, chronological Event Log entries, Event Record ID follow cursors, reset detection, full-label source picker (`m`/`F2`) and searchable go-to entries (ADR 0013).
- Linux journald Logs: bounded `journalctl -o json` with explicit safe output fields, All/Kernel sources, separate System and readable current-user journal/unit discovery bounded to 128 sources, native `__CURSOR` follow, invalid-cursor tail reset, priority/provider/message mapping, direct argv with no shell, 5 second deadline and 8 MiB ceiling (ADR 0019, ADR 0029).
- Linux systemd Services: bounded System and current-user `systemctl list-units --type=service` parsing with native unit states, descriptions and partial-manager reporting, scope-correct System/User journal unit links, and non-interactive `--no-ask-password --no-block` Start/Stop/Restart requests through the same preview/confirmation/verification pipeline (ADR 0021, ADR 0028, ADR 0029).
- Service-to-log navigation: a known source link in the Service Inspector always opens Logs, carrying a pending native source through a cold source listing and selecting/adding the exact System or User unit rather than falling back to the first source (ADR 0024, ADR 0029).
- macOS Unified Logging: bounded `log show --style ndjson --info --last` polling for recent and kernel records, offset-aware ISO-8601 parsing, subsystem/category/provider mapping and opaque timestamp/fingerprint cursors with overlapping follow windows (ADR 0020).
- macOS launchd Services: active-domain `launchctl list` parsing with running PID and historical last-exit detail, plus direct Start/Stop and System or GUI-domain `kickstart -k` Restart requests guarded by the shared confirmation pipeline. Root selects System; an ordinary user selects the current-user domain (ADR 0022, ADR 0028).
- Logs interaction: `F3`/`f` follows, `F4`/`w` wraps, `/` filters, `j/k` or page keys scroll, and moving into history pauses while a 2,000-entry ring preserves the reading anchor.
- Log investigation: severity is a word and semantic colour, each entry is selectable, Enter opens the live structured Inspector, and its menu filters by the selected provider or event ID. Restricted channels are marked without elevating or requesting credentials (ADR 0014).
- One live Inspector contract covers all six tabs: current fields refresh by object identity, vanished targets stay readable as `LAST KNOWN`, menus contain only truthful domain actions, and every menu ends with explicit Refresh (ADR 0017).
- The persistent button bar below the status footer uses reversed key badges. Every normal tab shares `h/l` tabs, `j/k` select, Enter open, Esc back, `q` quit and `?` keys, followed by real contextual shortcuts.
- Every overflowing Processes, Network, Services, Storage and Logs list shows a proportional scrollbar in reserved right padding; its thumb follows the real selected viewport. Wrapped logs and source pickers account for visual rows.
- Terminal mouse support: click tabs, button badges, rows and Inspector actions; single click selects, double click opens/runs, wheel scrolls, and scrollbars support track-click plus left-button drag. Keyboard behavior remains complete when mouse reporting is unavailable (ADR 0025).
- Clicking a visible row preserves the viewport start, tabs use fixed coordinates, and button rows flow from measured widths so pointer targets never move or clip after selection (ADR 0026).
- Linux `/proc/net` TCP/UDP socket tables with IPv4/IPv6 endpoints, canonical states and best-effort inode-to-PID ownership from readable process descriptors (ADR 0007).
- macOS TCP/UDP sockets and owners through `/usr/sbin/lsof` in machine-readable mode, with a 5 second deadline and 8 MiB output bound (ADR 0009).
- Dense socket tables keep long IPv6 endpoints readable by shortening them in the middle while preserving the port; Enter opens full local/remote endpoints, canonical state and process details.
- Network always starts on Interfaces; `m`/`F2` cycles Interfaces -> Listening/bound -> All sockets and never switches automatically (ADR 0008).
- All selectable tables (Processes, sockets, interfaces, Services and Storage) share a scrolling viewport that follows the active row and reports `rows first-last of total` in the panel title.
- Native Storage mount tables: local, remote and pseudo filesystems, total/free/available/used bytes, usage, filesystem type and read-only state. Enter opens capacity details; Overview shows the tightest non-pseudo filesystem (ADR 0006).
- Terminal lifecycle protection through guarded initialization/restoration.
- Semantic ANSI/no-color themes and Unicode/ASCII glyph profiles.
- ASCII mode covers the complete presentation, including `+ - |` borders, separators, markers, bars and scrollbar cells. It no longer leaks Unicode box drawing or middle-dot chrome under `LANG=C`/`NO_COLOR` (ADR 0032).
- Streaming presentation sanitisation bounds output memory by screen width, strips ESC/C1 CSI and OSC/DCS/SOS/PM/APC control strings, neutralises bidi overrides and controls, and handles megabyte hostile inputs without a full-size character buffer (ADR 0033).
- Config validation and CLI overrides for colour, Unicode, and startup view.
- Unit, UI `TestBackend`, and fake collector runtime tests.

All three service managers and log sources now have native adapters with honest runtime errors for absent managers, domains or privilege. Unix control actions remain subject to the OS/manager policy and are never retried or elevated automatically. Parser and argument tests run on their target; native real-host checks run through the platform CI matrix and final support is recorded under `docs/adr/`.

## Build and run

Prerequisites:

- Rust stable, minimum **1.95** (edition 2024).
- A native linker: MSVC Build Tools on Windows, the platform C toolchain on Unix-like systems.

```sh
cargo build --locked
cargo test --locked --workspace --all-targets
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
cargo run -- --help
```

Running bare `opsis` requires interactive stdin and stdout. Pipes, CI output, and `TERM=dumb` fail with exit code 2 before raw mode is entered. `--help`, `--version`, and other clap usage output do not enter the TUI.

```sh
opsis
opsis --color never --unicode always
opsis --config ~/.config/opsis/config.toml
opsis --help
opsis --version
```

Release artifacts are published on [GitHub Releases](https://github.com/HellasDev/Opsis/releases). The recorded clean-staging results and release validation are in [`docs/verification/2026-12-25-release-readiness.md`](docs/verification/2026-12-25-release-readiness.md).

The v0.1.0 and v0.1.1 Windows executables are unsigned while Opsis prepares its future SignPath Foundation application. Windows can therefore show the normal SmartScreen unknown-publisher prompt on first download. The intended signing process, roles and provenance rules are documented in the [code signing policy](docs/CODE_SIGNING_POLICY.md).

## Configuration

Configuration is optional. The default location comes from the cross-platform `directories` package. An explicit `--config` file must exist; invalid values, unknown keys, and unsupported schema versions stop startup with a useful message.

```toml
schema_version = 1

[ui]
color = "auto"             # auto | always | never
unicode = "auto"           # auto | always | never
startup_tab = "overview"   # overview | processes | network | services | storage

[refresh]
system_ms = 2000
processes_ms = 2000
network_ms = 3000
services_ms = 10000
storage_ms = 10000
logs_ms = 1000
```

Every interval must be between 500 and 3,600,000 milliseconds. CLI flags override config values, which override defaults. Opsis never writes configuration and stores no inspected data.

## Keyboard

The Phase 0 shell implements:

| Key | Action |
|---|---|
| `1`–`6`, `Tab`, `Shift+Tab` | Switch view |
| `Enter` on any tab | Open the live Inspector and contextual action menu for the selected item |
| `h`/`l`, `Left`/`Right` | Previous / next view |
| `g`, `Ctrl+P` | Open searchable go-to overlay |
| `Up/Down`, `j`/`k`, `PgUp/PgDn`, `Home/End` | Move selection |
| `Ctrl+F`, `/` | Filter the active list |
| `Enter`, `Esc`, `Backspace` | Apply/navigate/close/cancel according to context |
| `F1`, `?` | Contextual help |
| `F5`, `r` | Request an immediate refresh |
| `m`, `F2` | Cycle Network modes, toggle Storage modes, or choose a Logs source |
| `f`/`F3`, `w`/`F4` | Toggle Logs follow/wrap |
| `h/j/k/l`, arrows in Inspector | Move through the action menu |
| `PgUp/PgDn`, Home/End in Inspector | Scroll the live detail pane |
| `Enter`, `Esc` in Inspector | Run the highlighted action or return to the list |
| `c` | On Processes, review termination of the selected process |
| `Enter`/`y`, `Esc`/`n` | In the kill dialog: confirm or cancel |
| `q`, `Ctrl+C` | Quit from every non-text state; `Ctrl+C` also quits text entry |

Mouse reporting is enabled while the interactive TUI owns the terminal. Left click selects tabs/rows/actions and activates button badges; double click opens or runs the selected item; the wheel scrolls; track click and drag move scrollbars. Capture is disabled before terminal restoration.

Process sorting and every Logs workflow are implemented on all three platforms. Log source selection, follow/pause, wrapping, filtering, bounded history and structured investigation operate over the native Windows Event Log, Linux journald and macOS Unified Logging adapters.

The footer reports state or a notice. Directly below it, a persistent button bar shows the shared primary controls on every tab and any real contextual shortcuts. Press `?` or `F1` to open the single complete key-reference window containing every global, modal, text-entry, Inspector and view-specific binding.

## Architecture

```text
ratatui UI  <-  pure application state and actions
                    <- bounded collector events
six read collectors + dedicated process-control worker
                    -> platform provider traits
Linux / macOS / Windows native adapters (inside platform/ only)
```

The UI never calls an OS API. The domain/core layer never imports a platform adapter or `ratatui`. Native APIs, OS paths, target compilation attributes, and external commands stay under `src/platform/`.

Important directories:

- `src/core/` — OS-neutral data, capabilities, errors, and snapshot types.
- `src/platform/` — provider traits, unsupported providers, and native modules.
- `src/app/` — state, actions, scheduling, bounded collectors, runtime facade.
- `src/ui/` — responsive rendering, views, overlays, semantic theme, sanitisation.
- `src/config.rs` and `src/terminal.rs` — validated startup configuration and terminal lifecycle.
- `tests/` — fake-backed UI and collector runtime contracts.

## Product direction

Opsis runs on the inspected machine, locally or through SSH. SSH is only the terminal transport. There is no daemon, agent, listening socket, DNS lookup, or telemetry. It is an operational console: read providers observe the host, while separate guarded controls act on explicit targets. V1 actions are graceful/force process termination and service start/stop/restart, always with preview, confirmation and post-action verification. Read providers never gain mutation methods.

Implemented mutations: confirmed force process termination (`c`), graceful Unix `SIGTERM` through the Process Inspector, and guarded service Start/Stop/Restart through the Service Inspector on Windows SCM, Linux systemd and the macOS launchd user domain.

Repository: <https://github.com/HellasDev/Opsis>

## Platform parity

Cross-platform parity is an acceptance requirement, not an assumption. The shared System, Process, process-control and interface adapters compile for Linux, macOS and Windows; `tests/native_provider.rs` and the sacrificial-child control test execute natively in each CI matrix job. Windows has an additional native IP Helper socket test.

The socket, service and log domain contracts have native adapters on Linux, macOS and Windows. The public GitHub Actions matrix passes native tests, clippy and release builds on Ubuntu, macOS Intel and Windows. Features are claimed only after native checks pass; compile success is not treated as runtime proof.

On 2026-12-25, Fedora Linux 45 x86_64 was exercised as an ordinary user through actual PTYs. The functional audit passed live data, keyboard/Inspector flows, current-user systemd/journal navigation, real mouse tab/row clicks and clean quit; see [`docs/verification/2026-12-25-fedora-45-linux-pty.md`](docs/verification/2026-12-25-fedora-45-linux-pty.md). The Phase 5 terminal matrix then passed **79 Linux tests**, `40×10`, `60×16`, `80×24`, `120×36`, ASCII/no-color, resize round-trip, early/live Ctrl+C, TERM=dumb refusal and startup/config cases; see [`docs/verification/2026-12-25-fedora-terminal-matrix.md`](docs/verification/2026-12-25-fedora-terminal-matrix.md).

The idle-resource audit in [`docs/verification/2026-12-25-fedora-idle-resource.md`](docs/verification/2026-12-25-fedora-idle-resource.md) records CPU including native child commands, RSS/HWM, thread count and raw PTY traffic for settled Overview, paused Logs and following Logs. The expanded collector suite checks the coalescing and no-redraw-on-quiet-tick contracts directly.

The stress/latency audit in [`docs/verification/2026-12-25-fedora-stress-latency.md`](docs/verification/2026-12-25-fedora-stress-latency.md) records 50k-process/socket and 20k interface/service/filesystem rendered states, 2k retained logs, megabyte hostile strings, caught worker panics, 150 ms+150 ms artificial transport delay, rapid key bursts and loss of the PTY/SSH channel. The final large-list render took 159 ms in the optimized Fedora test and reached the correct selected rows with bounded output.

Fedora tmux 3.8 and GNU Screen 5.0.3 were exercised in a disposable rootless container; see [`docs/verification/2026-12-25-fedora-multiplexers.md`](docs/verification/2026-12-25-fedora-multiplexers.md). Windows now has a real `CreatePseudoConsole` integration test that launches `opsis.exe`, renders Overview, Logs with native Event Log rows, Help and Processes, then verifies clean exit; see [`docs/verification/2026-12-25-windows-conpty.md`](docs/verification/2026-12-25-windows-conpty.md).

GitHub Actions run `51756446532` made the native matrix green: Ubuntu, `macos-26-intel` and Windows passed tests, clippy and release builds. The macOS job runs native lsof/launchd/log/storage/process checks and a real kernel-PTY TUI flow. Release assets are attached under [v0.1.1](https://github.com/HellasDev/Opsis/releases/tag/v0.1.1).

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for the design-document workflow, platform constraints, validation commands, review rules and Developer Certificate of Origin sign-off.

## Security

Report vulnerabilities privately through [GitHub Security Advisories](https://github.com/HellasDev/Opsis/security/advisories/new). Do not post exploit details or sensitive host data in a public issue. The supported versions and security-sensitive boundaries are listed in [SECURITY.md](SECURITY.md).

## Privacy and code signing

Opsis has no telemetry or Opsis-operated network service and does not upload inspected host data. See [PRIVACY.md](PRIVACY.md) for the complete statement.

The project is preparing a future application to SignPath Foundation. Current release artifacts are unsigned, and no SignPath certificate is claimed until a signed release is actually published. Under the planned policy, after acceptance: **“Free code signing provided by SignPath.io, certificate by SignPath Foundation.”** See the [Code signing policy](docs/CODE_SIGNING_POLICY.md) for current status, roles and planned provenance controls.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in Opsis by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

