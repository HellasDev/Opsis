# ADR 0016: Isolated selection and SCM stopped-state classification

- **Status:** Accepted
- **Date:** 2026-12-25

## Context

Overview and data views shared one selected index. Background snapshots for a
different view restored that domain's row identity through the shared index and
could move the highlighted Attention item without user input.

Windows SCM also retains a nonzero `dwWin32ExitCode` after some services stop.
That value does not prove that the stop was a failure. Treating every retained
code as `Failed` produced 139 reported failures among 291 services on the test
host and displaced genuine warnings from Overview.

## Decision

Restore row identity only in the view that owns the selection: Processes,
Network Interfaces, Services, or Storage. Collector results still replace the
stored snapshot and capabilities while another view is active, but they do not
write the active view's selection.

Map `SERVICE_STOPPED` to Inactive. Preserve a retained exit code in detail as
`stopped · last exit N`. Report Failed only when the native manager exposes an
authoritative current failure. Detecting a past crash needs correlated state or
an event contract and remains separate work.

## Consequences

- Background refreshes cannot move Overview Attention or another active list.
- Stopped Windows services remain searchable without creating false failures.
- `Failed` remains available for managers and events that can establish it.
