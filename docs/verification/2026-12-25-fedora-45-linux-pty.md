# Fedora Linux 45 native and PTY verification — 2026-12-25

## Environment

- Host alias: `server`
- OS: Fedora Linux 45, kernel `7.3.10-300.fc45.x86_64`
- Architecture: x86_64
- User: `hellasdev` (ordinary user)
- Service/log managers: systemd System plus running current-user manager; current-user journal readable
- Rust: stable `1.101.0`, target `x86_64-unknown-linux-musl`, installed in an isolated user directory for testing
- TUI viewport: 120×36 through a real Linux PTY

The host was minimal and had no C linker, so verification used the self-contained musl Rust target. The project was copied without `.git` or `target`; no system packages were installed.

## Native tests

`cargo test --workspace --all-targets` ran on Linux and passed **76 tests**:

- 43 library tests, including Linux journal parsing/arguments and user sources, `/proc/net` tables, systemd parsing and scope-specific log links
- 28 rendered application/UI tests
- 1 fake collector runtime test
- 4 native provider tests: real `/proc/net`, merged systemd System/User services, system/current-user journal sources, system data and process sampling

The two sacrificial-child control tests ran as part of the library suite and confirmed graceful `SIGTERM` and forceful termination only against the child each test created. No production unit was started, stopped, restarted or killed.

Two initial fixture failures were corrected during this run: journald byte-array messages now use a valid numeric byte array, and `/proc/net` IPv4 and IPv6 fixtures are parsed through their distinct native table paths. They were test-fixture defects, not production parser changes.

## Interactive PTY audit

A Python `pty` harness drove the compiled TUI at 120×36 with `TERM=xterm-256color` and an incremental terminal screen model. The final run returned `REMOTE_EXIT=0`, `PTY_SMOKE_OK` and `QUIT_STATUS=0` across these assertions:

1. Initial Overview showed live Fedora host, CPU, memory, activity and Attention data.
2. Complete Help showed navigation, modal, view and mouse bindings without clipped text.
3. Processes showed live rows and columns.
4. Enter opened the live Process Inspector and its contextual actions.
5. Graceful termination opened its SIGTERM confirmation guard; the audit cancelled it.
6. Force kill opened its PID/name confirmation guard; the audit cancelled it.
7. Network opened on Interfaces and `m` cycled through Listening/bound and All sockets.
8. Services showed merged live manager rows.
9. Filtering selected the real current-user `immich-ml.service`.
10. Enter opened its live Service Inspector with User scope and actions.
11. Open related logs selected the exact `User unit · immich-ml.service` source.
12. The selected user journal reached its first page immediately after the ADR 0030 fix.
13. The page retained 200 native entries from current-user journald.
14. Enter opened the structured Log entry Inspector with investigation actions.
15. The Log source picker opened, included the selected User unit and showed wrapped labels with a scrollbar.
16. Storage showed real capacity-bearing Fedora mounts, types, usage and totals.
17. A real SGR mouse click activated the Logs tab.
18. A real SGR mouse click selected a different visible Processes row.
19. Overview remained live after all interactions.
20. `q` exited cleanly with status 0.

Destroying actions remained behind their confirmation overlays and were cancelled by the PTY driver. Native termination was exercised only by the sacrificial-child tests above.

The audit found and fixed the first Logs page inheriting a ten-second source-listing cooldown. Before the fix the page stayed Loading until the 10.1-second sample; after it, entries were present at the first 0.5-second sample. The run also found a one-character Help clipping issue at 120 columns, fixed and protected by a rendered-buffer assertion.
