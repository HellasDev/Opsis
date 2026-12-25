# ADR 0027 — Sorting grid, freshness and idle rendering

- **Status:** accepted
- **Date:** 2026-12-25

## Context

The first fully operational build still had Processes-only sorting, no header sort marker, no slow-request or stale-age display, continuous unchanged redraws, truncated Inspector facts, and restart confirmation that did not prove a restart transition. These were correctness and daily-use gaps in the source plan.

## Decision

Processes, Network interfaces/sockets, Services, Storage and Logs each own explicit sort state and expose only columns native to their current mode. The shared `s`/`F6` picker applies those choices, `S`/Shift+F6 reverses, and the active header carries Unicode or ASCII direction markers. Ties are deterministic; Process CPU sorts by memory descending and PID ascending after CPU. Logs sort native chronological time, severity or provider/message; non-chronological order pauses follow, and resuming follow restores native chronological tail.

`DataState` records monotonic last-success receipt. Stale banners show last-good age and the current reason; Overview shows system sample age. Any demanded in-flight request over three seconds produces `{domain} slow request · Ns elapsed` without blocking or duplicating another request. Tick returns whether visible state changed; the interactive loop draws at startup/input/result/notice changes and idles without repainting unchanged frames.

Process Inspector details render the complete bounded executable path and argv through wrapping, and Interface details render every reported address. Restart confirmation waits until a post-acceptance snapshot leaves Active and a later snapshot returns Active; seeing only the pre-restart Active value cannot confirm success. Log providers set `truncated` and presentation displays `[payload truncated]`.

The source plan is corrected alongside code: current structured LogEntry, graceful termination provider method, ServiceControlProvider, measured button flow, mouse reporting, log UTC labels, bounded 4,096-character payloads and the honest no-Catching-up rule for newest-page adapters.

## Consequences

- Every visible sortable header explains its current order and every data tab has keyboard sort parity.
- Operators can distinguish slow, stale, failed and current data without inferring from a bare status word.
- Restart verification is conservative and may report Unknown rather than a false Confirmed when transition evidence was missed.
- Idle SSH sessions avoid a ten-frames-per-second repaint load while input remains responsive.
