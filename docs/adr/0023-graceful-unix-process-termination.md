# ADR 0023 — Graceful Unix termination before forced kill

- **Status:** accepted
- **Date:** 2026-12-25

## Context

Forceful termination discards the process immediately and offers no cleanup. Unix exposes SIGTERM as the conventional cooperative termination request. Windows TerminateProcess has no graceful counterpart. These actions must remain distinct and truthful.

## Decision

`ProcessControlCapabilities` gains `terminate`, separate from `kill`. `ProcessControlOutcome::TerminateSignalSent` reports signal acceptance only; it never claims that the process exited. Unix `NativeProcessControlProvider` sends SIGTERM after the same self-termination refusal and PID plus start-time revalidation used by force kill. ESRCH maps NotFound and EPERM maps PermissionDenied. On Windows `terminate` is Unavailable and the provider returns a capability error without sending TerminateProcess.

The live Process Inspector orders actions by increasing severity: Terminate gracefully when supported, Kill when supported, then Refresh. Selecting graceful termination opens a separate confirmation explaining cleanup, possible ignored requests, and the need for a later explicit force kill. Enter/y submits; Esc/n cancels. The direct Processes `c` shortcut remains the explicit forceful path.

The control worker has a distinct TerminateProcess command/event. One process-control action may be in flight; the UI reports signal delivery/progress and refreshes Processes, where disappearance verifies a successful graceful exit. There is no automatic escalation to SIGKILL because an ignored SIGTERM needs the user's explicit force decision.

## Consequences

- Unix users can choose cooperative cleanup while retaining an explicit forceful fallback.
- Windows and Unix share one honest capability model instead of emulating signal semantics.
- Sacrificial-child native tests cover SIGTERM on Unix; production or unrelated processes are never used.
