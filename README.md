<p align="center">
  <img src="docs/assets/opsis-logo.png" alt="Opsis eye and terminal prompt logo" width="220">
</p>

# Opsis

[![CI](https://github.com/HellasDev/Opsis/actions/workflows/ci.yml/badge.svg)](https://github.com/HellasDev/Opsis/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/HellasDev/Opsis)](https://github.com/HellasDev/Opsis/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Opsis is a terminal console for inspecting and managing a local or remote Linux,
macOS, or Windows host. Run it directly or start it after connecting over SSH.
It needs no agent, daemon, account, or server component.

## What it does

| View | What you can inspect or do |
|---|---|
| **Overview** | Host identity, CPU, memory, capacity, activity counts, and an Attention list for concrete problems |
| **Processes** | Running processes, ownership, resource use, command details, and guarded termination |
| **Network** | Interfaces and addresses, listening or bound sockets, connections, and process ownership |
| **Services** | Native services, their current state, related logs, and guarded start, stop, or restart |
| **Storage** | Local, remote, and virtual mounts with capacity and read-only state |
| **Logs** | Native log sources with follow, pause, wrapping, filtering, and a live entry Inspector |

Press `Enter` on any row to open the same live Inspector used across the app. It
shows the available fields and a menu of actions that are valid for that object.
If an object disappears during a refresh, the Inspector keeps its last known
details and removes actions that no longer apply.

Opsis focuses on the terminal experience. It works with a keyboard alone, supports
mouse input where the terminal provides it, and adapts to compact terminals,
SSH sessions, no-color output, and an ASCII-only display. Missing permissions or
unsupported host features are shown as such. Opsis does not substitute zeroes or
estimates for data it cannot read.

The full product and engineering contract is in
[docs/TECHNICAL_PLAN.md](docs/TECHNICAL_PLAN.md). Substantial decisions are
recorded under [docs/adr](docs/adr/).

## Platform support

Opsis targets Linux, macOS, and Windows. Linux, macOS Intel, and Windows builds
and native tests run in CI.

| Capability | Linux | macOS | Windows |
|---|---|---|---|
| System and processes | Shared `sysinfo` adapter | Shared `sysinfo` adapter | Shared `sysinfo` adapter |
| Network | Interfaces and `/proc/net` socket tables | Interfaces and `lsof` socket data | Interfaces and IP Helper socket tables |
| Services | systemd System and current-user managers | launchd in the active system or user domain | Service Control Manager |
| Storage | Native mount table and `statvfs` | Native mount table and volume data | Win32 drives, mounts, and capacity APIs |
| Logs | System and current-user journald | Bounded recent Unified Logging queries | Windows Event Log |

Support also depends on the host. For example, a container may have no systemd,
a user may be unable to read a journal or Event Log channel, and a Windows host
does not provide Unix load averages. The Inspector and affected view explain
these cases. Socket ownership is best effort; the socket remains visible even
when its owner cannot be read.

Process termination is available on every platform. Unix also offers cooperative
`SIGTERM` termination when the platform supports it. Service actions use systemd,
launchd, or the Windows Service Control Manager. Every mutation requires an
explicit target and confirmation. Opsis never elevates itself or retries a
mutation automatically.

## Install and run

Release builds are available on [GitHub Releases](https://github.com/HellasDev/Opsis/releases).
To build from source, install Rust 1.95 or newer and a native linker for your
platform, then run:

```sh
git clone https://github.com/HellasDev/Opsis.git
cd Opsis
cargo build --locked --release
cargo run --locked
```

The usual development checks are:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets
```

`opsis` requires an interactive stdin and stdout. Redirected streams, pipes, and
`TERM=dumb` exit with status 2 before the TUI changes terminal modes. `--help`,
`--version`, and other Clap usage output work without a terminal.

```sh
opsis
opsis --color never --unicode always
opsis --config ~/.config/opsis/config.toml
opsis --help
opsis --version
```

Windows executables are unsigned. Windows may show its standard SmartScreen
prompt for a new publisher. See the
[code signing policy](docs/CODE_SIGNING_POLICY.md).

## Launch from the desktop

The application icon is installed where each operating system expects to find
it. The logo is not drawn inside the TUI.

- **Windows:** `opsis.ico` is embedded in `opsis.exe`, so Explorer and shortcuts
  show the Opsis icon immediately. Extract the release ZIP and run `Install.cmd`
  to copy Opsis to `%LOCALAPPDATA%\Programs\Opsis` and add it to the Start Menu.
- **Linux:** extract the release archive and run
  `sh scripts/install-linux.sh`. The installer registers the desktop entry and
  native icons under `~/.local`. Set `PREFIX=/usr/local` for a system-wide
  installation with the required permissions.
- **macOS:** extract `Opsis.app` from the release ZIP and move it to
  Applications. The bundle includes `AppIcon.icns` for Finder, Launchpad, and
  Spotlight.

The README uses the transparent [Opsis logo](docs/assets/opsis-logo.png). The
native launcher icons are generated from
[opsis-app-icon.png](packaging/brand/opsis-app-icon.png).

## Configuration

Configuration is optional. Use `--config <path>` for an explicit file, or place
`config.toml` in the standard per-user configuration directory for your OS. A
missing default file is accepted. A missing explicit file, unknown key, invalid
value, or unsupported schema version stops startup with an error.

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

Refresh intervals range from 500 to 3,600,000 milliseconds. Command-line options
take precedence over the file, which takes precedence over defaults. Opsis does
not write configuration or save inspected host data.

## Keyboard and mouse

The persistent button bar shows the shared controls and shortcuts that apply to
the current view. Press `?` or `F1` for the complete keyboard reference.

| Key | Action |
|---|---|
| `1`–`6`, `Tab`, `Shift+Tab`, `h`/`l` | Switch views |
| `j`/`k`, arrows, `PgUp`/`PgDn`, `Home`/`End` | Move or scroll |
| `Enter` | Open the selected item's live Inspector |
| `Esc` | Close an overlay or return to the previous view |
| `g`, `Ctrl+P` | Open searchable go-to |
| `/`, `Ctrl+F` | Filter the current list |
| `F5`, `r` | Refresh the current view |
| `F1`, `?` | Open the complete help window |
| `q`, `Ctrl+C` | Quit |

View-specific controls include `c` to review forceful process termination on
Processes, `m`/`F2` to change Network or Storage modes or choose a Logs source,
`s`/`F6` to choose a sort column, and `f`/`F3` and `w`/`F4` for Logs follow and
wrapping. In a confirmation dialog, `Enter`/`y` confirms and `Esc`/`n` cancels.
In text fields, letter keys including `q`, `h`, `j`, `k`, and `l` are entered as
text.

Where mouse reporting is available, clicking a tab, button, row, or Inspector
action selects it. A second click within 500 ms activates a row or action. The
wheel scrolls. Scrollbars support track clicks and left-button dragging. Keyboard
input remains sufficient when mouse reporting is unavailable.

## Architecture

Opsis keeps operating-system code behind provider traits and keeps rendering
independent of native APIs.

```text
ratatui UI <- application state and actions
                 <- bounded collector results
six read collectors + process and service control workers
                 -> provider traits -> Linux / macOS / Windows adapters
```

- `src/core/` defines OS-neutral data, capabilities, and errors.
- `src/platform/` owns provider traits and all native APIs and commands.
- `src/app/` owns state, actions, scheduling, and bounded workers.
- `src/ui/` renders views, overlays, themes, sanitized text, and pointer targets.
- `src/config.rs` and `src/terminal.rs` handle startup configuration and terminal
  lifecycle.

The UI never invokes an OS API. Native calls run in collectors and cannot block
input or unrelated views. Results use bounded channels; a slow source cannot
accumulate overdue requests. Captured output and terminal text are sanitized and
width-bounded before they reach the screen.

## Verification

CI runs tests, Clippy, and release builds on Linux, macOS Intel, and Windows.
Native suites cover process and system data, sockets, services, storage, logs,
process control, and terminal integration. PTY, ConPTY, clean-build, resource,
latency, and stress records are kept in [docs/verification](docs/verification/).

## Contributing and security

Read [CONTRIBUTING.md](CONTRIBUTING.md) before changing behavior. Report
vulnerabilities privately through
[GitHub Security Advisories](https://github.com/HellasDev/Opsis/security/advisories/new).
Do not post exploit details or sensitive host data in a public issue. The
supported versions and security boundaries are in [SECURITY.md](SECURITY.md).

Opsis has no telemetry and uploads no host data. The data it reads remains in
memory. See [PRIVACY.md](PRIVACY.md). The project has not been accepted into a
signing program: the [code signing policy](docs/CODE_SIGNING_POLICY.md)
distinguishes current unsigned releases from the planned SignPath Foundation
process.

## Support Opsis

Opsis is maintained in my own time and released under an open-source license. If
it is useful in your work, you can support its development with a coffee.

<p align="center">
  <a href="https://www.buymeacoffee.com/hellasdev">
    <img src="docs/assets/opsis-support-qr.png" alt="Scan to support Opsis development with Buy Me a Coffee" width="200">
  </a>
</p>

<p align="center"><a href="https://www.buymeacoffee.com/hellasdev">buymeacoffee.com/hellasdev</a></p>

## License

Opsis is available under either the [MIT License](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, contributions intentionally submitted for
inclusion in Opsis are dual licensed under the same terms, as defined in the
Apache-2.0 license.
