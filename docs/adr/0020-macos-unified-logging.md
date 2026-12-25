# ADR 0020: Bounded macOS Unified Logging polling

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Unified Logging is a query system, not a tail file. `log show --style ndjson`
returns one object per event plus a summary record. It supports time windows but
has no line limit or durable cursor equivalent to a Windows Event Record ID or
journald cursor.

## Decision

The macOS log adapter is Partial for read and follow. It runs `/usr/bin/log`
directly with fixed locale, no pager or color, `--style ndjson --info`, UTC, and
an explicit recent window. Two sources are available: all recent logs and recent
kernel logs. Arbitrary predicates and debug records are outside v1.

Initial queries request `--last 30s`; follow requests `--last 10s`, giving a
short overlap for scheduling delay and in-flight writes. Execution is limited to
8 seconds and captured output to 16 MiB. Timeout terminates and reaps the child;
overflow returns an error rather than a partial page.

The parser ignores the trailing summary and maps timestamp, message type,
subsystem, category, process, thread, and event message into the shared entry.
The opaque cursor is timestamp microseconds plus a stable FNV-1a fingerprint of
process/thread identity, subsystem, category, and the bounded message. The
provider remembers the newest 10,000 IDs across polls. Overlap results are kept
only when unseen and at or after the cursor timestamp. Results are sorted,
deduplicated, and limited by the requested count. An invalid cursor resets tail
and overlap state.

## Consequences

- macOS provides useful recent log inspection without a permanent stream child.
- Follow is polling, with an advertised overlap window and explicit output/time
  bounds. A burst above those bounds fails visibly.
- Native CI checks the adapter without assuming GitHub's runner has a populated
  unified log store.
