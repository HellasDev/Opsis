# Fedora Linux 45 Phase 5 terminal matrix — 2026-12-25

## Environment

- Fedora Linux 45 x86_64 on the existing `server` SSH alias, ordinary user `hellasdev`
- Self-contained Rust `1.101.0` `x86_64-unknown-linux-musl` test build
- Real Linux PTY driven with `TERM=xterm-256color`, UTF-8 and truecolor unless a case states otherwise
- 45 Linux library tests, 29 rendered application/UI tests, 1 collector runtime test and 4 native provider tests: **79 tests passed**

## Interactive matrix

The final run ended with `REMOTE_EXIT=0` and `TERMINAL_MATRIX_OK`.

| Case | Result |
|---|---|
| `40×10` below-minimum guard | Correct current dimensions and `Ctrl+C` quit; exit 0 |
| `60×16` compact | Live Overview, all six tabs, Help scrolls to its final binding; exit 0 |
| `80×24` standard Help | Real SGR mouse drag reaches the bottom, Home returns to top, PgDn reaches bottom again |
| `80×24` ASCII/no-color | Auto-detected ASCII and `NO_COLOR`; complete rendered screen is pure ASCII and contains no red SGR |
| Resize `60×16 → 80×24 → 40×10 → 60×16` | Processes state survives size changes; below-minimum guard appears and clears |
| `Ctrl+C` while live | Exit 0 |
| `Ctrl+C` 20 ms after launch | Terminates promptly; exit 0 |
| `120×36` wide Help | Complete two-column reference fits without scrolling |
| `TERM=dumb` in a PTY | Exit 2 with explanation; no alternate screen |
| Missing default config in isolated HOME | Starts at default Overview and quits cleanly |
| Non-TTY `--help`, `--version` | Exit 0, no ESC output |
| Bare command with redirected input | Exit 2, zero stdout bytes, concise stderr |
| Invalid explicit config | Exit 2, zero stdout bytes, schema error on stderr |
| Missing explicit config | Exit 2, zero stdout bytes, read error on stderr |

## Defects found and fixed by this matrix

- The Help overlay always forced two columns; at `80×24` lines clipped horizontally and at `60×16` most of the reference was unavailable. ADR 0031 replaces it with measured single/two-column layout, keyboard/wheel scrolling and a draggable scrollbar.
- ASCII mode used Unicode borders and leaked `·` separators. ADR 0032 adds a literal ASCII border set and profile-aware separators across all shared UI modules. The rendered frames and raw PTY output were rerun cleanly.

The matrix did not install or modify system packages or control production services. The server remains available for native Linux regression runs.
