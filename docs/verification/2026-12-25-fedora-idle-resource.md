# Fedora Linux 45 idle resource audit — 2026-12-25

## Environment and method

- Fedora Linux 45 x86_64, kernel `7.3.10-300.fc45.x86_64`
- Four logical CPUs, 7.8 GiB RAM
- User `hellasdev`; no elevation
- Optimized release binary: 2.3 MiB, `x86_64-unknown-linux-musl`, Rust 1.101.0
- Real 120×36 Linux PTY with `TERM=xterm-256color`, UTF-8 and truecolor
- No keyboard or mouse input during any measurement window

CPU came from `/proc/<pid>/stat`: user, system, reaped-child user and reaped-child system ticks. This includes CPU spent by native helper commands such as `systemctl` and `journalctl`. RSS and HWM came from `/proc/<pid>/status` every second. PTY traffic was the exact byte count read from the master after newline and ANSI output, which is a conservative proxy for SSH payload during idle. The application received six seconds to finish startup before Overview sampling.

## Results

| State | Window | CPU, one core | Share of four-core host | RSS / HWM | Threads | PTY output |
|---|---:|---:|---:|---:|---:|---:|
| Overview settled/idle | 30 s | 1.833% | 0.458% | 3.5 / 3.5 MiB | 9 | 53.6 bytes/s |
| Logs paused | 20 s | 0.200% | 0.050% | 3.7 / 4.3 MiB | 9 | 12.5 bytes/s |
| Logs following | 20 s | 1.250% | 0.313% | 3.7 / 4.3 MiB | 9 | 673.7 bytes/s |

Overview is the heaviest normal observation state because it contemporaneously samples system, processes, interfaces, listening sockets, services and storage. Paused Logs still samples the always-demanded system header every two seconds. Following Logs adds the configured one-second native journal read and screen redraw when incoming records change the page. The 674 bytes/s figure therefore reflects arriving data, not an animation loop.

## Scheduling contracts added to the test suite

- `workers_return_fake_snapshots_without_blocking_the_main_thread` now also proves that an unchanged tick with no result queues no redraw.
- `slow_source_coalesces_schedule_ticks_until_its_request_finishes` blocks a fake System provider, crosses every configured interval repeatedly for twelve synthetic seconds, and observes exactly one provider call while `in_flight` remains set. Once released, the result is accepted normally.

The blocked-provider test exposed no production defect; it verified the existing `in_flight_since` gate and bounded worker mailbox. An initial over-strong test expectation treated an overdue post-completion sample as a duplicate; the corrected contract asserts no duplicate **while the first request is outstanding** and allows the next due sample only after acceptance.

## Limits

These numbers describe one Fedora host and one release build under its ordinary workload. They are not a guarantee for slower hardware, a very large journal, remote filesystems or other privilege domains. The data supports the Phase 5 low-resource claim for this recorded environment and provides a baseline for regression measurement.
