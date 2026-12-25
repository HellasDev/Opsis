# Fedora idle resource audit

**Date:** 2026-12-25

## Method

- Fedora Linux 45 x86_64, kernel `7.3.10-300.fc45.x86_64`
- Four logical CPUs, 7.8 GiB RAM, ordinary user `hellasdev`
- Optimized 2.3 MiB `x86_64-unknown-linux-musl` build, Rust 1.101.0
- Real `120×36` PTY with `TERM=xterm-256color`, UTF-8, and truecolor
- No keyboard or mouse input during a window

CPU includes user, system, reaped-child user, and reaped-child system ticks from
`/proc/<pid>/stat`. It therefore includes native helpers such as `systemctl` and
`journalctl`. RSS and high-water mark came from `/proc/<pid>/status` each second.
PTY bytes are the exact output read from the master after ANSI parsing, used as
a conservative proxy for idle SSH payload. Sampling began six seconds after
startup.

## Results

| State | Window | CPU, one core | Share of four cores | RSS / HWM | Threads | PTY output |
|---|---:|---:|---:|---:|---:|---:|
| Overview settled | 30 s | 1.833% | 0.458% | 3.5 / 3.5 MiB | 9 | 53.6 B/s |
| Logs paused | 20 s | 0.200% | 0.050% | 3.7 / 4.3 MiB | 9 | 12.5 B/s |
| Logs following | 20 s | 1.250% | 0.313% | 3.7 / 4.3 MiB | 9 | 673.7 B/s |

Overview samples system, processes, interfaces, listening sockets, services, and
storage. Paused Logs continues the system header sample every two seconds.
Following Logs adds a one-second journal read and redraws only when incoming
records change the page. The 673.7 B/s result reflects arriving log data rather
than continuous animation.

## Scheduling checks

The collector tests verify that an unchanged tick with no result queues no
redraw. A blocked fake System provider is held across repeated intervals for
twelve synthetic seconds; it receives one call while the request remains in
flight. After release, its result is accepted normally and the next due sample
may run. The contract forbids a duplicate only while the first request is
outstanding.

## Limits

These measurements describe one Fedora host, build, workload, and privilege
level. Slower hardware, larger journals, remote filesystems, or another privilege
domain can differ. The values provide a regression baseline, not a universal
resource guarantee.
