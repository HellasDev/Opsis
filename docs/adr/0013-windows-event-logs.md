# ADR 0013: Native Windows Event Logs

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Windows exposes diagnostic records through Event Log channels. Logs can be high
volume, contain large or hostile text, and deny access to one channel while other
channels remain readable. A log tab also needs bounded follow behavior.

## Decision

The Windows adapter enumerates native channel names through
`EvtOpenChannelEnum`, keeps at most 512, prioritizes System, Application,
Security, Setup, and ForwardedEvents, and sorts the rest by name. System is the
normal default when present.

Each read queries records in reverse order. An initial page has at most 200
entries and follow has at most 500; the provider's hard cap is 500. The Event
Record ID is the opaque cursor. A cleared log, invalid cursor, or cursor beyond
the channel produces a fresh page with `reset = true`. Entries are returned in
chronological order.

Event XML is read into a bounded 256 KiB UTF-16 buffer. A tested parser extracts
record ID, timestamp, provider, event ID, level, and EventData/UserData into one
bounded plain message. Access denial is a permission error. Other native
failures are provider errors.

The application owns the 2,000-entry ring. A busy channel can advance beyond the
500-record page; Opsis returns the newest page and records that older records in
that interval were omitted rather than allowing unbounded reads.

## Consequences

- Windows gets native Logs without a bundled agent, tail process, or shell
  command.
- Channel discovery is bounded; hosts with more than 512 channels do not expose
  every channel in v1.
- Follow is newest-page bounded, not a promise to retain every record under an
  extreme burst.
