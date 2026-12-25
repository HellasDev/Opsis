# Windows native providers and ConPTY verification — 2026-12-25

## Environment

- Windows 11 (`Microsoft Windows NT 10.0.26300.0`)
- PowerShell test orchestration
- Rust stable 1.100.1, `x86_64-pc-windows-msvc`
- Real Windows ConPTY created with `CreatePseudoConsole` and `CreateProcessW`
- `tests/windows_conpty.rs`, 100×30 pseudo-console

## ConPTY flow

The native test launches the actual `opsis.exe` compiled by Cargo. It waits for the rendered Overview border, sends `6`, waits for the Logs panel, sends `?`, waits for the complete Help title, closes Help, waits for the Processes panel, sends `q`, and verifies process exit code 0 within five seconds.

The captured Logs output contains real Windows Event Log records and providers from this machine, including Kernel-Power, BTHUSB and Application Popup. This is a real console run rather than a redirected-pipe test or a fake terminal backend.

Two documented Win32 details were handled explicitly:

- `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` receives the `HPCON` value itself, not the address of the variable.
- `STARTF_USESTDHANDLES` is set with all three child standard handles null. Without it, a parent with redirected stdio passes those pipes into the console child even when `bInheritHandles` is false; Rust then correctly reports that input/output are not terminals.

The official Microsoft pseudoconsole lifecycle and sample were used as the reference: <https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session>.

## Native provider coverage

`cargo test --locked --workspace --all-targets` ran the Windows-only tests natively:

- Process/System second sample
- IP Helper TCP/UDP tables and listeners/owners
- Service Control Manager enumeration
- Event Log channel listing, chronological read and native Event Record ID follow
- Sacrificial-child process termination
- The ConPTY terminal flow above

The local Windows OpenSSH service was not installed/listening, so a Windows OpenSSH session is not claimed. Legacy conhost behavior is also not claimed; modern ConPTY/Windows Terminal is the verified terminal path.
