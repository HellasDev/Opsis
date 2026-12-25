# ADR 0014: Log investigation and list scrollbars

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

A readable log stream is insufficient if a failure cannot be selected, expanded,
or used to narrow the view. Pausing by storing a relative offset can also let an
in-flight page move the rows being read. Long lists need a visible position
indicator, and restricted sources need an explanation before selection.

## Decision

Each log entry carries structured severity, provider, event ID, native record ID,
and bounded message. Follow mode selects the newest entry. Moving into history
freezes an exclusive end position in the retained list. New pages may arrive,
and old entries may leave the 2,000-entry ring, but appended entries cannot move
the paused viewport. Selection shifts only for entries removed before it.

`Enter` opens a scrollable entry Inspector with source, timestamp, level,
provider, event ID, record ID, and full bounded payload. Its menu can filter by
provider or event ID when those fields exist. It does not infer a process or
service from message text.

A denied source is marked `restricted` in shared state and in the source picker.
The view explains the permission boundary and keeps other sources available.
Opsis never elevates or asks for credentials.

Every overflowing selectable list uses one proportional scrollbar in reserved
right padding. Position is the first visible row; extent is the visible body
size. Logs and wrapped picker labels calculate position in visual rows. Lists
that fit draw no bar. The scrollbar reflects selection and viewport movement and
does not alter keyboard navigation or table width.

## Consequences

- Operators can inspect one record and narrow the log by structured fields.
- Incoming entries do not pull a paused reader into newer output.
- Log actions remain diagnosis and navigation; mutations require an explicit
  process or service target.
