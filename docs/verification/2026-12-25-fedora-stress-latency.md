# Fedora Linux 45 stress, latency and loss audit — 2026-12-25

## Environment

- Fedora Linux 45 x86_64, kernel `7.3.10-300.fc45.x86_64`, four logical CPUs
- Ordinary user `hellasdev`, real 120×36 PTY
- Optimized release binary, `x86_64-unknown-linux-musl`, Rust 1.101.0
- Python PTY/ANSI screen harness; no system package changes

## Large-list stress

One rendered-state test populates 50,000 processes, 50,000 sockets, 20,000 interfaces, 20,000 services, 20,000 filesystems and the 2,000-entry Logs ring. For every tab it selects the last sorted row and asserts:

- total count is the full stress size;
- the selected last row is visible;
- the first off-screen row is not rendered;
- rendering remains bounded.

The complete multi-tab render took **214 ms in a Windows debug build** locally and **159 ms in the optimized Fedora release test**. The test carries a generous ten-second debug limit to catch complexity regressions without enforcing machine-specific benchmark variance.

## Hostile presentation input

The sanitiser test covers ESC and C1 CSI, OSC 52 and OSC title forms, DCS payload/ST, BEL and C1 ST terminators, NUL/C0 controls and Unicode bidi override. The output contains none of them. A one-million-character hostile value is reduced to exactly 80 ASCII cells ending in `...`; 100,000 wide characters produce at most 80 display cells ending in the Unicode ellipsis. The implementation now streams into the bounded output rather than allocating a full character vector.

## Panic, slow source and coalescing

- A fake System provider that blocks remains at one call over 24 ticks spanning twelve synthetic seconds. During the block, the independent Process collector completes and populates its rows.
- A quiet tick with no completed result returns `false`.
- A provider that panics produces `System worker panicked: provider exploded`, while Process data remains available. With known Supported capabilities, a later due tick calls the same surviving worker a second time. The panic trace is suppressed after the collector hook is installed.

## Artificial SSH latency and rapid input

With the settled release app at Overview:

- Normal tab switch first output: **9 ms**.
- With 150 ms artificial delay before input delivery and 150 ms after output delivery: server response **9 ms**, perceived end-to-end response **309.2 ms**.
- A five-tab burst from Processes (`3 4 5 6 1`) reached the correct final Overview in **47 ms**, emitting 23,184 PTY bytes with no dropped key.
- Fifty repeated `2` keys on Processes left the correct destination selected and emitted only 1,475 bytes of terminal diff. Ratatui's diff output avoided a full-frame flood while the cached input burst was drained.

These artificial delays are transport measurements, not a claim about a particular real OpenSSH/WAN route. Slow-provider behaviour is covered separately by the blocked fake provider above.

## PTY/SSH loss

A separate settled session had its PTY master closed to simulate loss of the SSH terminal channel. The child disappeared within the three-second wait budget with status `-1` (SIGHUP), without requiring `q` or leaving a live orphan. Abrupt SIGKILL and catastrophic terminal crashes remain outside process control as the plan states.

## Still not covered by this host

tmux and Screen are not installed on this Fedora server, and no system packages were modified. Their terminal matrix remains explicitly unverified until tested in a host that provides them.
