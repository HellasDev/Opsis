# Windows providers and ConPTY verification

**Date:** 2026-12-25

## Environment

- Windows 11, build `10.0.26300.0`
- Rust 1.100.1, `x86_64-pc-windows-msvc`
- PowerShell test harness
- Real pseudo-console created with `CreatePseudoConsole` and `CreateProcessW`
- `tests/windows_conpty.rs`, `100×30`

## Terminal flow

The test launches the `opsis.exe` produced by Cargo. It waits for Overview, sends
`6` for Logs, `?` for complete Help, closes Help, opens Processes, sends `q`, and
verifies exit status 0 within five seconds. Captured Logs output contains native
Windows Event Log providers from the test host, including Kernel-Power, BTHUSB,
and Application Popup.

The harness handles two Win32 requirements explicitly:

- `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` receives the `HPCON` value itself, not the
  address of the variable that stores it.
- `STARTF_USESTDHANDLES` is set with all three standard handles null. Without it,
  redirected parent handles can reach the console child even when
  `bInheritHandles` is false. Rust then correctly reports that input and output
  are not terminals.

The implementation follows Microsoft's pseudoconsole lifecycle and sample:
<https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session>.

## Native tests

`cargo test --locked --workspace --all-targets` also ran these Windows-only
checks:

- A second System and Process sample.
- IP Helper IPv4 and IPv6 TCP/UDP tables, listeners, and owners.
- Service Control Manager enumeration.
- Event Log channel listing, chronological reads, and Event Record ID follow.
- Process termination against a sacrificial child.

The test host did not have Windows OpenSSH installed or listening. Legacy console
behavior was not tested. The recorded terminal result applies to the modern
ConPTY path used by Windows Terminal.
