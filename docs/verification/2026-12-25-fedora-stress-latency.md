# Fedora stress, latency, and PTY-loss checks

**Date:** 2026-12-25

## Environment

- Fedora Linux 45 x86_64, kernel `7.3.10-300.fc45.x86_64`
- Four logical CPUs, ordinary user `hellasdev`
- Optimized `x86_64-unknown-linux-musl` release build, Rust 1.101.0
- Real `120×36` PTY and a Python screen harness
- No system package changes

## Large lists and hostile text

The rendered-state stress test creates 50,000 processes, 50,000 sockets, 20,000
interfaces, 20,000 services, 20,000 filesystems, and the 2,000-entry log ring. On
each tab it selects the last sorted row and checks the full count, visible
selection, absence of the first off-screen row, and bounded output.

The complete multi-tab render took 214 ms in the Windows debug build and 159 ms
in the optimized Fedora test. The debug test uses a generous ten-second limit so
it catches complexity regressions without enforcing machine-specific benchmark
timings.

Sanitizer tests cover ESC and C1 CSI, OSC 52 and title sequences, DCS payloads
with ST, BEL and C1 ST terminators, NUL and C0 controls, and bidirectional
overrides. None appear in output. A million-character ASCII input becomes 80
cells ending in `...`; 100,000 wide characters remain within 80 cells with the
Unicode ellipsis. The sanitizer now streams into bounded output.

## Scheduling and failures

- A blocked fake System provider received one call over 24 ticks spanning twelve
  synthetic seconds. The independent Process collector completed normally.
- A quiet tick with no result returned `false` and requested no redraw.
- A panicking provider produced `System worker panicked: provider exploded` as a
  source error while Process data remained available. With known Supported
  capabilities, a later due tick reused the surviving worker. No panic trace was
  written to the TUI.

## Artificial latency and rapid input

With the release app settled on Overview:

- A normal tab switch produced its first output in 9 ms.
- With 150 ms artificial delay before input delivery and 150 ms after output
  delivery, server work remained 9 ms and perceived end-to-end time was 309.2 ms.
- The five-view burst `3 4 5 6 1` from Processes reached Overview in 47 ms,
  emitted 23,184 PTY bytes, and dropped no key.
- Fifty repeated `2` keys on Processes left the correct view selected and
  emitted 1,475 bytes of terminal differences, not fifty full frames.

The delays model transport latency. They do not measure a specific OpenSSH or WAN
route. Slow-provider behavior is covered separately by the blocked fake above.

## Lost PTY

Closing the PTY master of a settled session ended the child within the
three-second budget with status `-1` (SIGHUP). It did not require `q` and left no
running process. Abrupt SIGKILL or a terminal crash is outside process control.

tmux and GNU Screen were not installed on this host. Their separate result is in
`2026-12-25-fedora-multiplexers.md`.
