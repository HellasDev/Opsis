# Fedora Linux 45 terminal matrix

**Date:** 2026-12-25

## Environment

- Fedora Linux 45 x86_64 through the `server` SSH alias
- Ordinary user `hellasdev`
- Rust 1.101.0, `x86_64-unknown-linux-musl`
- Real Linux PTY, usually `TERM=xterm-256color`, UTF-8, and truecolor
- 45 library, 29 rendered UI, 1 collector runtime, and 4 native provider tests:
  79 passed

## Results

The final run returned `REMOTE_EXIT=0` and `TERMINAL_MATRIX_OK`.

| Case | Result |
|---|---|
| `40×10` | Below-minimum message, correct current dimensions, clean `Ctrl+C` exit |
| `60×16` | Live Overview, all six tabs, and Help reachable through its final line |
| `80×24` Help | Real SGR mouse drag reached the end; Home returned to the start; PgDn reached the end |
| `80×24`, ASCII/no-color | Auto-detected ASCII and `NO_COLOR`; pure ASCII output, no red SGR |
| Resize `60×16 → 80×24 → 40×10 → 60×16` | Process state survived; guard appeared and cleared |
| Live `Ctrl+C` | Exit 0 |
| `Ctrl+C` after 20 ms | Prompt exit 0 |
| `120×36` Help | Full two-column reference fit without scrolling |
| `TERM=dumb` in a PTY | Exit 2 with an explanation; alternate screen was not entered |
| Missing default config | Started on Overview and quit cleanly |
| Non-TTY `--help` and `--version` | Exit 0 with no terminal control output |
| Redirected input to the TUI | Exit 2, no stdout, concise stderr |
| Invalid explicit config | Exit 2, no stdout, schema error on stderr |
| Missing explicit config | Exit 2, no stdout, read error on stderr |

## Defects resolved

Help previously forced two columns, clipping content at `80×24` and hiding most
of it at `60×16`. ADR 0031 replaced that with measured layout and keyboard,
wheel, and scrollbar navigation. ASCII mode had left Unicode borders and
separators in shared chrome; ADR 0032 made the whole profile ASCII. The rendered
frames and PTY output were checked again after both fixes.

The matrix did not install packages or modify production services.
