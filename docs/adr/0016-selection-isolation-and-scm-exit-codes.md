# ADR 0016 — Isolate background selection and stop inventing SCM failures

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Overview reuses `AppState.selected` as the Attention row index. Collector events for Processes, Network, Services and Storage also used that single index to restore domain selection. They interpreted an Overview index as a domain row and wrote the resulting index back, so a background refresh moved the highlighted Attention item without user input.

Separately, Windows SCM `SERVICE_STATUS_PROCESS` can retain a nonzero `dwWin32ExitCode` after a service is stopped. The value does not establish whether the stop was intentional, administrative, or caused by a current failure. Treating every nonzero stopped exit code as `Failed` produced 139 synthetic service failures out of 291 services on the development host and crowded every real warning out of Overview.

## Decision

Selection restoration is scoped to the view that owns the index:

- Process identity restoration runs only when Processes is active.
- Interface restoration runs only when Network is in Interfaces mode.
- Service identity restoration runs only when Services is active.
- Storage identity restoration runs only when Storage is active.
- Collector events still replace the underlying snapshot and its capabilities while another tab is active; they do not write the active tab's selection.

Windows SCM current state is mapped directly. `SERVICE_STOPPED` is `Inactive`; a nonzero retained exit code is shown as `stopped · last exit N` in state detail. It is not promoted to `Failed`. A platform adapter may report `Failed` only from an authoritative native current-state signal. Detecting an actual service crash requires correlated systemd/SCM/launchd state or a confirmed service event, which is a separate contract.

## Consequences

- Background refreshes cannot drag the Overview Attention selection or a domain list's selection from another active view.
- Inactive Windows services remain visible and searchable in Services without flooding Attention as false errors.
- Windows Attention contains down interfaces, zombie processes, full filesystems, stale or partial collectors, Logs issues, and other concrete observed states. Failed Windows services will appear only after a later adapter gains an authoritative signal.
- `Failed` remains part of the OS-neutral service model for managers that can actually report it.
