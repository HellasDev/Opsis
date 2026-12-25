# ADR 0020 — Bounded macOS Unified Logging polling

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Apple Unified Logging is a query database rather than a plain tail file. The macOS `log show --style ndjson` command is documented to emit one JSON object per event plus a trailing `finished` record. It has time-window options but no bounded line-count option or durable cursor comparable with Windows Event Record ID or journal `__CURSOR`.

## Decision

The macOS adapter is explicitly `Partial` for read/follow. It invokes `/usr/bin/log` directly, with no shell, fixed C locale, no pager/color and `--style ndjson --info --timezone UTC`. Initial reads request `--last 30s`; follow polls `--last 10s` so a short overlap covers scheduler delay and in-flight writes. The provider limits execution to 8 seconds and captured output to 16 MiB, kills and reaps timed-out children, and surfaces overflow instead of returning a partial page.

Two native-backed sources are offered: all recent unified logs and recent kernel logs using the documented `--process kernel` option. Arbitrary user predicates and debug records are excluded from v1 because they can greatly increase query cost or become argument-confusion surfaces.

NDJSON parsing ignores the documented trailing `finished` summary and maps `timestamp`, `messageType`, `subsystem`, `category`, `processImagePath`, process/thread IDs and `eventMessage`. The timestamp parser accepts ISO-8601 UTC/offset forms and microseconds. Fault maps to Critical, Error to Error, Debug to Verbose and Default/Info/Notice to Information.

Because no durable native cursor exists, the opaque Opsis cursor is timestamp microseconds plus a stable FNV-1a fingerprint of process/thread identity, subsystem, category and bounded message. The provider remembers the newest 10,000 record IDs across polls. Follow results from the overlap window are retained only when unseen and at/after the cursor timestamp, so a newly written same-microsecond record is not lost while already returned entries are not duplicated. Results are sorted/deduplicated and the newest `max_lines` remain. A syntactically invalid cursor resets a fresh bounded tail and clears overlap memory. An empty overlap retains the prior cursor.

## Consequences

- macOS gets useful recent unified-log inspection without a long-lived log stream child or unbounded query.
- Follow is honestly partial polling: a burst larger than the output/time bound returns an error, and events older than the advertised window are intentionally outside this source.
- Native macOS CI verifies source discovery and either real bounded parsing or an honest permission/timeout/unavailable result; no claim is made that GitHub's runner always has a populated unified store.
- Future streaming or archive browsing requires a new cancellation-capable adapter decision rather than silently changing these bounds.
