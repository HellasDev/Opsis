# ADR 0027: Sorting, freshness, and idle rendering

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

The operational build still sorted only Processes, did not show sort direction,
hid slow or stale data, repainted unchanged frames, truncated Inspector facts,
and could confirm a service restart from a snapshot taken before the request.
These were daily-use and correctness gaps.

## Decision

Processes, Network interfaces and sockets, Services, Storage, and Logs keep
explicit sort state for columns in their current mode. `s`/`F6` chooses a field,
`S`/`Shift+F6` reverses it, and the active header shows the direction. Ties use
documented deterministic fields. Process CPU sorts by memory descending and then
PID ascending. Non-chronological log order pauses follow; resuming restores the
natural chronological tail.

Each accepted source records monotonic success time. Stale state shows last-good
age and the current reason. A requested source still in flight after three
seconds shows a slow-request notice. Scheduling coalesces ticks while a request
is outstanding. The event loop draws only when startup, input, a result, or a
notice changes visible state.

Inspector details wrap complete bounded paths, arguments, and addresses. A
restarted service is confirmed only after a post-request snapshot leaves its
prior active state and a later snapshot returns to active. Missing that
transition yields Unknown. Log providers mark truncated payloads and the UI
shows the truncation.

## Consequences

- Every sortable view shows its current order and direction.
- Users can distinguish current, stale, slow, failed, and unsupported data.
- Quiet sessions avoid repeated terminal output, and restart confirmation uses
  evidence from after the request.
